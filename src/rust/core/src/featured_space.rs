//! Core Maxent Gibbs distribution space (`FeaturedSpace`).
//!
//! Direct port of `maxent::FeaturedSpace` in `maxentcpp/src/cpp/include/maxent/featured_space.hpp`
//! (originally `density/FeaturedSpace.java` in Java Maxent 3.4.4), preserving exact
//! column-major feature matrix storage and IEEE-754 summation ordering so optimization
//! trajectories match Java Maxent 3.4.4 to `< 1e-6`.

use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use crate::feature::{Feature, FeatureConfig, FeatureGenerator, FeatureKind};
use crate::provider::{BackgroundProvider, TileMatrix};

const EPS: f64 = 1e-6;
const ENTROPY_DIRTY_BITS: u64 = u64::MAX;
const MODEL_BYTES_MAGIC: &[u8; 5] = b"MXRS\x01";
const MODEL_FLAG_HAS_BIAS: u8 = 0x01;
const MODEL_FLAG_HAS_PRIOR_OFFSETS: u8 = 0x02;

/// Summary statistics over occurrence samples for a single feature.
///
/// Mirrors `FeaturedSpace.SampleInfo` in Java Maxent 3.4.4.
#[derive(Debug, Clone, Copy)]
pub struct SampleInfo {
    pub avg: f64,
    pub std: f64,
    pub min: f64,
    pub max: f64,
    pub sample_cnt: usize,
}

/// Confidence interval `[low, high]` around a feature's sample expectation.
///
/// Mirrors `FeaturedSpace.Interval` in Java Maxent 3.4.4.
#[derive(Debug, Clone, Copy)]
pub struct Interval {
    pub low: f64,
    pub high: f64,
}

impl Interval {
    /// Construct an interval from [`SampleInfo`] and regularization `beta`.
    pub fn from_sample_info(f: &SampleInfo, beta: f64) -> Self {
        if f.sample_cnt == 0 {
            Self {
                low: f.min,
                high: f.max,
            }
        } else {
            let spread = beta / (f.sample_cnt as f64).sqrt() * f.std;
            Self {
                low: f.avg - spread,
                high: f.avg + spread,
            }
        }
    }

    /// Construct ratio interval `a / b` (used for bias interval ratios).
    pub fn from_ratio(a: &Self, b: &Self) -> Self {
        if b.low < 0.0 {
            Self {
                low: f64::INFINITY,
                high: f64::NEG_INFINITY,
            }
        } else {
            Self {
                low: a.low / if b.high > 0.0 { b.high } else { 1.0 },
                high: a.high / if b.low > 0.0 { b.low } else { 1.0 },
            }
        }
    }

    /// Midpoint `0.5 * (low + high)`.
    #[inline]
    pub fn mid(&self) -> f64 {
        0.5 * (self.low + self.high)
    }

    /// Half-width `0.5 * (high - low)`.
    #[inline]
    pub fn dev(&self) -> f64 {
        0.5 * (self.high - self.low)
    }
}

/// Training summary returned by [`FeaturedSpace::train`] and [`crate::sequential::Sequential`].
#[derive(Debug, Clone)]
pub struct TrainResult {
    /// Final loss (`FeaturedSpace::train` reports unregularized NLL; `Sequential` reports regularized loss).
    pub loss: f64,
    /// Shannon entropy of the fitted Gibbs distribution.
    pub entropy: f64,
    /// Number of iterations completed.
    pub iterations: usize,
    /// Whether convergence threshold triggered early termination.
    pub converged: bool,
    /// Final `lambda` weights across all features.
    pub lambdas: Vec<f64>,
    /// Classic Java Maxent regularized training gain (`null_loss - regularized_loss`, floored at `0.0`).
    pub gain: f64,
    /// Unregularized training gain (`null_loss - smooth_loss`).
    pub unregularized_gain: f64,
}

#[inline]
fn fmt_f64_17(v: f64) -> String {
    if v == 0.0 {
        "0".to_string()
    } else {
        // Rust's built-in Ryū formatter emits the exact shortest 17-digit IEEE-754
        // decimal representation that round-trips bit-identically via `str::parse::<f64>()`.
        format!("{v}")
    }
}

/// Hybrid column representation accelerating binary indicator, sparse hinge, and dense features.
#[derive(Debug, Clone)]
pub(crate) enum ColSupport {
    /// Dense column evaluated via L1-tiled 4-column SIMD inner products.
    Dense,
    /// Binary (`{0.0, 1.0}`) column with `nnz <= n / 2`: stores 0-based indices of `1.0` entries.
    BinaryOnes(Vec<u32>),
    /// Non-binary sparse column with `nnz <= (n * 4) / 10`: stores 0-based indices and values.
    Sparse { idx: Vec<u32>, val: Vec<f64> },
}

/// Thread-safe (`Send + Sync`), zero-copy precomputed feature matrix workspace
/// enabling parallel cross-validation across folds without copying or rebuilding
/// the `(num_points x num_features)` feature evaluation matrix.
#[derive(Clone)]
pub struct SharedFeatureSpace {
    num_points: usize,
    feature_templates: Vec<Feature>,
    feature_matrix: Arc<Vec<f64>>,
    col_supports: Arc<Vec<ColSupport>>,
    pub(crate) bias_weights: Option<Arc<Vec<f64>>>,
    prior_log_offsets: Option<Arc<Vec<f64>>>,
}

impl SharedFeatureSpace {
    /// Number of background points (`N`).
    #[inline]
    pub fn num_points(&self) -> usize {
        self.num_points
    }

    /// Number of features (`J`).
    #[inline]
    pub fn num_features(&self) -> usize {
        self.feature_templates.len()
    }

    /// Ordered feature names (`length == num_features`).
    pub fn feature_names(&self) -> Vec<String> {
        self.feature_templates
            .iter()
            .map(|f| f.name().to_string())
            .collect()
    }

    /// Fork an isolated thread-local [`FeaturedSpace`] sharing `feature_matrix` and `col_supports`
    /// in zero-copy `O(N + J)` memory for a new 0-based occurrence `new_sample_indices` subset.
    pub fn fork_workspace(&self, new_sample_indices: Vec<usize>) -> Result<FeaturedSpace, String> {
        FeaturedSpace::validate_indices(self.num_points, &new_sample_indices)?;
        let nf = self.feature_templates.len();
        let features: Vec<Arc<RwLock<Feature>>> = self
            .feature_templates
            .iter()
            .map(|f| Arc::new(RwLock::new(f.clone())))
            .collect();
        let is_binary_flags: Vec<bool> = self
            .feature_templates
            .iter()
            .map(Feature::is_binary)
            .collect();
        let mean_sample_offset = FeaturedSpace::compute_mean_sample_offset(
            &new_sample_indices,
            self.prior_log_offsets.as_deref().map(Vec::as_slice),
        );

        let mut fs = FeaturedSpace {
            num_points: self.num_points,
            sample_indices: new_sample_indices,
            features,
            feature_matrix: Arc::clone(&self.feature_matrix),
            col_supports: Arc::clone(&self.col_supports),
            lambdas: vec![0.0; nf],
            expectations: vec![0.0; nf],
            sample_expectations: vec![0.0; nf],
            sample_deviations: vec![0.0; nf],
            is_binary_flags,
            dense_cols_buf: Vec::with_capacity(nf),
            dense_sums_buf: Vec::with_capacity(nf),
            density: vec![0.0; self.num_points],
            linear_predictor: vec![0.0; self.num_points],
            bias_weights: self.bias_weights.as_ref().map(Arc::clone),
            prior_log_offsets: self.prior_log_offsets.as_ref().map(Arc::clone),
            mean_sample_offset,
            linear_predictor_normalizer: 0.0,
            density_normalizer: 0.0,
            entropy_bits: AtomicU64::new(ENTROPY_DIRTY_BITS),
            provider: None,
            streaming_eval: false,
            serialized_num_samples: None,
            serialized_has_bias: false,
            serialized_has_prior_offsets: false,
            deserialized_env_only: false,
        };
        fs.set_linear_predictor()?;
        fs.set_density()?;
        Ok(fs)
    }
}

/// Core Maxent featured space managing Gibbs density over background points.
pub struct FeaturedSpace {
    pub(crate) num_points: usize,
    pub(crate) sample_indices: Vec<usize>,
    pub(crate) features: Vec<Arc<RwLock<Feature>>>,
    /// Column-major `(num_points x num_features)` matrix: column `j` is
    /// `&feature_matrix[j * num_points..(j + 1) * num_points]`.
    pub(crate) feature_matrix: Arc<Vec<f64>>,
    pub(crate) col_supports: Arc<Vec<ColSupport>>,
    /// Flat SoA mirrors eliminating `RwLock` traffic in inner optimization loops.
    pub(crate) lambdas: Vec<f64>,
    pub(crate) expectations: Vec<f64>,
    pub(crate) sample_expectations: Vec<f64>,
    pub(crate) sample_deviations: Vec<f64>,
    pub(crate) is_binary_flags: Vec<bool>,
    /// Pre-allocated scratch buffers for L1-tiled dense expectation updates.
    dense_cols_buf: Vec<usize>,
    dense_sums_buf: Vec<f64>,
    pub(crate) density: Vec<f64>,
    pub(crate) linear_predictor: Vec<f64>,
    pub(crate) bias_weights: Option<Arc<Vec<f64>>>,
    prior_log_offsets: Option<Arc<Vec<f64>>>,
    mean_sample_offset: f64,
    pub(crate) linear_predictor_normalizer: f64,
    pub(crate) density_normalizer: f64,
    entropy_bits: AtomicU64,
    provider: Option<Box<dyn BackgroundProvider>>,
    pub(crate) streaming_eval: bool,
    serialized_num_samples: Option<usize>,
    serialized_has_bias: bool,
    serialized_has_prior_offsets: bool,
    deserialized_env_only: bool,
}

impl FeaturedSpace {
    /// Construct a dense [`FeaturedSpace`] from pre-built shared [`Feature`] handles.
    pub fn new(
        num_points: usize,
        sample_indices: Vec<usize>,
        features: Vec<Arc<RwLock<Feature>>>,
        bias_weights: Option<Vec<f64>>,
    ) -> Result<Self, String> {
        Self::validate_indices(num_points, &sample_indices)?;
        let validated_bias = Self::validate_bias_weights(num_points, bias_weights)?;
        let nf = features.len();

        let mut fs = Self {
            num_points,
            sample_indices,
            features,
            feature_matrix: Arc::new(Vec::new()),
            col_supports: Arc::new(Vec::new()),
            lambdas: vec![0.0; nf],
            expectations: vec![0.0; nf],
            sample_expectations: vec![0.0; nf],
            sample_deviations: vec![0.0; nf],
            is_binary_flags: vec![false; nf],
            dense_cols_buf: Vec::with_capacity(nf),
            dense_sums_buf: Vec::with_capacity(nf),
            density: vec![0.0; num_points],
            linear_predictor: vec![0.0; num_points],
            bias_weights: validated_bias.map(Arc::new),
            prior_log_offsets: None,
            mean_sample_offset: 0.0,
            linear_predictor_normalizer: 0.0,
            density_normalizer: 0.0,
            entropy_bits: AtomicU64::new(ENTROPY_DIRTY_BITS),
            provider: None,
            streaming_eval: false,
            serialized_num_samples: None,
            serialized_has_bias: false,
            serialized_has_prior_offsets: false,
            deserialized_env_only: false,
        };
        fs.build_feature_matrix()?;
        fs.set_linear_predictor()?;
        fs.set_density()?;
        Ok(fs)
    }

    /// Construct a [`FeaturedSpace`] by draining a [`BackgroundProvider`] once and
    /// building features from the concatenated column vectors via `feature_factory`.
    pub fn from_provider_with_factory<F>(
        mut provider: Box<dyn BackgroundProvider>,
        sample_indices: Vec<usize>,
        feature_factory: F,
        bias_weights: Option<Vec<f64>>,
    ) -> Result<Self, String>
    where
        F: FnOnce(&[Vec<f64>]) -> Result<Vec<Arc<RwLock<Feature>>>, String>,
    {
        let num_points = provider.num_points();
        let expected_layers = provider.num_layers();
        if expected_layers == 0 {
            return Err("FeaturedSpace: BackgroundProvider num_layers must be > 0".to_string());
        }
        Self::validate_indices(num_points, &sample_indices)?;
        let validated_bias = Self::validate_bias_weights(num_points, bias_weights)?;

        let mut columns: Vec<Vec<f64>> = (0..expected_layers)
            .map(|_| Vec::with_capacity(num_points))
            .collect();

        provider.reset()?;
        let mut row_count = 0usize;
        while let Some(tile) = provider.next_tile()? {
            if tile.nrows == 0 {
                break;
            }
            if tile.ncols != expected_layers {
                return Err(format!(
                    "FeaturedSpace: BackgroundProvider emitted tile with {} columns, expected {}",
                    tile.ncols, expected_layers
                ));
            }
            if row_count + tile.nrows > num_points {
                return Err(
                    "FeaturedSpace: BackgroundProvider emitted more rows than declared by num_points()"
                        .to_string(),
                );
            }
            for (c, col_vec) in columns.iter_mut().enumerate().take(expected_layers) {
                col_vec.extend_from_slice(tile.col_slice(c));
            }
            row_count += tile.nrows;
        }

        if row_count != num_points {
            return Err(format!(
                "FeaturedSpace: BackgroundProvider emitted fewer rows ({}) than declared by num_points() ({})",
                row_count, num_points
            ));
        }

        let features = feature_factory(&columns)?;
        if features.is_empty() {
            return Err("FeaturedSpace: FeatureFactory returned no features".to_string());
        }
        let nf = features.len();

        let mut fs = Self {
            num_points,
            sample_indices,
            features,
            feature_matrix: Arc::new(Vec::new()),
            col_supports: Arc::new(Vec::new()),
            lambdas: vec![0.0; nf],
            expectations: vec![0.0; nf],
            sample_expectations: vec![0.0; nf],
            sample_deviations: vec![0.0; nf],
            is_binary_flags: vec![false; nf],
            dense_cols_buf: Vec::with_capacity(nf),
            dense_sums_buf: Vec::with_capacity(nf),
            density: vec![0.0; num_points],
            linear_predictor: vec![0.0; num_points],
            bias_weights: validated_bias.map(Arc::new),
            prior_log_offsets: None,
            mean_sample_offset: 0.0,
            linear_predictor_normalizer: 0.0,
            density_normalizer: 0.0,
            entropy_bits: AtomicU64::new(ENTROPY_DIRTY_BITS),
            provider: Some(provider),
            streaming_eval: false,
            serialized_num_samples: None,
            serialized_has_bias: false,
            serialized_has_prior_offsets: false,
            deserialized_env_only: false,
        };
        fs.build_feature_matrix()?;
        fs.set_linear_predictor()?;
        fs.set_density()?;
        Ok(fs)
    }

    /// Construct a [`FeaturedSpace`] from a [`BackgroundProvider`] using [`FeatureGenerator`].
    pub fn from_provider_generated(
        provider: Box<dyn BackgroundProvider>,
        layer_names: &[String],
        sample_indices: Vec<usize>,
        cfg: &FeatureConfig,
        categorical_indices: &[usize],
        bias_weights: Option<Vec<f64>>,
    ) -> Result<Self, String> {
        if layer_names.len() != provider.num_layers() {
            return Err(format!(
                "FeaturedSpace: layer_names has {} entries but num_layers is {}",
                layer_names.len(),
                provider.num_layers()
            ));
        }
        let names_owned = layer_names.to_vec();
        let cfg_copy = *cfg;
        let cat_owned = categorical_indices.to_vec();

        Self::from_provider_with_factory(
            provider,
            sample_indices,
            move |cols| {
                let shared_cols: Vec<(String, Arc<Vec<f64>>)> = names_owned
                    .into_iter()
                    .zip(cols.iter())
                    .map(|(nm, c)| (nm, Arc::new(c.clone())))
                    .collect();
                let raw_feats = FeatureGenerator::generate_shared(&shared_cols, &cfg_copy, &cat_owned);
                Ok(raw_feats
                    .into_iter()
                    .map(|f| Arc::new(RwLock::new(f)))
                    .collect())
            },
            bias_weights,
        )
    }

    fn validate_indices(num_points: usize, sample_indices: &[usize]) -> Result<(), String> {
        for &idx in sample_indices {
            if idx >= num_points {
                return Err(format!(
                    "FeaturedSpace: sample index {} out of range [0, {})",
                    idx, num_points
                ));
            }
        }
        Ok(())
    }

    fn validate_bias_weights(
        num_points: usize,
        bias_weights: Option<Vec<f64>>,
    ) -> Result<Option<Vec<f64>>, String> {
        match bias_weights {
            None => Ok(None),
            Some(bw) if bw.is_empty() => Ok(None),
            Some(bw) => {
                if bw.len() != num_points {
                    return Err(format!(
                        "FeaturedSpace: bias_weights length ({}) != num_points ({})",
                        bw.len(),
                        num_points
                    ));
                }
                for (i, &w) in bw.iter().enumerate() {
                    if !w.is_finite() || w < 0.0 {
                        return Err(format!(
                            "FeaturedSpace: bias_weights[{}] ({}) must be finite and non-negative",
                            i, w
                        ));
                    }
                }
                Ok(Some(bw))
            }
        }
    }

    fn validate_prior_log_offsets(
        num_points: usize,
        offsets: Option<Vec<f64>>,
    ) -> Result<Option<Vec<f64>>, String> {
        match offsets {
            None => Ok(None),
            Some(po) if po.is_empty() => Ok(None),
            Some(po) => {
                if po.len() != num_points {
                    return Err(format!(
                        "FeaturedSpace: prior_log_offsets length ({}) != num_points ({})",
                        po.len(),
                        num_points
                    ));
                }
                for (i, &v) in po.iter().enumerate() {
                    if !v.is_finite() {
                        return Err(format!(
                            "FeaturedSpace: prior_log_offsets[{}] ({}) must be finite",
                            i, v
                        ));
                    }
                }
                Ok(Some(po))
            }
        }
    }

    fn compute_mean_sample_offset(sample_indices: &[usize], offsets: Option<&[f64]>) -> f64 {
        match offsets {
            None => 0.0,
            Some(po) => {
                if sample_indices.is_empty() {
                    return 0.0;
                }
                let mut sum = 0.0;
                for &idx in sample_indices {
                    sum += po[idx];
                }
                sum / (sample_indices.len() as f64)
            }
        }
    }

    #[inline]
    fn ensure_has_background_arrays(&self, op: &str) -> Result<(), String> {
        if self.deserialized_env_only {
            return Err(format!(
                "FeaturedSpace::{op}: deserialized model is env-only and does not retain background point arrays"
            ));
        }
        Ok(())
    }

    /// Synchronize flat SoA mirrors from shared `Arc<RwLock<Feature>>` handles.
    pub(crate) fn sync_soa_from_features(&mut self) -> Result<(), String> {
        let nf = self.features.len();
        self.lambdas.resize(nf, 0.0);
        self.expectations.resize(nf, 0.0);
        self.sample_expectations.resize(nf, 0.0);
        self.sample_deviations.resize(nf, 0.0);
        self.is_binary_flags.resize(nf, false);
        for j in 0..nf {
            let guard = self.features[j]
                .read()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            self.lambdas[j] = guard.lambda();
            self.expectations[j] = guard.expectation();
            self.sample_expectations[j] = guard.sample_expectation();
            self.sample_deviations[j] = guard.sample_deviation();
            self.is_binary_flags[j] = guard.is_binary();
        }
        Ok(())
    }

    /// Write flat SoA `lambdas` and `expectations` (and optional `contributions`) back to
    /// shared `Arc<RwLock<Feature>>` handles in a single lock pass at the end of training.
    pub(crate) fn sync_features_from_soa(&self) -> Result<(), String> {
        for (j, arc) in self.features.iter().enumerate() {
            let mut guard = arc
                .write()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            guard.set_lambda(self.lambdas[j]);
            guard.set_expectation(self.expectations[j]);
        }
        Ok(())
    }

    fn build_feature_matrix(&mut self) -> Result<(), String> {
        self.sync_soa_from_features()?;
        let nf = self.features.len();
        if nf == 0 || self.num_points == 0 {
            self.feature_matrix = Arc::new(Vec::new());
            self.col_supports = Arc::new(Vec::new());
            return Ok(());
        }
        let n = self.num_points;
        let mut mat = vec![0.0; n * nf];
        let mut supports = Vec::with_capacity(nf);
        let allow_sparse = n >= 64 && n <= (u32::MAX as usize);
        let binary_cap = n / 2;
        let sparse_cap = (n * 4) / 10;

        for j in 0..nf {
            let col = &mut mat[j * n..(j + 1) * n];
            {
                let guard = self.features[j]
                    .read()
                    .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
                guard.eval_into_slice(col)?;
            }

            if !allow_sparse {
                supports.push(ColSupport::Dense);
                continue;
            }

            let is_bin = self.is_binary_flags[j];
            let mut nnz = 0usize;
            for &v in col.iter() {
                nnz += usize::from(v != 0.0);
            }

            if is_bin && nnz <= binary_cap {
                let mut ones = Vec::with_capacity(nnz);
                for (i, &v) in col.iter().enumerate() {
                    if v != 0.0 {
                        ones.push(i as u32);
                    }
                }
                supports.push(ColSupport::BinaryOnes(ones));
            } else if !is_bin && nnz <= sparse_cap {
                let mut idx = Vec::with_capacity(nnz);
                let mut val = Vec::with_capacity(nnz);
                for (i, &v) in col.iter().enumerate() {
                    if v != 0.0 {
                        idx.push(i as u32);
                        val.push(v);
                    }
                }
                supports.push(ColSupport::Sparse { idx, val });
            } else {
                supports.push(ColSupport::Dense);
            }
        }
        self.feature_matrix = Arc::new(mat);
        self.col_supports = Arc::new(supports);
        Ok(())
    }

    /// Number of background points (`N`).
    #[inline]
    pub fn num_points(&self) -> usize {
        self.num_points
    }

    /// Number of occurrence samples (`m`).
    #[inline]
    pub fn num_samples(&self) -> usize {
        self.serialized_num_samples
            .unwrap_or(self.sample_indices.len())
    }

    /// 0-based occurrence sample indices into the background points.
    #[inline]
    pub fn sample_indices(&self) -> &[usize] {
        &self.sample_indices
    }

    /// Number of features (`J`).
    #[inline]
    pub fn num_features(&self) -> usize {
        self.features.len()
    }

    /// Shared [`Feature`] handles.
    #[inline]
    pub fn features(&self) -> &[Arc<RwLock<Feature>>] {
        &self.features
    }

    /// Column-major `(num_points x num_features)` feature evaluation matrix.
    #[inline]
    pub fn feature_matrix(&self) -> &[f64] {
        &self.feature_matrix
    }

    /// Contiguous length-`num_points` slice for feature column `j`.
    #[inline]
    pub fn feature_col(&self, j: usize) -> &[f64] {
        let n = self.num_points;
        &self.feature_matrix[j * n..(j + 1) * n]
    }

    /// Unnormalized Gibbs density vector `exp(lp - lp_norm)` (with bias if present).
    #[inline]
    pub fn density_slice(&self) -> &[f64] {
        &self.density
    }

    /// Linear predictor vector `o_i + sum_j lambda_j * f_j(x_i)` over background points.
    #[inline]
    pub fn linear_predictor_slice(&self) -> &[f64] {
        &self.linear_predictor
    }

    /// Ordered feature names (`length == num_features`).
    pub fn feature_names(&self) -> Result<Vec<String>, String> {
        let mut out = Vec::with_capacity(self.features.len());
        for arc in &self.features {
            let guard = arc
                .read()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            out.push(guard.name().to_string());
        }
        Ok(out)
    }

    /// Flat SoA mirror of feature weights `lambda_j`.
    #[inline]
    pub fn lambdas_slice(&self) -> &[f64] {
        &self.lambdas
    }

    /// Flat SoA mirror of model expectations `E_p[f_j]`.
    #[inline]
    pub fn expectations_slice(&self) -> &[f64] {
        &self.expectations
    }

    /// Flat SoA mirror of empirical sample expectations `E_tilde[f_j]`.
    #[inline]
    pub fn sample_expectations_slice(&self) -> &[f64] {
        &self.sample_expectations
    }

    /// Flat SoA mirror of L1 regularization widths `beta_j`.
    #[inline]
    pub fn sample_deviations_slice(&self) -> &[f64] {
        &self.sample_deviations
    }

    /// Flat SoA mirror of binary indicator flags `is_binary()`.
    #[inline]
    pub fn is_binary_slice(&self) -> &[bool] {
        &self.is_binary_flags
    }

    #[inline]
    pub(crate) fn col_support(&self, j: usize) -> &ColSupport {
        &self.col_supports[j]
    }

    #[inline]
    pub(crate) fn set_expectation_fast(&mut self, j: usize, val: f64) {
        self.expectations[j] = val;
    }

    /// Lock-free unregularized negative log-likelihood loss using flat SoA mirrors.
    #[inline]
    pub(crate) fn get_loss_fast(&self) -> f64 {
        let mut n1 = self.linear_predictor_normalizer;
        if self.prior_log_offsets.is_some() || self.serialized_has_prior_offsets {
            n1 -= self.mean_sample_offset;
        }
        for (&lam, &se) in self.lambdas.iter().zip(self.sample_expectations.iter()) {
            n1 -= lam * se;
        }
        n1 + self.density_normalizer.ln()
    }

    /// Lock-free L1 regularization penalty `sum_j |lambda_j| * sample_deviation_j`.
    #[inline]
    pub(crate) fn get_l1_reg_fast(&self) -> f64 {
        let mut reg = 0.0;
        for (&lam, &sd) in self.lambdas.iter().zip(self.sample_deviations.iter()) {
            reg += lam.abs() * sd;
        }
        reg
    }

    /// Compute `sum_i density[i] * feature_j(i)` using hybrid `ColSupport` (binary/sparse/dense).
    pub(crate) fn compute_feature_sum_fast(&self, j: usize) -> Result<f64, String> {
        let n = self.num_points;
        if !self.feature_matrix.is_empty() {
            let sum = match &self.col_supports[j] {
                ColSupport::BinaryOnes(ones) => crate::math::gather_sum_u32(&self.density, ones),
                ColSupport::Sparse { idx, val } => {
                    crate::math::gather_dot_u32(&self.density, idx, val)
                }
                ColSupport::Dense => {
                    let col = &self.feature_matrix[j * n..(j + 1) * n];
                    crate::math::dot_unrolled4(&self.density, col)
                }
            };
            Ok(sum)
        } else {
            let h = self.features[j]
                .read()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            let mut s = 0.0;
            for (i, &di) in self.density.iter().enumerate().take(n) {
                s += di * h.try_eval(i)?;
            }
            Ok(s)
        }
    }

    /// Compute `sum_i density[i] * feature_j(i)^2` using hybrid `ColSupport`.
    pub(crate) fn compute_feature_sq_sum_fast(&self, j: usize) -> Result<f64, String> {
        let n = self.num_points;
        if !self.feature_matrix.is_empty() {
            let sq_sum = match &self.col_supports[j] {
                ColSupport::BinaryOnes(ones) => crate::math::gather_sum_u32(&self.density, ones),
                ColSupport::Sparse { idx, val } => {
                    crate::math::gather_dot_sq_u32(&self.density, idx, val)
                }
                ColSupport::Dense => {
                    let col = &self.feature_matrix[j * n..(j + 1) * n];
                    crate::math::dot_sq_unrolled4(&self.density, col)
                }
            };
            Ok(sq_sum)
        } else {
            let h = self.features[j]
                .read()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            let mut s = 0.0;
            for (i, &di) in self.density.iter().enumerate().take(n) {
                let v = h.try_eval(i)?;
                s += di * v * v;
            }
            Ok(s)
        }
    }

    /// Compute `sum_i density[i] * exp(alpha * feature_j(i))` for line-search `new_loss_change`,
    /// evaluating `exp` only on non-zero entries when `j` is sparse or binary.
    pub(crate) fn compute_partition_trial_fast(&self, j: usize, alpha: f64) -> Result<f64, String> {
        let n = self.num_points;
        if !self.feature_matrix.is_empty() {
            let z = match &self.col_supports[j] {
                ColSupport::BinaryOnes(ones) => {
                    let ones_sum = crate::math::gather_sum_u32(&self.density, ones);
                    self.density_normalizer + ones_sum * crate::math::fast_expm1(alpha)
                }
                ColSupport::Sparse { idx, val } => {
                    self.density_normalizer
                        + crate::math::gather_expm1_dot_u32(&self.density, idx, val, alpha)
                }
                ColSupport::Dense => {
                    let col = &self.feature_matrix[j * n..(j + 1) * n];
                    crate::math::dense_exp_dot_unrolled4(&self.density, col, alpha)
                }
            };
            Ok(z)
        } else {
            let h = self.features[j]
                .read()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            let mut z = 0.0;
            for (i, &di) in self.density.iter().enumerate().take(n) {
                z += di * crate::math::fast_exp(alpha * h.try_eval(i)?);
            }
            Ok(z)
        }
    }

    /// Batch-compute `out_sums[m] = sum_i density[i] * feature_{cols[m]}(i)` using hybrid
    /// sparse/binary gather + L1-tiled 4-column dense inner products (zero allocations).
    pub(crate) fn compute_multi_feature_sums_fast(
        &mut self,
        cols: &[usize],
        out_sums: &mut [f64],
    ) {
        debug_assert_eq!(cols.len(), out_sums.len());
        let n = self.num_points;
        self.dense_cols_buf.clear();
        for (m, &j) in cols.iter().enumerate() {
            match &self.col_supports[j] {
                ColSupport::BinaryOnes(ones) => {
                    out_sums[m] = crate::math::gather_sum_u32(&self.density, ones);
                }
                ColSupport::Sparse { idx, val } => {
                    out_sums[m] = crate::math::gather_dot_u32(&self.density, idx, val);
                }
                ColSupport::Dense => {
                    self.dense_cols_buf.push(j);
                }
            }
        }
        let n_dense = self.dense_cols_buf.len();
        if n_dense > 0 {
            self.dense_sums_buf.resize(n_dense, 0.0);
            crate::math::dot_multi_cols_tiled(
                &self.density,
                &self.feature_matrix,
                n,
                &self.dense_cols_buf,
                &mut self.dense_sums_buf,
            );
            let mut d_idx = 0usize;
            for (m, &j) in cols.iter().enumerate() {
                if matches!(self.col_supports[j], ColSupport::Dense) {
                    out_sums[m] = self.dense_sums_buf[d_idx];
                    d_idx += 1;
                }
            }
        }
    }

    /// Unnormalized Gibbs density at background point `i`.
    #[inline]
    pub fn get_density(&self, i: usize) -> f64 {
        self.density[i]
    }

    /// Partition function `Z = sum_i density[i]`.
    #[inline]
    pub fn get_density_normalizer(&self) -> f64 {
        self.density_normalizer
    }

    /// Numerical stabilizer `max_i linear_predictor[i]`.
    #[inline]
    pub fn get_linear_predictor_normalizer(&self) -> f64 {
        self.linear_predictor_normalizer
    }

    /// Whether non-uniform background `bias_weights` are active.
    #[inline]
    pub fn has_bias(&self) -> bool {
        self.bias_weights.is_some() || self.serialized_has_bias
    }

    /// Whether per-point `prior_log_offsets` are active.
    #[inline]
    pub fn has_prior_offsets(&self) -> bool {
        self.prior_log_offsets.is_some() || self.serialized_has_prior_offsets
    }

    /// Per-point quadrature / bias weights slice (`None` when uniform unit weights).
    #[inline]
    pub fn bias_weights(&self) -> Option<&[f64]> {
        self.bias_weights.as_deref().map(Vec::as_slice)
    }

    /// Per-point prior log-offsets slice (`None` when uniform zero offset).
    #[inline]
    pub fn prior_log_offsets(&self) -> Option<&[f64]> {
        self.prior_log_offsets.as_deref().map(Vec::as_slice)
    }

    /// Update per-point `bias_weights` ($w_i \ge 0$, finite, length `num_points`) and refresh density.
    pub fn set_bias_weights(&mut self, bias_weights: Option<Vec<f64>>) -> Result<(), String> {
        self.ensure_has_background_arrays("set_bias_weights")?;
        let validated = Self::validate_bias_weights(self.num_points, bias_weights)?;
        self.bias_weights = validated.map(Arc::new);
        self.serialized_has_bias = false;
        self.set_density()
    }

    /// Set or clear per-point `prior_log_offsets` ($o_i$, finite, length `num_points`) and refresh
    /// `linear_predictor`, `linear_predictor_normalizer`, and `density`.
    pub fn set_prior_log_offsets(&mut self, offsets: Option<Vec<f64>>) -> Result<(), String> {
        self.ensure_has_background_arrays("set_prior_log_offsets")?;
        let validated = Self::validate_prior_log_offsets(self.num_points, offsets)?;
        self.mean_sample_offset =
            Self::compute_mean_sample_offset(&self.sample_indices, validated.as_deref());
        self.prior_log_offsets = validated.map(Arc::new);
        self.serialized_has_prior_offsets = false;
        self.set_linear_predictor()?;
        self.set_density()
    }

    /// Overwrite all feature `lambda` weights with `new_lambdas` and refresh
    /// `linear_predictor`, `linear_predictor_normalizer`, `density`, `density_normalizer`,
    /// and feature `expectations` (for warm-starting regularization paths).
    pub fn set_lambdas(&mut self, new_lambdas: &[f64]) -> Result<(), String> {
        let nf = self.features.len();
        if new_lambdas.len() != nf {
            return Err(format!(
                "FeaturedSpace::set_lambdas: new_lambdas length ({}) != num_features ({})",
                new_lambdas.len(),
                nf
            ));
        }
        for (j, &lam) in new_lambdas.iter().enumerate() {
            if !lam.is_finite() {
                return Err(format!(
                    "FeaturedSpace::set_lambdas: new_lambdas[{}] ({}) must be finite",
                    j, lam
                ));
            }
        }
        for (j, &lam) in new_lambdas.iter().enumerate() {
            let mut guard = self.features[j]
                .write()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            guard.set_lambda(lam);
        }
        self.lambdas.resize(nf, 0.0);
        self.lambdas.copy_from_slice(new_lambdas);
        if self.deserialized_env_only {
            self.mark_entropy_dirty();
            return Ok(());
        }
        self.set_linear_predictor()?;
        self.set_density()
    }

    /// Extract a thread-safe (`Send + Sync`), zero-copy [`SharedFeatureSpace`] handle
    /// sharing this [`FeaturedSpace`]'s precomputed `feature_matrix` and `col_supports`.
    pub fn share_workspace(&self) -> Result<SharedFeatureSpace, String> {
        self.ensure_has_background_arrays("share_workspace")?;
        let nf = self.features.len();
        let mut feature_templates = Vec::with_capacity(nf);
        for arc in &self.features {
            let mut f = arc
                .read()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?
                .clone();
            f.set_lambda(0.0);
            f.set_expectation(0.0);
            f.set_sample_expectation(0.0);
            f.set_sample_deviation(0.0);
            f.set_contribution(0.0);
            feature_templates.push(f);
        }

        let (feature_matrix, col_supports) =
            if self.feature_matrix.is_empty() && nf > 0 && self.num_points > 0 {
                let n = self.num_points;
                let mut mat = vec![0.0; n * nf];
                let mut supports = Vec::with_capacity(nf);
                let allow_sparse = n >= 64 && n <= (u32::MAX as usize);
                let binary_cap = n / 2;
                let sparse_cap = (n * 4) / 10;
                for (j, f) in feature_templates.iter().enumerate() {
                    let col = &mut mat[j * n..(j + 1) * n];
                    f.eval_into_slice(col)?;
                    if !allow_sparse {
                        supports.push(ColSupport::Dense);
                        continue;
                    }
                    let is_bin = f.is_binary();
                    let nnz = col.iter().filter(|&&v| v != 0.0).count();
                    if is_bin && nnz <= binary_cap {
                        let ones = col
                            .iter()
                            .enumerate()
                            .filter_map(|(i, &v)| (v != 0.0).then_some(i as u32))
                            .collect();
                        supports.push(ColSupport::BinaryOnes(ones));
                    } else if !is_bin && nnz <= sparse_cap {
                        let mut idx = Vec::with_capacity(nnz);
                        let mut val = Vec::with_capacity(nnz);
                        for (i, &v) in col.iter().enumerate() {
                            if v != 0.0 {
                                idx.push(i as u32);
                                val.push(v);
                            }
                        }
                        supports.push(ColSupport::Sparse { idx, val });
                    } else {
                        supports.push(ColSupport::Dense);
                    }
                }
                (Arc::new(mat), Arc::new(supports))
            } else {
                (
                    Arc::clone(&self.feature_matrix),
                    Arc::clone(&self.col_supports),
                )
            };

        Ok(SharedFeatureSpace {
            num_points: self.num_points,
            feature_templates,
            feature_matrix,
            col_supports,
            bias_weights: self.bias_weights.as_ref().map(Arc::clone),
            prior_log_offsets: self.prior_log_offsets.as_ref().map(Arc::clone),
        })
    }

    /// Fork an isolated [`FeaturedSpace`] for a new 0-based `new_sample_indices` subset,
    /// sharing the precomputed `feature_matrix` and `col_supports` in zero-copy `O(N + J)`.
    pub fn fork_workspace(&self, new_sample_indices: Vec<usize>) -> Result<Self, String> {
        self.share_workspace()?.fork_workspace(new_sample_indices)
    }

    /// Whether streaming evaluation mode is active.
    #[inline]
    pub fn streaming_eval(&self) -> bool {
        self.streaming_eval
    }

    /// Infer the number of raw environmental variables (`max(var_index) + 1`, or `0` if unset).
    pub fn num_env_variables(&self) -> Result<usize, String> {
        let mut max_idx: Option<usize> = None;
        for arc in &self.features {
            let f = arc
                .read()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            if let Some(vi) = f.var_index() {
                max_idx = Some(max_idx.map_or(vi, |cur| cur.max(vi)));
            }
            if let Some(vi2) = f.var_index2() {
                max_idx = Some(max_idx.map_or(vi2, |cur| cur.max(vi2)));
            }
        }
        Ok(max_idx.map_or(0, |m| m + 1))
    }

    #[inline]
    fn mark_entropy_dirty(&self) {
        self.entropy_bits
            .store(ENTROPY_DIRTY_BITS, Ordering::Relaxed);
    }

    #[inline]
    fn set_cached_entropy(&self, val: f64) {
        if val < 0.0 {
            self.mark_entropy_dirty();
        } else {
            self.entropy_bits.store(val.to_bits(), Ordering::Relaxed);
        }
    }

    /// Recompute `linear_predictor[i] = o_i + sum_j lambda_j * feature_j(i)` (outer `j`, inner `i`).
    pub fn set_linear_predictor(&mut self) -> Result<(), String> {
        self.ensure_has_background_arrays("set_linear_predictor")?;
        self.sync_soa_from_features()?;
        if self.streaming_eval {
            return self.set_linear_predictor_streaming();
        }
        match &self.prior_log_offsets {
            Some(offsets) => self.linear_predictor.copy_from_slice(offsets),
            None => self.linear_predictor.fill(0.0),
        }
        let nf = self.features.len();
        let n = self.num_points;

        if nf > 0 && !self.feature_matrix.is_empty() {
            for j in 0..nf {
                let lam = self.lambdas[j];
                if lam == 0.0 {
                    continue;
                }
                let col = &self.feature_matrix[j * n..(j + 1) * n];
                crate::math::axpy_unrolled4(&mut self.linear_predictor, col, lam);
            }
        } else {
            for j in 0..nf {
                let guard = self.features[j]
                    .read()
                    .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
                let lam = guard.lambda();
                if lam == 0.0 {
                    continue;
                }
                for (i, lp_i) in self.linear_predictor.iter_mut().enumerate().take(n) {
                    *lp_i += lam * guard.try_eval(i)?;
                }
            }
        }
        self.set_linear_predictor_normalizer();
        Ok(())
    }

    /// Set `linear_predictor_normalizer = max(linear_predictor)`.
    pub fn set_linear_predictor_normalizer(&mut self) {
        let n = self.num_points;
        if n == 0 {
            self.linear_predictor_normalizer = 0.0;
            return;
        }
        let lp = &self.linear_predictor[..n];
        let first = lp[0];
        let mut m0 = first;
        let mut m1 = first;
        let mut m2 = first;
        let mut m3 = first;
        let mut chunks = lp.chunks_exact(4);
        for c in &mut chunks {
            if c[0] > m0 {
                m0 = c[0];
            }
            if c[1] > m1 {
                m1 = c[1];
            }
            if c[2] > m2 {
                m2 = c[2];
            }
            if c[3] > m3 {
                m3 = c[3];
            }
        }
        let mut max_v = m0.max(m1).max(m2.max(m3));
        for &v in chunks.remainder() {
            if v > max_v {
                max_v = v;
            }
        }
        self.linear_predictor_normalizer = max_v;
    }

    /// Refresh `density`, `density_normalizer`, and expectations for all features.
    pub fn set_density(&mut self) -> Result<(), String> {
        let all: Vec<usize> = (0..self.features.len()).collect();
        self.set_density_selective(&all)
    }

    /// Lock-free internal density and selective expectation update updating flat SoA mirrors.
    pub(crate) fn set_density_selective_fast(&mut self, to_update: &[usize]) -> Result<(), String> {
        let n = self.num_points;
        let lpn = self.linear_predictor_normalizer;
        let dn = crate::math::fast_exp_neg_slice(
            &self.linear_predictor[..n],
            lpn,
            self.bias_weights.as_deref().map(Vec::as_slice),
            &mut self.density[..n],
        );
        self.density_normalizer = dn;

        if dn > 0.0 && !to_update.is_empty() {
            if self.streaming_eval {
                self.set_expectations_streaming_fast(to_update)?;
            } else if !self.feature_matrix.is_empty() {
                let inv_dn = 1.0 / dn;
                self.dense_cols_buf.clear();
                for &j in to_update {
                    match &self.col_supports[j] {
                        ColSupport::BinaryOnes(ones) => {
                            let sum = crate::math::gather_sum_u32(&self.density, ones);
                            self.expectations[j] = sum * inv_dn;
                        }
                        ColSupport::Sparse { idx, val } => {
                            let sum = crate::math::gather_dot_u32(&self.density, idx, val);
                            self.expectations[j] = sum * inv_dn;
                        }
                        ColSupport::Dense => {
                            self.dense_cols_buf.push(j);
                        }
                    }
                }
                let n_dense = self.dense_cols_buf.len();
                if n_dense > 0 {
                    self.dense_sums_buf.resize(n_dense, 0.0);
                    crate::math::dot_multi_cols_tiled(
                        &self.density,
                        &self.feature_matrix,
                        n,
                        &self.dense_cols_buf,
                        &mut self.dense_sums_buf,
                    );
                    for (k, &j) in self.dense_cols_buf.iter().enumerate() {
                        self.expectations[j] = self.dense_sums_buf[k] * inv_dn;
                    }
                }
            } else {
                let inv_dn = 1.0 / dn;
                for &j in to_update {
                    let guard = self.features[j]
                        .read()
                        .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
                    let mut s = 0.0;
                    for (i, &di) in self.density.iter().enumerate().take(n) {
                        s += di * guard.try_eval(i)?;
                    }
                    self.expectations[j] = s * inv_dn;
                }
            }
        }

        self.mark_entropy_dirty();
        Ok(())
    }

    /// Refresh `density` and `density_normalizer`, updating expectations only for `to_update`.
    pub fn set_density_selective(&mut self, to_update: &[usize]) -> Result<(), String> {
        self.set_density_selective_fast(to_update)?;
        if self.density_normalizer > 0.0 {
            for &j in to_update {
                self.features[j]
                    .write()
                    .map_err(|_| "MaxentFeature lock poisoned".to_string())?
                    .set_expectation(self.expectations[j]);
            }
        }
        Ok(())
    }

    /// Increment `feature_index`'s `lambda` by `alpha` and refresh all feature expectations.
    pub fn increase_lambda(&mut self, feature_index: usize, alpha: f64) -> Result<(), String> {
        let all: Vec<usize> = (0..self.features.len()).collect();
        self.increase_lambda_selective(feature_index, alpha, &all)
    }

    /// Lock-free internal `increase_lambda_selective` updating flat SoA mirrors.
    pub(crate) fn increase_lambda_selective_fast(
        &mut self,
        feature_index: usize,
        alpha: f64,
        to_update: &[usize],
    ) -> Result<(), String> {
        if alpha == 0.0 {
            return Ok(());
        }
        self.lambdas[feature_index] += alpha;

        let n = self.num_points;
        if self.streaming_eval {
            self.stream_update_lp_single(feature_index, alpha)?;
        } else if !self.feature_matrix.is_empty() {
            if n > 0 {
                let max_lp = match &self.col_supports[feature_index] {
                    ColSupport::BinaryOnes(ones) => crate::math::axpy_binary_ones_and_max(
                        &mut self.linear_predictor,
                        ones,
                        alpha,
                        self.linear_predictor_normalizer,
                    ),
                    ColSupport::Sparse { idx, val } => crate::math::axpy_sparse_and_max(
                        &mut self.linear_predictor,
                        idx,
                        val,
                        alpha,
                        self.linear_predictor_normalizer,
                    ),
                    ColSupport::Dense => {
                        let col = &self.feature_matrix[feature_index * n..(feature_index + 1) * n];
                        crate::math::axpy_and_max(
                            &mut self.linear_predictor,
                            col,
                            alpha,
                            self.linear_predictor_normalizer,
                        )
                    }
                };
                self.linear_predictor_normalizer = max_lp;
            }
        } else {
            let guard = self.features[feature_index]
                .read()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            for i in 0..n {
                self.linear_predictor[i] += alpha * guard.try_eval(i)?;
                if self.linear_predictor[i] > self.linear_predictor_normalizer {
                    self.linear_predictor_normalizer = self.linear_predictor[i];
                }
            }
        }

        self.set_density_selective_fast(to_update)
    }

    /// Increment `feature_index`'s `lambda` by `alpha` and refresh expectations for `to_update`.
    pub fn increase_lambda_selective(
        &mut self,
        feature_index: usize,
        alpha: f64,
        to_update: &[usize],
    ) -> Result<(), String> {
        if alpha == 0.0 {
            return Ok(());
        }
        self.features[feature_index]
            .write()
            .map_err(|_| "MaxentFeature lock poisoned".to_string())?
            .increase_lambda(alpha);
        self.lambdas[feature_index] = self.features[feature_index]
            .read()
            .map_err(|_| "MaxentFeature lock poisoned".to_string())?
            .lambda()
            - alpha;
        self.increase_lambda_selective_fast(feature_index, alpha, to_update)?;
        if self.density_normalizer > 0.0 {
            for &j in to_update {
                self.features[j]
                    .write()
                    .map_err(|_| "MaxentFeature lock poisoned".to_string())?
                    .set_expectation(self.expectations[j]);
            }
        }
        Ok(())
    }

    /// Lock-free internal batch `lambda` update updating flat SoA mirrors.
    pub(crate) fn increase_lambda_batch_selective_fast(
        &mut self,
        alphas: &[f64],
        to_update: &[usize],
    ) -> Result<(), String> {
        let nf = self.features.len();
        if alphas.len() != nf {
            return Err("increase_lambda_batch: alphas length mismatch".to_string());
        }
        for (j, &a) in alphas.iter().enumerate() {
            if a != 0.0 {
                self.lambdas[j] += a;
            }
        }

        let n = self.num_points;
        if self.streaming_eval {
            self.stream_update_lp_batch(alphas)?;
        } else if !self.feature_matrix.is_empty() {
            // Preserve exact feature-outer, point-inner IEEE-754 summation order!
            for (j, &a) in alphas.iter().enumerate() {
                if a == 0.0 {
                    continue;
                }
                match &self.col_supports[j] {
                    ColSupport::BinaryOnes(ones) => {
                        for &idx in ones {
                            self.linear_predictor[idx as usize] += a;
                        }
                    }
                    ColSupport::Sparse { idx, val } => {
                        for (&i_u32, &v) in idx.iter().zip(val.iter()) {
                            self.linear_predictor[i_u32 as usize] += a * v;
                        }
                    }
                    ColSupport::Dense => {
                        let col = &self.feature_matrix[j * n..(j + 1) * n];
                        crate::math::axpy_unrolled4(&mut self.linear_predictor, col, a);
                    }
                }
            }
        } else {
            for (j, &a) in alphas.iter().enumerate() {
                if a == 0.0 {
                    continue;
                }
                let guard = self.features[j]
                    .read()
                    .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
                for (i, lp_i) in self.linear_predictor.iter_mut().enumerate().take(n) {
                    *lp_i += a * guard.try_eval(i)?;
                }
            }
        }

        self.set_linear_predictor_normalizer();
        self.set_density_selective_fast(to_update)
    }

    /// Batch-increment all `lambdas` by `alphas` and refresh expectations for `to_update`.
    pub fn increase_lambda_batch_selective(
        &mut self,
        alphas: &[f64],
        to_update: &[usize],
    ) -> Result<(), String> {
        let nf = self.features.len();
        if alphas.len() != nf {
            return Err("increase_lambda_batch: alphas length mismatch".to_string());
        }
        self.increase_lambda_batch_selective_fast(alphas, to_update)?;
        for (j, &a) in alphas.iter().enumerate() {
            if a != 0.0 {
                self.features[j]
                    .write()
                    .map_err(|_| "MaxentFeature lock poisoned".to_string())?
                    .set_lambda(self.lambdas[j]);
            }
        }
        if self.density_normalizer > 0.0 {
            for &j in to_update {
                self.features[j]
                    .write()
                    .map_err(|_| "MaxentFeature lock poisoned".to_string())?
                    .set_expectation(self.expectations[j]);
            }
        }
        Ok(())
    }

    /// Enable or disable streaming evaluation mode on a provider-backed [`FeaturedSpace`].
    pub fn set_streaming_eval(&mut self, enabled: bool) -> Result<(), String> {
        if enabled == self.streaming_eval {
            return Ok(());
        }
        if enabled {
            if self.provider.is_none() {
                return Err(
                    "FeaturedSpace::set_streaming_eval: no BackgroundProvider attached".to_string(),
                );
            }
            for arc in &self.features {
                let f = arc
                    .read()
                    .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
                if f.var_index().is_none() {
                    return Err(format!(
                        "FeaturedSpace::set_streaming_eval: feature '{}' lacks var_index",
                        f.name()
                    ));
                }
                if f.type_name() == "product" && f.var_index2().is_none() {
                    return Err(format!(
                        "FeaturedSpace::set_streaming_eval: ProductFeature '{}' lacks var_index2",
                        f.name()
                    ));
                }
            }
        }
        self.streaming_eval = enabled;
        if enabled {
            self.set_linear_predictor()?;
            self.set_density()?;
        }
        Ok(())
    }

    /// Unregularized negative log-likelihood loss:
    /// `linear_predictor_normalizer - mean_sample_offset - sum_j (lambda_j * sample_expectation_j) + ln(density_normalizer)`.
    pub fn get_loss(&self) -> Result<f64, String> {
        let mut n1 = self.linear_predictor_normalizer;
        if self.prior_log_offsets.is_some() || self.serialized_has_prior_offsets {
            n1 -= self.mean_sample_offset;
        }
        for arc in &self.features {
            let f = arc
                .read()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            n1 -= f.lambda() * f.sample_expectation();
        }
        Ok(n1 + self.density_normalizer.ln())
    }

    /// Sum of L1 regularization terms `sum_j |lambda_j| * sample_deviation_j`.
    pub fn get_l1_reg(&self) -> Result<f64, String> {
        let mut reg = 0.0;
        for arc in &self.features {
            let f = arc
                .read()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            reg += f.lambda().abs() * f.sample_deviation();
        }
        Ok(reg)
    }

    /// Shannon entropy `H = -sum_i p_i * ln(p_i)` of the background Gibbs distribution (lazily cached).
    pub fn get_entropy(&self) -> f64 {
        let bits = self.entropy_bits.load(Ordering::Relaxed);
        if bits != ENTROPY_DIRTY_BITS {
            let cached = f64::from_bits(bits);
            if cached >= 0.0 {
                return cached;
            }
        }
        let mut h = 0.0;
        if self.density_normalizer > 0.0 && !self.density.is_empty() {
            let len = self.num_points.min(self.density.len());
            for i in 0..len {
                let p = self.density[i] / self.density_normalizer;
                if p > 0.0 {
                    h += -p * p.ln();
                }
            }
        }
        self.set_cached_entropy(h);
        h
    }

    /// Normalized Gibbs probability weights `p_i = density[i] / density_normalizer` (sum to `1.0`).
    pub fn get_weights(&self) -> Vec<f64> {
        if self.density.is_empty() {
            return Vec::new();
        }
        let dn = self.density_normalizer;
        if dn <= 0.0 {
            return vec![0.0; self.density.len()];
        }
        self.density.iter().map(|&d| d / dn).collect()
    }

    fn compute_sample_info(&self, j: usize) -> Result<SampleInfo, String> {
        let n = self.num_points;
        let cnt = self.sample_indices.len();

        let mut vmin = f64::INFINITY;
        let mut vmax = f64::NEG_INFINITY;
        let mut avg = 0.0;

        if !self.feature_matrix.is_empty() {
            let col = &self.feature_matrix[j * n..(j + 1) * n];
            if !col.is_empty() {
                let first = col[0];
                let mut min0 = first;
                let mut min1 = first;
                let mut min2 = first;
                let mut min3 = first;
                let mut max0 = first;
                let mut max1 = first;
                let mut max2 = first;
                let mut max3 = first;
                let mut chunks = col.chunks_exact(4);
                for c in &mut chunks {
                    if c[0] < min0 {
                        min0 = c[0];
                    }
                    if c[1] < min1 {
                        min1 = c[1];
                    }
                    if c[2] < min2 {
                        min2 = c[2];
                    }
                    if c[3] < min3 {
                        min3 = c[3];
                    }
                    if c[0] > max0 {
                        max0 = c[0];
                    }
                    if c[1] > max1 {
                        max1 = c[1];
                    }
                    if c[2] > max2 {
                        max2 = c[2];
                    }
                    if c[3] > max3 {
                        max3 = c[3];
                    }
                }
                vmin = min0;
                if min1 < vmin {
                    vmin = min1;
                }
                if min2 < vmin {
                    vmin = min2;
                }
                if min3 < vmin {
                    vmin = min3;
                }
                vmax = max0;
                if max1 > vmax {
                    vmax = max1;
                }
                if max2 > vmax {
                    vmax = max2;
                }
                if max3 > vmax {
                    vmax = max3;
                }
                for &v in chunks.remainder() {
                    if v < vmin {
                        vmin = v;
                    }
                    if v > vmax {
                        vmax = v;
                    }
                }
            }
            for &idx in &self.sample_indices {
                avg += col[idx];
            }
        } else {
            let f = self.features[j]
                .read()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            for i in 0..n {
                let v = f.try_eval(i)?;
                if v < vmin {
                    vmin = v;
                }
                if v > vmax {
                    vmax = v;
                }
            }
            for &idx in &self.sample_indices {
                avg += f.try_eval(idx)?;
            }
        }

        let std_val = if cnt == 0 {
            avg = (vmin + vmax) / 2.0;
            0.5 * (vmax - vmin)
        } else if cnt == 1 {
            0.5 * (vmax - vmin)
        } else {
            let cnt_f = cnt as f64;
            avg /= cnt_f;
            let mut sq_diff = 0.0;
            if !self.feature_matrix.is_empty() {
                let col = &self.feature_matrix[j * n..(j + 1) * n];
                for &idx in &self.sample_indices {
                    let d = col[idx] - avg;
                    sq_diff += d * d;
                }
            } else {
                let f = self.features[j]
                    .read()
                    .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
                for &idx in &self.sample_indices {
                    let d = f.try_eval(idx)? - avg;
                    sq_diff += d * d;
                }
            }
            let mut s = (sq_diff / (cnt_f - 1.0)).sqrt();
            let half_range = 0.5 * (vmax - vmin);
            if s > half_range {
                s = half_range;
            }
            s
        };

        Ok(SampleInfo {
            avg,
            std: std_val,
            min: vmin,
            max: vmax,
            sample_cnt: cnt,
        })
    }

    /// Compute empirical `sample_expectation` and regularization `sample_deviation` for all features.
    ///
    /// Reproduces Java Maxent 3.4.4 `FeaturedSpace.setSampleExpectations()` verbatim, including:
    /// - `effective_min_deviation = min_deviation * beta_multiplier`
    /// - Sample standard deviation cap `0.5 * (fmax - fmin)`
    /// - Saturated binary feature rule (`is_binary() && mid == 1.0 && m > 0 => dev = 1 / (2 * m)`).
    pub fn set_sample_expectations(
        &mut self,
        beta_multiplier: f64,
        min_deviation: f64,
    ) -> Result<(), String> {
        self.set_sample_expectations_schedule(beta_multiplier, min_deviation, false)
    }

    /// Compute empirical `sample_expectation` and regularization `sample_deviation` for all features,
    /// using either uniform `beta_multiplier` (`java_schedule = false`) or the Phillips & Dudik (2008)
    /// per-feature-class schedule (`java_schedule = true`).
    pub fn set_sample_expectations_schedule(
        &mut self,
        beta_multiplier: f64,
        min_deviation: f64,
        java_schedule: bool,
    ) -> Result<(), String> {
        self.ensure_has_background_arrays("set_sample_expectations")?;
        let nf = self.features.len();
        let mut has_quad = false;
        let mut has_prod = false;
        if java_schedule {
            for arc in &self.features {
                let g = arc
                    .read()
                    .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
                match g.kind {
                    FeatureKind::Quadratic | FeatureKind::QuadraticJava { .. } => has_quad = true,
                    FeatureKind::Product { .. } | FeatureKind::ProductJava { .. } => {
                        has_prod = true
                    }
                    _ => {}
                }
            }
        }
        for j in 0..nf {
            let fi = self.compute_sample_info(j)?;
            let mut guard = self.features[j]
                .write()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            let eff_beta = if java_schedule {
                beta_multiplier
                    * crate::java_compat::java_base_beta(
                        &guard.kind,
                        fi.sample_cnt,
                        has_quad,
                        has_prod,
                    )
            } else {
                beta_multiplier
            };
            let effective_min_deviation = min_deviation * eff_beta;
            let interval = Interval::from_sample_info(&fi, eff_beta);
            let mid = interval.mid();
            let mut dev = interval.dev();

            if dev < effective_min_deviation {
                let m = fi.sample_cnt;
                if guard.is_binary() && mid == 1.0 && m > 0 {
                    dev = 1.0 / (2.0 * (m as f64));
                } else {
                    dev = effective_min_deviation;
                }
            }
            guard.set_sample_expectation(mid);
            guard.set_sample_deviation(dev);
            self.sample_expectations[j] = mid;
            self.sample_deviations[j] = dev;
        }
        Ok(())
    }

    /// Exact null-model NLL loss at `lambda = 0` (incorporating `bias_weights` and `prior_offsets` when set).
    pub fn null_loss(&self) -> f64 {
        if self.num_points == 0 {
            return 0.0;
        }
        if self.bias_weights.is_none() && self.prior_log_offsets.is_none() {
            return (self.num_points as f64).ln();
        }
        let n = self.num_points;
        let max_off = self
            .prior_log_offsets
            .as_ref()
            .map_or(0.0, |po| po.iter().copied().fold(f64::NEG_INFINITY, f64::max));
        let mut z = 0.0;
        for i in 0..n {
            let off = self.prior_log_offsets.as_ref().map_or(0.0, |po| po[i]);
            let bw = self.bias_weights.as_ref().map_or(1.0, |b| b[i]);
            z += bw * crate::math::fast_exp(off - max_off);
        }
        if z > 0.0 {
            max_off + z.ln() - self.mean_sample_offset
        } else {
            (n as f64).ln()
        }
    }

    /// Legacy `good_alpha`-only coordinate-ascent sweep over all features (`maxent_train` parity).
    pub fn train(
        &mut self,
        max_iter: usize,
        convergence_threshold: f64,
        beta_multiplier: f64,
        min_deviation: f64,
    ) -> Result<TrainResult, String> {
        self.ensure_has_background_arrays("train")?;
        self.sync_soa_from_features()?;
        self.set_sample_expectations(beta_multiplier, min_deviation)?;
        self.mark_entropy_dirty();

        let mut prev_loss = f64::INFINITY;
        let mut converged = false;
        let mut iter = 0usize;
        let nf = self.features.len();
        let all_cols: Vec<usize> = (0..nf).collect();
        const CONVERGENCE_FREQ: usize = 20;

        while iter < max_iter {
            for j in 0..nf {
                let raw_alpha = Self::good_alpha_soa(
                    self.sample_expectations[j],
                    self.expectations[j],
                    self.lambdas[j],
                    self.sample_deviations[j],
                );
                let alpha = Self::reduce_alpha_static(raw_alpha, iter);
                if alpha != 0.0 {
                    self.increase_lambda_selective_fast(j, alpha, &all_cols)?;
                }
            }

            if iter.is_multiple_of(CONVERGENCE_FREQ) {
                let loss = self.get_loss_fast();
                if prev_loss - loss < convergence_threshold {
                    converged = true;
                    iter += 1;
                    break;
                }
                prev_loss = loss;
            }
            iter += 1;
        }

        self.sync_features_from_soa()?;
        let loss = self.get_loss_fast();
        let reg = self.get_l1_reg_fast();
        let null_l = self.null_loss();
        let entropy = self.get_entropy();
        let lambdas = self.lambdas.clone();

        Ok(TrainResult {
            loss,
            entropy,
            iterations: iter,
            converged,
            lambdas,
            gain: (null_l - (loss + reg)).max(0.0),
            unregularized_gain: null_l - loss,
        })
    }

    #[inline]
    fn good_alpha_soa(n1: f64, w1: f64, lambda: f64, beta1: f64) -> f64 {
        let w0 = 1.0 - w1;
        let n0 = 1.0 - n1;

        if w0 < EPS || w1 < EPS {
            return 0.0;
        }

        if n1 - beta1 > EPS {
            let cand = ((n1 - beta1) * w0 / ((n0 + beta1) * w1)).ln();
            if cand.is_finite() && cand + lambda > 0.0 {
                return cand;
            }
        }

        if n0 - beta1 > EPS {
            let cand = ((n1 + beta1) * w0 / ((n0 - beta1) * w1)).ln();
            if cand.is_finite() && cand + lambda < 0.0 {
                return cand;
            }
        }

        -lambda
    }

    #[inline]
    fn reduce_alpha_static(alpha: f64, iteration: usize) -> f64 {
        if iteration < 10 {
            alpha / 50.0
        } else if iteration < 20 {
            alpha / 10.0
        } else if iteration < 50 {
            alpha / 3.0
        } else {
            alpha
        }
    }

    // =========================================================================
    // Prediction (pre-evaluated feature matrix + raw environmental values)
    // =========================================================================

    /// Predict unnormalized raw Gibbs score `exp(sum_j lambda_j * f_j - lp_norm)`
    /// for a single point's pre-evaluated feature slice `feature_values` (length `num_features`).
    pub fn predict(&self, feature_values: &[f64]) -> Result<f64, String> {
        let nf = self.features.len();
        if feature_values.len() != nf {
            return Err(format!(
                "predict: feature_values length ({}) does not match num_features ({})",
                feature_values.len(),
                nf
            ));
        }
        let mut lp = 0.0;
        for (j, &fv) in feature_values.iter().enumerate() {
            let lam = self.features[j]
                .read()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?
                .lambda();
            lp += lam * fv;
        }
        Ok((lp - self.linear_predictor_normalizer).exp())
    }

    /// Predict unnormalized raw Gibbs scores `exp(lp - lp_norm)` for a column-major
    /// `(n_rows x n_cols)` matrix of pre-evaluated feature values (`maxent_predict` / `maxent_predict_model`).
    pub fn predict_matrix_col_major(
        &self,
        newdata_col_major: &[f64],
        n_rows: usize,
        n_cols: usize,
    ) -> Result<Vec<f64>, String> {
        let nf = self.features.len();
        if n_rows == 0 {
            return Ok(Vec::new());
        }
        if n_cols != nf {
            return Err(format!(
                "predict: feature_matrix column count ({}) does not match num_features ({})",
                n_cols, nf
            ));
        }
        if newdata_col_major.len() != n_rows * n_cols {
            return Err(
                "predict: newdata buffer length does not match n_rows * n_cols".to_string(),
            );
        }

        let mut lambdas = Vec::with_capacity(nf);
        for arc in &self.features {
            lambdas.push(
                arc.read()
                    .map_err(|_| "MaxentFeature lock poisoned".to_string())?
                    .lambda(),
            );
        }

        let lpn = self.linear_predictor_normalizer;
        let mut scores = vec![0.0; n_rows];
        for (i, dst) in scores.iter_mut().enumerate() {
            let mut lp = 0.0;
            for (j, &lam) in lambdas.iter().enumerate() {
                lp += lam * newdata_col_major[j * n_rows + i];
            }
            *dst = (lp - lpn).exp();
        }
        Ok(scores)
    }

    /// Predict unnormalized Gibbs score `exp(lp - lp_norm)` from a single point's
    /// raw environmental covariates `env_values` (with automatic `[0, 1]` feature clamping).
    pub fn predict_unnormalized_from_env(&self, env_values: &[f64]) -> Result<f64, String> {
        let n_env = self.num_env_variables()?;
        if n_env > 0 && env_values.len() != n_env {
            return Err(format!(
                "predict_from_env: env_values has {} elements, expected {}",
                env_values.len(),
                n_env
            ));
        }
        let mut lp = 0.0;
        for arc in &self.features {
            let f = arc
                .read()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            let lam = f.lambda();
            if lam != 0.0 {
                lp += lam * f.eval_from_env(env_values)?;
            } else {
                // Validate indices/bounds even when lambda == 0
                let _ = f.eval_from_env(env_values)?;
            }
        }
        Ok((lp - self.linear_predictor_normalizer).exp())
    }

    /// Predict Java Maxent 3.4.4 `"raw"` probability `min(1, exp(lp - lp_norm) / density_normalizer)`
    /// from raw environmental covariates `env_values` (ready for Phase 4 & 5).
    pub fn predict_raw_java_from_env(&self, env_values: &[f64]) -> Result<f64, String> {
        let mut s = self.predict_unnormalized_from_env(env_values)?;
        if self.density_normalizer > 0.0 {
            s /= self.density_normalizer;
            if s > 1.0 {
                s = 1.0;
            }
        }
        Ok(s)
    }

    /// Predict Java Maxent 3.4.4 `"cloglog"` score `1 - exp(-exp(H) * raw_java)`
    /// from raw environmental covariates `env_values` (ready for Phase 4 & 5).
    pub fn predict_cloglog_java_from_env(&self, env_values: &[f64]) -> Result<f64, String> {
        let raw = self.predict_raw_java_from_env(env_values)?;
        let exp_h = self.get_entropy().exp();
        Ok(1.0 - (-exp_h * raw).exp())
    }

    /// Predict Java Maxent 3.4.4 `"logistic"` score `(exp(H) * raw_java) / (1 + exp(H) * raw_java)`
    /// from raw environmental covariates `env_values` (ready for Phase 4 & 5).
    pub fn predict_logistic_java_from_env(&self, env_values: &[f64]) -> Result<f64, String> {
        let raw = self.predict_raw_java_from_env(env_values)?;
        let scaled = self.get_entropy().exp() * raw;
        Ok(scaled / (1.0 + scaled))
    }

    /// Batch-evaluate Java `"raw"` scores over a column-major `(n_rows x n_env)` covariate matrix
    /// (`NaN` returned for any row containing `NaN` / non-finite covariates).
    pub fn predict_raw_java_env_matrix_col_major(
        &self,
        env_col_major: &[f64],
        n_rows: usize,
        n_cols: usize,
    ) -> Result<Vec<f64>, String> {
        if n_rows == 0 {
            return Ok(Vec::new());
        }
        if env_col_major.len() != n_rows * n_cols {
            return Err("env_col_major length mismatch".to_string());
        }
        let n_env = self.num_env_variables()?;
        if n_env > 0 && n_cols != n_env {
            return Err(format!(
                "predict_from_env: matrix has {} columns, expected {}",
                n_cols, n_env
            ));
        }

        // Snapshot Feature structs once so the inner row loop performs zero RwLock traffic!
        let mut feat_snapshots = Vec::with_capacity(self.features.len());
        for arc in &self.features {
            let f = arc
                .read()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            feat_snapshots.push(f.clone());
        }

        let lpn = self.linear_predictor_normalizer;
        let dn = self.density_normalizer;
        let mut env_row = vec![0.0; n_cols];
        let mut out = vec![f64::NAN; n_rows];

        for (i, dst) in out.iter_mut().enumerate() {
            let mut has_nan = false;
            for c in 0..n_cols {
                let v = env_col_major[c * n_rows + i];
                if !v.is_finite() {
                    has_nan = true;
                    break;
                }
                env_row[c] = v;
            }
            if has_nan {
                continue;
            }
            let mut lp = 0.0;
            for f in &feat_snapshots {
                lp += f.lambda() * f.eval_from_env(&env_row)?;
            }
            let mut s = (lp - lpn).exp();
            if dn > 0.0 {
                s /= dn;
                if s > 1.0 {
                    s = 1.0;
                }
            }
            *dst = s;
        }
        Ok(out)
    }

    /// Batch-evaluate Java `"cloglog"` scores over a column-major `(n_rows x n_env)` matrix.
    pub fn predict_cloglog_java_env_matrix_col_major(
        &self,
        env_col_major: &[f64],
        n_rows: usize,
        n_cols: usize,
    ) -> Result<Vec<f64>, String> {
        let mut scores =
            self.predict_raw_java_env_matrix_col_major(env_col_major, n_rows, n_cols)?;
        let exp_h = self.get_entropy().exp();
        for s in &mut scores {
            if s.is_finite() {
                *s = 1.0 - (-exp_h * *s).exp();
            }
        }
        Ok(scores)
    }

    /// Batch-evaluate Java `"logistic"` scores over a column-major `(n_rows x n_env)` matrix.
    pub fn predict_logistic_java_env_matrix_col_major(
        &self,
        env_col_major: &[f64],
        n_rows: usize,
        n_cols: usize,
    ) -> Result<Vec<f64>, String> {
        let mut scores =
            self.predict_raw_java_env_matrix_col_major(env_col_major, n_rows, n_cols)?;
        let exp_h = self.get_entropy().exp();
        for s in &mut scores {
            if s.is_finite() {
                let scaled = exp_h * *s;
                *s = scaled / (1.0 + scaled);
            }
        }
        Ok(scores)
    }

    // =========================================================================
    // Java Maxent .lambdas 17-digit CSV I/O
    // =========================================================================

    /// Write trained feature `lambdas` and normalizer metadata in `.lambdas` format.
    pub fn write_lambdas(&self, filename: &str) -> Result<(), String> {
        self.write_lambdas_with_format(filename, false)
    }

    /// Write trained feature `lambdas` in either `maxentcpp` (`java_format = false`)
    /// or Classic Java Maxent 3.4.4 (`java_format = true`) `.lambdas` format.
    pub fn write_lambdas_with_format(&self, filename: &str, java_format: bool) -> Result<(), String> {
        if java_format {
            return crate::java_compat::write_lambdas_java(self, filename);
        }
        let file = File::create(filename)
            .map_err(|e| format!("write_lambdas: cannot open '{filename}': {e}"))?;
        let mut out = BufWriter::new(file);

        for arc in &self.features {
            let f = arc
                .read()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            writeln!(
                out,
                "{}, {}, {}, {}",
                f.name(),
                fmt_f64_17(f.lambda()),
                fmt_f64_17(f.min_val()),
                fmt_f64_17(f.max_val())
            )
            .map_err(|e| format!("write_lambdas: write error: {e}"))?;
        }

        writeln!(
            out,
            "linearPredictorNormalizer, {}",
            fmt_f64_17(self.linear_predictor_normalizer)
        )
        .map_err(|e| format!("write_lambdas: write error: {e}"))?;
        writeln!(
            out,
            "densityNormalizer, {}",
            fmt_f64_17(self.density_normalizer)
        )
        .map_err(|e| format!("write_lambdas: write error: {e}"))?;
        writeln!(out, "numBackgroundPoints, {}", self.num_points)
            .map_err(|e| format!("write_lambdas: write error: {e}"))?;
        writeln!(out, "entropy, {}", fmt_f64_17(self.get_entropy()))
            .map_err(|e| format!("write_lambdas: write error: {e}"))?;

        out.flush()
            .map_err(|e| format!("write_lambdas: flush error: {e}"))?;
        Ok(())
    }

    /// Read `.lambdas` CSV file, restoring feature `lambdas` by name plus normalizers & `entropy`.
    pub fn read_lambdas(&mut self, filename: &str) -> Result<(), String> {
        let file = File::open(filename)
            .map_err(|e| format!("read_lambdas: cannot open '{filename}': {e}"))?;
        let reader = BufReader::new(file);

        let mut loaded_entropy: Option<f64> = None;
        let mut snapshots = Vec::with_capacity(self.features.len());
        for arc in &self.features {
            snapshots.push(
                arc.read()
                    .map_err(|_| "MaxentFeature lock poisoned".to_string())?
                    .clone(),
            );
        }

        for line_res in reader.lines() {
            let line = line_res.map_err(|e| format!("read_lambdas: read error: {e}"))?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let mut parts = trimmed.split(',');
            let name = parts
                .next()
                .ok_or_else(|| format!("read_lambdas: malformed line '{trimmed}'"))?
                .trim();
            let val_str = parts
                .next()
                .ok_or_else(|| format!("read_lambdas: missing value in line '{trimmed}'"))?
                .trim();
            let val: f64 = val_str.parse().map_err(|e| {
                format!("read_lambdas: invalid float '{val_str}' in line '{trimmed}': {e}")
            })?;
            let col3 = parts.next().and_then(|s| s.trim().parse::<f64>().ok());
            let col4 = parts.next().and_then(|s| s.trim().parse::<f64>().ok());

            match name {
                "linearPredictorNormalizer" => self.linear_predictor_normalizer = val,
                "densityNormalizer" => self.density_normalizer = val,
                "numBackgroundPoints" => {}
                "entropy" => loaded_entropy = Some(val),
                _ => {
                    let matched = snapshots
                        .iter()
                        .position(|f| f.name() == name)
                        .or_else(|| {
                            crate::java_compat::match_java_lambda_row(
                                &snapshots, name, col3, col4,
                            )
                        });
                    if let Some(idx) = matched {
                        snapshots[idx].set_lambda(val);
                        let mut f = self.features[idx]
                            .write()
                            .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
                        f.set_lambda(val);
                    }
                }
            }
        }

        let saved_lpn = self.linear_predictor_normalizer;
        let saved_dn = self.density_normalizer;

        if self.deserialized_env_only {
            self.sync_soa_from_features()?;
            self.linear_predictor_normalizer = saved_lpn;
            self.density_normalizer = saved_dn;
        } else {
            self.set_linear_predictor()?;
            self.set_density()?;

            if self.num_points == 0 {
                self.linear_predictor_normalizer = saved_lpn;
                self.density_normalizer = saved_dn;
            }
        }
        if let Some(ent) = loaded_entropy {
            self.set_cached_entropy(ent);
        }
        Ok(())
    }

    // =========================================================================
    // Streaming-eval internal helpers (match featured_space.hpp lines 1120..1307)
    // =========================================================================

    fn validate_tile(tile: &TileMatrix, expected_layers: usize, offset: usize, num_points: usize) -> Result<(), String> {
        if tile.ncols != expected_layers {
            return Err(
                "FeaturedSpace (streaming): tile col count disagrees with provider->num_layers()"
                    .to_string(),
            );
        }
        if offset + tile.nrows > num_points {
            return Err(
                "FeaturedSpace (streaming): provider emitted more rows than declared by num_points()"
                    .to_string(),
            );
        }
        Ok(())
    }

    fn set_linear_predictor_streaming(&mut self) -> Result<(), String> {
        if self.prior_log_offsets.is_none() {
            self.linear_predictor.fill(0.0);
        }
        let nf = self.features.len();
        let mut feat_snaps = Vec::with_capacity(nf);
        for arc in &self.features {
            feat_snaps.push(
                arc.read()
                    .map_err(|_| "MaxentFeature lock poisoned".to_string())?
                    .clone(),
            );
        }

        let provider = self
            .provider
            .as_mut()
            .ok_or_else(|| "FeaturedSpace (streaming): no provider".to_string())?;
        let nlyr = provider.num_layers();
        let mut env_buf = vec![0.0; nlyr];

        provider.reset()?;
        let mut offset = 0usize;
        while let Some(tile) = provider.next_tile()? {
            if tile.nrows == 0 {
                break;
            }
            Self::validate_tile(&tile, nlyr, offset, self.num_points)?;
            for r in 0..tile.nrows {
                tile.copy_row_into(r, &mut env_buf);
                let mut lp = match &self.prior_log_offsets {
                    Some(offsets) => offsets[offset + r],
                    None => 0.0,
                };
                for f in &feat_snaps {
                    let lam = f.lambda();
                    if lam == 0.0 {
                        continue;
                    }
                    lp += lam * f.eval_from_env(&env_buf)?;
                }
                self.linear_predictor[offset + r] = lp;
            }
            offset += tile.nrows;
        }
        if offset != self.num_points {
            return Err(
                "FeaturedSpace (streaming): provider emitted fewer rows than declared by num_points()"
                    .to_string(),
            );
        }
        self.set_linear_predictor_normalizer();
        Ok(())
    }

    fn set_expectations_streaming_fast(&mut self, to_update: &[usize]) -> Result<(), String> {
        if to_update.is_empty() {
            return Ok(());
        }
        let nf = self.features.len();
        let mut feat_snaps = Vec::with_capacity(nf);
        for arc in &self.features {
            feat_snaps.push(
                arc.read()
                    .map_err(|_| "MaxentFeature lock poisoned".to_string())?
                    .clone(),
            );
        }

        let provider = self
            .provider
            .as_mut()
            .ok_or_else(|| "FeaturedSpace (streaming): no provider".to_string())?;
        let nlyr = provider.num_layers();
        let mut env_buf = vec![0.0; nlyr];
        let mut sums = vec![0.0; nf];

        provider.reset()?;
        let mut offset = 0usize;
        while let Some(tile) = provider.next_tile()? {
            if tile.nrows == 0 {
                break;
            }
            Self::validate_tile(&tile, nlyr, offset, self.num_points)?;
            for r in 0..tile.nrows {
                tile.copy_row_into(r, &mut env_buf);
                let d = self.density[offset + r];
                for &j in to_update {
                    sums[j] += d * feat_snaps[j].eval_from_env(&env_buf)?;
                }
            }
            offset += tile.nrows;
        }
        if offset != self.num_points {
            return Err(
                "FeaturedSpace (streaming): provider emitted fewer rows than declared by num_points()"
                    .to_string(),
            );
        }

        let dn = self.density_normalizer;
        for &j in to_update {
            self.expectations[j] = sums[j] / dn;
        }
        Ok(())
    }

    fn stream_update_lp_single(&mut self, feature_index: usize, alpha: f64) -> Result<(), String> {
        let feat_snap = self.features[feature_index]
            .read()
            .map_err(|_| "MaxentFeature lock poisoned".to_string())?
            .clone();
        let provider = self
            .provider
            .as_mut()
            .ok_or_else(|| "FeaturedSpace (streaming): no provider".to_string())?;
        let nlyr = provider.num_layers();
        let mut env_buf = vec![0.0; nlyr];

        provider.reset()?;
        let mut offset = 0usize;
        while let Some(tile) = provider.next_tile()? {
            if tile.nrows == 0 {
                break;
            }
            Self::validate_tile(&tile, nlyr, offset, self.num_points)?;
            for r in 0..tile.nrows {
                tile.copy_row_into(r, &mut env_buf);
                let v = feat_snap.eval_from_env(&env_buf)?;
                let dst = &mut self.linear_predictor[offset + r];
                *dst += alpha * v;
                if *dst > self.linear_predictor_normalizer {
                    self.linear_predictor_normalizer = *dst;
                }
            }
            offset += tile.nrows;
        }
        if offset != self.num_points {
            return Err(
                "FeaturedSpace (streaming): provider emitted fewer rows than declared by num_points()"
                    .to_string(),
            );
        }
        Ok(())
    }

    fn stream_update_lp_batch(&mut self, alphas: &[f64]) -> Result<(), String> {
        let nf = self.features.len();
        for (j, &a) in alphas.iter().enumerate().take(nf) {
            if a == 0.0 {
                continue;
            }
            let feat_snap = self.features[j]
                .read()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?
                .clone();
            let provider = self
                .provider
                .as_mut()
                .ok_or_else(|| "FeaturedSpace (streaming): no provider".to_string())?;
            let nlyr = provider.num_layers();
            let mut env_buf = vec![0.0; nlyr];

            provider.reset()?;
            let mut offset = 0usize;
            while let Some(tile) = provider.next_tile()? {
                if tile.nrows == 0 {
                    break;
                }
                Self::validate_tile(&tile, nlyr, offset, self.num_points)?;
                for r in 0..tile.nrows {
                    tile.copy_row_into(r, &mut env_buf);
                    let v = feat_snap.eval_from_env(&env_buf)?;
                    self.linear_predictor[offset + r] += a * v;
                }
                offset += tile.nrows;
            }
            if offset != self.num_points {
                return Err(
                    "FeaturedSpace (streaming): provider emitted fewer rows than declared by num_points()"
                        .to_string(),
                );
            }
        }
        Ok(())
    }

    // =========================================================================
    // Deterministic binary model persistence (`MXRS\x01`) for RAWSXP / saveRDS
    // =========================================================================

    /// Serialize the fitted model state (metadata, normalizers, entropy, and all feature
    /// specifications/weights/contributions) into a compact, deterministic little-endian
    /// `MXRS\x01` byte buffer suitable for `RAWSXP` `saveRDS()` persistence.
    pub fn to_model_bytes(&self) -> Result<Vec<u8>, String> {
        let nf = self.features.len();
        let mut buf = Vec::with_capacity(64 + nf * 96);

        buf.extend_from_slice(MODEL_BYTES_MAGIC);
        let mut flags = 0u8;
        if self.has_bias() {
            flags |= MODEL_FLAG_HAS_BIAS;
        }
        if self.has_prior_offsets() {
            flags |= MODEL_FLAG_HAS_PRIOR_OFFSETS;
        }
        buf.push(flags);

        buf.extend_from_slice(&(self.num_points as u64).to_le_bytes());
        buf.extend_from_slice(&(self.num_samples() as u64).to_le_bytes());
        buf.extend_from_slice(&self.linear_predictor_normalizer.to_le_bytes());
        buf.extend_from_slice(&self.density_normalizer.to_le_bytes());
        buf.extend_from_slice(&self.get_entropy().to_le_bytes());
        buf.extend_from_slice(&self.mean_sample_offset.to_le_bytes());
        buf.extend_from_slice(&(nf as u64).to_le_bytes());

        for arc in &self.features {
            let f = arc
                .read()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            let name_bytes = f.name().as_bytes();
            let name_len = u32::try_from(name_bytes.len())
                .map_err(|_| "to_model_bytes: feature name exceeds u32::MAX bytes".to_string())?;
            buf.extend_from_slice(&name_len.to_le_bytes());
            buf.extend_from_slice(name_bytes);

            buf.extend_from_slice(&f.min_val().to_le_bytes());
            buf.extend_from_slice(&f.max_val().to_le_bytes());

            match &f.kind {
                FeatureKind::Linear => {
                    buf.push(0u8);
                }
                FeatureKind::Quadratic => {
                    buf.push(1u8);
                }
                FeatureKind::Product { min2, max2, .. } => {
                    buf.push(2u8);
                    buf.extend_from_slice(&min2.to_le_bytes());
                    buf.extend_from_slice(&max2.to_le_bytes());
                }
                FeatureKind::Threshold { threshold } => {
                    buf.push(3u8);
                    buf.extend_from_slice(&threshold.to_le_bytes());
                }
                FeatureKind::Hinge {
                    min_knot,
                    max_knot,
                    reverse,
                } => {
                    buf.push(4u8);
                    buf.extend_from_slice(&min_knot.to_le_bytes());
                    buf.extend_from_slice(&max_knot.to_le_bytes());
                    buf.push(u8::from(*reverse));
                }
                FeatureKind::Binary { target } => {
                    buf.push(5u8);
                    buf.extend_from_slice(&target.to_le_bytes());
                }
                FeatureKind::QuadraticJava { raw_min, raw_max } => {
                    buf.push(6u8);
                    buf.extend_from_slice(&raw_min.to_le_bytes());
                    buf.extend_from_slice(&raw_max.to_le_bytes());
                }
                FeatureKind::ProductJava {
                    raw_min1,
                    raw_max1,
                    raw_min2,
                    raw_max2,
                    ..
                } => {
                    buf.push(7u8);
                    buf.extend_from_slice(&raw_min1.to_le_bytes());
                    buf.extend_from_slice(&raw_max1.to_le_bytes());
                    buf.extend_from_slice(&raw_min2.to_le_bytes());
                    buf.extend_from_slice(&raw_max2.to_le_bytes());
                }
            }

            match f.var_index() {
                None => buf.push(0u8),
                Some(vi) => {
                    buf.push(1u8);
                    buf.extend_from_slice(&(vi as u64).to_le_bytes());
                }
            }
            match f.var_index2() {
                None => buf.push(0u8),
                Some(vi2) => {
                    buf.push(1u8);
                    buf.extend_from_slice(&(vi2 as u64).to_le_bytes());
                }
            }

            buf.extend_from_slice(&f.lambda().to_le_bytes());
            buf.extend_from_slice(&f.expectation().to_le_bytes());
            buf.extend_from_slice(&f.sample_expectation().to_le_bytes());
            buf.extend_from_slice(&f.sample_deviation().to_le_bytes());
            buf.extend_from_slice(&f.contribution().to_le_bytes());
        }

        Ok(buf)
    }

    /// Reconstruct an env-only [`FeaturedSpace`] from a little-endian `MXRS\x01` binary buffer
    /// produced by [`FeaturedSpace::to_model_bytes`].
    ///
    /// Ready immediately for spatial projection (`raw`/`logistic`/`cloglog` & `MaxentRaster`),
    /// `predict_from_env`, `predict`, marginal response curves, `percent_contribution`,
    /// `permutation_importance`, `write_lambdas`, `get_entropy`, `get_loss`, and `space_info`.
    pub fn from_model_bytes(bytes: &[u8]) -> Result<Self, String> {
        let mut cur = 0usize;

        let read_u8 = |b: &[u8], c: &mut usize| -> Result<u8, String> {
            if *c + 1 > b.len() {
                return Err("from_model_bytes: unexpected end of buffer".to_string());
            }
            let v = b[*c];
            *c += 1;
            Ok(v)
        };
        let read_u32 = |b: &[u8], c: &mut usize| -> Result<u32, String> {
            if *c + 4 > b.len() {
                return Err("from_model_bytes: unexpected end of buffer".to_string());
            }
            let mut arr = [0u8; 4];
            arr.copy_from_slice(&b[*c..*c + 4]);
            *c += 4;
            Ok(u32::from_le_bytes(arr))
        };
        let read_u64 = |b: &[u8], c: &mut usize| -> Result<u64, String> {
            if *c + 8 > b.len() {
                return Err("from_model_bytes: unexpected end of buffer".to_string());
            }
            let mut arr = [0u8; 8];
            arr.copy_from_slice(&b[*c..*c + 8]);
            *c += 8;
            Ok(u64::from_le_bytes(arr))
        };
        let read_f64 = |b: &[u8], c: &mut usize| -> Result<f64, String> {
            if *c + 8 > b.len() {
                return Err("from_model_bytes: unexpected end of buffer".to_string());
            }
            let mut arr = [0u8; 8];
            arr.copy_from_slice(&b[*c..*c + 8]);
            *c += 8;
            Ok(f64::from_le_bytes(arr))
        };

        if bytes.len() < MODEL_BYTES_MAGIC.len() || &bytes[..MODEL_BYTES_MAGIC.len()] != MODEL_BYTES_MAGIC {
            return Err("from_model_bytes: invalid or unsupported MXRS magic header".to_string());
        }
        cur += MODEL_BYTES_MAGIC.len();

        let flags = read_u8(bytes, &mut cur)?;
        let num_points = usize::try_from(read_u64(bytes, &mut cur)?)
            .map_err(|_| "from_model_bytes: num_points overflows usize".to_string())?;
        let num_samples = usize::try_from(read_u64(bytes, &mut cur)?)
            .map_err(|_| "from_model_bytes: num_samples overflows usize".to_string())?;
        let linear_predictor_normalizer = read_f64(bytes, &mut cur)?;
        let density_normalizer = read_f64(bytes, &mut cur)?;
        let cached_entropy = read_f64(bytes, &mut cur)?;
        let mean_sample_offset = read_f64(bytes, &mut cur)?;
        let nf = usize::try_from(read_u64(bytes, &mut cur)?)
            .map_err(|_| "from_model_bytes: num_features overflows usize".to_string())?;

        // Each serialized feature occupies at least 63 bytes.
        let min_bytes_per_feature = 63usize;
        if nf > (bytes.len().saturating_sub(cur)) / min_bytes_per_feature {
            return Err("from_model_bytes: truncated feature table".to_string());
        }

        let mut features = Vec::with_capacity(nf);
        let mut lambdas = Vec::with_capacity(nf);
        let mut expectations = Vec::with_capacity(nf);
        let mut sample_expectations = Vec::with_capacity(nf);
        let mut sample_deviations = Vec::with_capacity(nf);
        let mut is_binary_flags = Vec::with_capacity(nf);

        for _ in 0..nf {
            let name_len = read_u32(bytes, &mut cur)? as usize;
            if cur + name_len > bytes.len() {
                return Err("from_model_bytes: truncated feature name".to_string());
            }
            let name = std::str::from_utf8(&bytes[cur..cur + name_len])
                .map_err(|e| format!("from_model_bytes: invalid UTF-8 feature name: {e}"))?
                .to_string();
            cur += name_len;

            let min_val = read_f64(bytes, &mut cur)?;
            let max_val = read_f64(bytes, &mut cur)?;
            let kind_tag = read_u8(bytes, &mut cur)?;

            let kind = match kind_tag {
                0 => FeatureKind::Linear,
                1 => FeatureKind::Quadratic,
                2 => {
                    let min2 = read_f64(bytes, &mut cur)?;
                    let max2 = read_f64(bytes, &mut cur)?;
                    FeatureKind::Product {
                        values2: None,
                        min2,
                        max2,
                    }
                }
                3 => {
                    let threshold = read_f64(bytes, &mut cur)?;
                    FeatureKind::Threshold { threshold }
                }
                4 => {
                    let min_knot = read_f64(bytes, &mut cur)?;
                    let max_knot = read_f64(bytes, &mut cur)?;
                    let rev_flag = read_u8(bytes, &mut cur)?;
                    if !(min_knot < max_knot) {
                        return Err(
                            "from_model_bytes: invalid HingeFeature knots (min_knot >= max_knot)"
                                .to_string(),
                        );
                    }
                    FeatureKind::Hinge {
                        min_knot,
                        max_knot,
                        reverse: rev_flag != 0,
                    }
                }
                5 => {
                    let target = read_f64(bytes, &mut cur)?;
                    FeatureKind::Binary { target }
                }
                6 => {
                    let raw_min = read_f64(bytes, &mut cur)?;
                    let raw_max = read_f64(bytes, &mut cur)?;
                    FeatureKind::QuadraticJava { raw_min, raw_max }
                }
                7 => {
                    let raw_min1 = read_f64(bytes, &mut cur)?;
                    let raw_max1 = read_f64(bytes, &mut cur)?;
                    let raw_min2 = read_f64(bytes, &mut cur)?;
                    let raw_max2 = read_f64(bytes, &mut cur)?;
                    FeatureKind::ProductJava {
                        values2: None,
                        raw_min1,
                        raw_max1,
                        raw_min2,
                        raw_max2,
                    }
                }
                other => {
                    return Err(format!(
                        "from_model_bytes: unknown FeatureKind tag {other}"
                    ));
                }
            };

            let var_index = match read_u8(bytes, &mut cur)? {
                0 => None,
                1 => Some(
                    usize::try_from(read_u64(bytes, &mut cur)?)
                        .map_err(|_| "from_model_bytes: var_index overflows usize".to_string())?,
                ),
                t => {
                    return Err(format!(
                        "from_model_bytes: invalid var_index presence tag {t}"
                    ));
                }
            };
            let var_index2 = match read_u8(bytes, &mut cur)? {
                0 => None,
                1 => Some(
                    usize::try_from(read_u64(bytes, &mut cur)?)
                        .map_err(|_| "from_model_bytes: var_index2 overflows usize".to_string())?,
                ),
                t => {
                    return Err(format!(
                        "from_model_bytes: invalid var_index2 presence tag {t}"
                    ));
                }
            };

            let lambda = read_f64(bytes, &mut cur)?;
            let expectation = read_f64(bytes, &mut cur)?;
            let sample_expectation = read_f64(bytes, &mut cur)?;
            let sample_deviation = read_f64(bytes, &mut cur)?;
            let contribution = read_f64(bytes, &mut cur)?;

            let feat = Feature {
                name,
                kind,
                lambda,
                min_val,
                max_val,
                values: None,
                var_index,
                var_index2,
                expectation,
                sample_expectation,
                sample_deviation,
                contribution,
            };
            is_binary_flags.push(feat.is_binary());
            lambdas.push(lambda);
            expectations.push(expectation);
            sample_expectations.push(sample_expectation);
            sample_deviations.push(sample_deviation);
            features.push(Arc::new(RwLock::new(feat)));
        }

        if cur != bytes.len() {
            return Err(format!(
                "from_model_bytes: trailing unparsed bytes ({} extra)",
                bytes.len() - cur
            ));
        }

        let fs = Self {
            num_points,
            sample_indices: Vec::new(),
            features,
            feature_matrix: Arc::new(Vec::new()),
            col_supports: Arc::new(Vec::new()),
            lambdas,
            expectations,
            sample_expectations,
            sample_deviations,
            is_binary_flags,
            dense_cols_buf: Vec::new(),
            dense_sums_buf: Vec::new(),
            density: Vec::new(),
            linear_predictor: Vec::new(),
            bias_weights: None,
            prior_log_offsets: None,
            mean_sample_offset,
            linear_predictor_normalizer,
            density_normalizer,
            entropy_bits: AtomicU64::new(ENTROPY_DIRTY_BITS),
            provider: None,
            streaming_eval: false,
            serialized_num_samples: Some(num_samples),
            serialized_has_bias: (flags & MODEL_FLAG_HAS_BIAS) != 0,
            serialized_has_prior_offsets: (flags & MODEL_FLAG_HAS_PRIOR_OFFSETS) != 0,
            deserialized_env_only: true,
        };
        fs.set_cached_entropy(cached_entropy);
        Ok(fs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary_saturated_sample_expectation_uses_java_1_over_2m_rule() {
        // 5 background points, threshold at 0.5 -> [0, 0, 1, 1, 1];
        // samples at [2, 3, 4] -> all 1.0 -> mid = 1.0, std = 0.0 -> dev = 1 / (2 * 3) = 1/6.
        let vals = Arc::new(vec![0.1, 0.2, 0.6, 0.8, 0.9]);
        let feat = Arc::new(RwLock::new(Feature::new_threshold(vals, "v_t1", 0.5)));
        let mut fs = FeaturedSpace::new(5, vec![2, 3, 4], vec![Arc::clone(&feat)], None).unwrap();
        fs.set_sample_expectations(1.0, 0.001).unwrap();

        let guard = feat.read().unwrap();
        assert!((guard.sample_expectation() - 1.0).abs() < 1e-15);
        assert!((guard.sample_deviation() - (1.0 / 6.0)).abs() < 1e-15);
    }

    #[test]
    fn uniform_and_biased_weights_and_lambdas_roundtrip() {
        let n = 20usize;
        let vals: Vec<f64> = (0..n).map(|i| (i as f64) / ((n - 1) as f64)).collect();
        let mut f1 = Feature::new_linear(Arc::new(vals.clone()), "bio1_linear", 0.0, 1.0);
        f1.set_var_index(Some(0));
        let feat = Arc::new(RwLock::new(f1));

        let mut fs = FeaturedSpace::new(n, vec![15, 16, 17, 18, 19], vec![feat], None).unwrap();
        assert!((fs.get_entropy() - (n as f64).ln()).abs() < 1e-12);
        let res = fs.train(100, 1e-5, 1.0, 0.001).unwrap();
        assert!(res.loss.is_finite());

        let tmp = std::env::temp_dir().join(format!(
            "maxentrust_phase3_test_{}.lambdas",
            std::process::id()
        ));
        let tmp_str = tmp.to_string_lossy().to_string();
        fs.write_lambdas(&tmp_str).unwrap();

        let mut f2 = Feature::new_linear(Arc::new(vals), "bio1_linear", 0.0, 1.0);
        f2.set_var_index(Some(0));
        let mut fs2 = FeaturedSpace::new(
            n,
            vec![15, 16, 17, 18, 19],
            vec![Arc::new(RwLock::new(f2))],
            None,
        )
        .unwrap();
        fs2.read_lambdas(&tmp_str).unwrap();
        let _ = std::fs::remove_file(&tmp);

        let w1 = fs.get_weights();
        let w2 = fs2.get_weights();
        for (a, b) in w1.iter().zip(w2.iter()) {
            assert!((a - b).abs() < 1e-14);
        }
        let raw_low = fs2.predict_raw_java_from_env(&[-50.0]).unwrap();
        let raw_min = fs2.predict_raw_java_from_env(&[0.0]).unwrap();
        assert!((raw_low - raw_min).abs() < 1e-15);
    }

    #[test]
    fn prior_log_offsets_monotone_sequential_loss_and_softmax_prior() {
        use crate::sequential::{Sequential, SequentialParams};

        let n = 80usize;
        let v1: Vec<f64> = (0..n).map(|i| (i as f64) / ((n - 1) as f64)).collect();
        let v2: Vec<f64> = (0..n)
            .map(|i| (((i * 7 + 3) % n) as f64) / ((n - 1) as f64))
            .collect();
        let cols = vec![
            ("bio1".to_string(), Arc::new(v1)),
            ("bio2".to_string(), Arc::new(v2)),
        ];
        let cfg = FeatureConfig::default();
        let raw_feats = FeatureGenerator::generate_shared(&cols, &cfg, &[]);
        let feats: Vec<Arc<RwLock<Feature>>> =
            raw_feats.into_iter().map(|f| Arc::new(RwLock::new(f))).collect();

        let sample_idx: Vec<usize> = (55..75).collect();
        let mut fs = FeaturedSpace::new(n, sample_idx.clone(), feats, None).unwrap();

        // Non-uniform physiological prior log-offsets o_i
        let offsets: Vec<f64> = (0..n).map(|i| -2.0 + 3.5 * ((i as f64) / (n as f64))).collect();
        fs.set_prior_log_offsets(Some(offsets.clone())).unwrap();
        assert!(fs.has_prior_offsets());

        // At lambda = 0, weights must match exact softmax(o_i) and loss must equal
        // ln(sum_i exp(o_i)) - mean_{s in sample_idx} o_s.
        let max_o = offsets.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let z_exact: f64 = offsets.iter().map(|&o| (o - max_o).exp()).sum();
        let mean_s: f64 = sample_idx.iter().map(|&idx| offsets[idx]).sum::<f64>()
            / (sample_idx.len() as f64);
        let expected_loss0 = max_o + z_exact.ln() - mean_s;

        fs.set_sample_expectations(1.0, 0.001).unwrap();
        assert!((fs.get_loss().unwrap() - expected_loss0).abs() < 1e-12);
        let w0 = fs.get_weights();
        for (i, &wi) in w0.iter().enumerate() {
            let exact_p = (offsets[i] - max_o).exp() / z_exact;
            assert!((wi - exact_p).abs() < 1e-13);
        }

        // Verify Sequential::fit decreases regularized loss monotonically at every iteration!
        let params = SequentialParams {
            max_iter: 80,
            disable_convergence_test: true,
            ..SequentialParams::default()
        };
        let checkpoints: Vec<i32> = (0..=80).collect();
        let (res, snaps) = {
            let mut opt = Sequential::new(&mut fs, params).unwrap();
            opt.fit_with_checkpoints(&checkpoints).unwrap()
        };
        assert_eq!(snaps.len(), 81);
        for pair in snaps.windows(2) {
            assert!(
                pair[1].loss <= pair[0].loss + 1e-13,
                "Non-monotone Sequential loss with prior_log_offsets at iter {}: {} -> {}",
                pair[1].iteration,
                pair[0].loss,
                pair[1].loss
            );
        }
        assert!(res.loss < snaps[0].loss - 0.05);
    }

    #[test]
    fn model_bytes_roundtrip_preserves_all_feature_kinds_and_predictions() {
        use crate::importance::percent_contribution;
        use crate::response_curve::marginal_fixed;
        use crate::sequential::{Sequential, SequentialParams};

        let n = 90usize;
        let v1: Vec<f64> = (0..n).map(|i| 5.0 + 20.0 * (i as f64) / ((n - 1) as f64)).collect();
        let v2: Vec<f64> = (0..n)
            .map(|i| 100.0 + 800.0 * (((i * 11 + 5) % n) as f64) / ((n - 1) as f64))
            .collect();
        let v3: Vec<f64> = (0..n).map(|i| ((i % 3) + 1) as f64).collect();

        let cols = vec![
            ("bio1".to_string(), Arc::new(v1)),
            ("bio12".to_string(), Arc::new(v2)),
            ("biome".to_string(), Arc::new(v3)),
        ];
        let cfg = FeatureConfig {
            linear: true,
            quadratic: true,
            product: true,
            threshold: true,
            hinge: true,
            n_thresholds: 5,
            n_hinges: 5,
            ..FeatureConfig::default()
        };
        let raw_feats = FeatureGenerator::generate_shared(&cols, &cfg, &[2]);
        let feats: Vec<Arc<RwLock<Feature>>> =
            raw_feats.into_iter().map(|f| Arc::new(RwLock::new(f))).collect();
        let bias: Vec<f64> = (0..n).map(|i| 0.5 + ((i % 5) as f64) * 0.2).collect();
        let offsets: Vec<f64> = (0..n).map(|i| -0.5 + (i as f64) * 0.01).collect();

        let sample_idx: Vec<usize> = (60..85).collect();
        let mut fs = FeaturedSpace::new(n, sample_idx, feats, Some(bias)).unwrap();
        fs.set_prior_log_offsets(Some(offsets)).unwrap();

        {
            let mut opt = Sequential::new(&mut fs, SequentialParams::default()).unwrap();
            opt.fit().unwrap();
        }

        let bytes = fs.to_model_bytes().unwrap();
        assert_eq!(&bytes[..5], b"MXRS\x01");
        let fs2 = FeaturedSpace::from_model_bytes(&bytes).unwrap();

        // Bit-identical metadata, entropy, loss, and re-serialized bytes
        assert_eq!(fs2.num_points(), fs.num_points());
        assert_eq!(fs2.num_samples(), fs.num_samples());
        assert_eq!(fs2.num_features(), fs.num_features());
        assert_eq!(fs2.has_bias(), fs.has_bias());
        assert_eq!(fs2.has_prior_offsets(), fs.has_prior_offsets());
        assert_eq!(
            fs2.get_linear_predictor_normalizer().to_bits(),
            fs.get_linear_predictor_normalizer().to_bits()
        );
        assert_eq!(
            fs2.get_density_normalizer().to_bits(),
            fs.get_density_normalizer().to_bits()
        );
        assert_eq!(fs2.get_entropy().to_bits(), fs.get_entropy().to_bits());
        assert_eq!(
            fs2.get_loss().unwrap().to_bits(),
            fs.get_loss().unwrap().to_bits()
        );
        assert_eq!(fs2.to_model_bytes().unwrap(), bytes);

        // Bit-identical raw / logistic / cloglog predictions across test points
        for pt in [
            [10.0, 350.0, 1.0],
            [18.5, 620.0, 2.0],
            [24.0, 880.0, 3.0],
            [-5.0, 1200.0, 2.0],
        ] {
            assert_eq!(
                fs2.predict_raw_java_from_env(&pt).unwrap().to_bits(),
                fs.predict_raw_java_from_env(&pt).unwrap().to_bits()
            );
            assert_eq!(
                fs2.predict_logistic_java_from_env(&pt).unwrap().to_bits(),
                fs.predict_logistic_java_from_env(&pt).unwrap().to_bits()
            );
            assert_eq!(
                fs2.predict_cloglog_java_from_env(&pt).unwrap().to_bits(),
                fs.predict_cloglog_java_from_env(&pt).unwrap().to_bits()
            );
        }

        // Bit-identical response curves and percent_contribution
        let var_names = vec![
            "bio1".to_string(),
            "bio12".to_string(),
            "biome".to_string(),
        ];
        let rc1 = marginal_fixed(&fs, &[15.0, 450.0, 2.0], &var_names, 0, 5.0, 25.0, 25).unwrap();
        let rc2 = marginal_fixed(&fs2, &[15.0, 450.0, 2.0], &var_names, 0, 5.0, 25.0, 25).unwrap();
        assert_eq!(rc1, rc2);

        let pc1 = percent_contribution(&fs, &var_names).unwrap();
        let pc2 = percent_contribution(&fs2, &var_names).unwrap();
        assert_eq!(pc1, pc2);

        // Corrupted / truncated bytes rejected cleanly without panic
        assert!(FeaturedSpace::from_model_bytes(b"NOPE\x01").is_err());
        assert!(FeaturedSpace::from_model_bytes(&bytes[..bytes.len() - 3]).is_err());
    }
}
