#![forbid(unsafe_code)]
//! CRAN-safe scoped Rayon parallel cross-validation engine, warm-started
//! $\beta$-multiplier regularization paths, deterministic spatial-block fold
//! assignment, and leakage-free nested spatial `ENMeval` model selection.

use std::cmp::Ordering;
use std::sync::{Arc, RwLock};

use crate::evaluation::ModelEvaluation;
use crate::feature::{FeatureConfig, FeatureGenerator};
use crate::featured_space::{FeaturedSpace, SharedFeatureSpace};
use crate::sequential::{Sequential, SequentialParams};

/// Deterministic SplitMix64 + Xoshiro256** PRNG for reproducible fold shuffling and pROC seeds.
struct SplitMixRng {
    s: [u64; 4],
}

impl SplitMixRng {
    #[inline]
    fn splitmix64(state: &mut u64) -> u64 {
        *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn new(seed: u64) -> Self {
        let mut sm = seed;
        Self {
            s: [
                Self::splitmix64(&mut sm),
                Self::splitmix64(&mut sm),
                Self::splitmix64(&mut sm),
                Self::splitmix64(&mut sm),
            ],
        }
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        let result = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        result
    }

    #[inline]
    fn gen_index(&mut self, bound: usize) -> usize {
        if bound <= 1 {
            return 0;
        }
        let b = bound as u64;
        let threshold = b.wrapping_neg() % b;
        loop {
            let r = self.next_u64();
            if r >= threshold {
                return (r % b) as usize;
            }
        }
    }
}

/// Draw a deterministic 1-based sample of `size` integers from `1..=n` without mutating
/// R's global `.Random.seed`.
pub fn seeded_sample_int_1based(
    n: usize,
    size: usize,
    replace: bool,
    seed: i32,
) -> Result<Vec<i32>, String> {
    if size == 0 {
        return Ok(Vec::new());
    }
    if n == 0 {
        return Err("cannot take a sample larger than the population".to_string());
    }
    if !replace && size > n {
        return Err(
            "cannot take a sample larger than the population when 'replace = FALSE'".to_string(),
        );
    }
    if n > i32::MAX as usize {
        return Err("n exceeds i32::MAX".to_string());
    }

    let seed_u64 = (seed as i64).unsigned_abs();
    let mut rng = SplitMixRng::new(seed_u64);

    if replace {
        let mut out = Vec::with_capacity(size);
        for _ in 0..size {
            out.push((rng.gen_index(n) + 1) as i32);
        }
        return Ok(out);
    }

    if n <= 65_536 || size >= n / 2 {
        let mut pool: Vec<i32> = (1..=n as i32).collect();
        for i in 0..size {
            let j = i + rng.gen_index(n - i);
            pool.swap(i, j);
        }
        pool.truncate(size);
        Ok(pool)
    } else {
        let mut map: std::collections::HashMap<usize, usize> =
            std::collections::HashMap::with_capacity(size * 2);
        let mut out = Vec::with_capacity(size);
        for i in 0..size {
            let j = i + rng.gen_index(n - i);
            let val_j = map.get(&j).copied().unwrap_or(j);
            let val_i = map.get(&i).copied().unwrap_or(i);
            map.insert(j, val_i);
            out.push((val_j + 1) as i32);
        }
        Ok(out)
    }
}

// ============================================================================
// 1. CRAN-Safe Scoped Thread Limiter & Executor
// ============================================================================

/// Pure helper resolving effective thread count given explicit `_R_CHECK_LIMIT_CORES_`
/// and `OMP_THREAD_LIMIT` environment values.
pub fn resolve_n_threads_with_env(
    requested: i32,
    r_check_limit_cores: Option<&str>,
    omp_thread_limit: Option<&str>,
) -> usize {
    let mut threads = if requested == 1 {
        1usize
    } else if requested <= 0 {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
    } else {
        requested as usize
    };

    if let Some(raw) = r_check_limit_cores {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && trimmed != "0" && !trimmed.eq_ignore_ascii_case("false") {
            threads = threads.min(2);
        }
    }

    if let Some(raw) = omp_thread_limit
        && let Ok(omp_cap) = raw.trim().parse::<usize>()
        && omp_cap >= 1
    {
        threads = threads.min(omp_cap);
    }

    threads.max(1)
}

/// Resolve the CRAN-safe thread count for a parallel job:
/// - `requested == 1` -> `1`
/// - `requested <= 0` -> `std::thread::available_parallelism()` (fallback `1`)
/// - `requested > 1` -> `requested as usize`
/// - Capped to `<= 2` whenever `_R_CHECK_LIMIT_CORES_` is set to any truthy value
///   (anything other than `""`, `"0"`, `"false"`, `"FALSE"`), and capped by
///   `OMP_THREAD_LIMIT` if set to a positive integer.
pub fn resolve_n_threads(requested: i32) -> usize {
    let r_limit = std::env::var("_R_CHECK_LIMIT_CORES_").ok();
    let omp_limit = std::env::var("OMP_THREAD_LIMIT").ok();
    resolve_n_threads_with_env(requested, r_limit.as_deref(), omp_limit.as_deref())
}

/// Execute `f` across `items` preserving exact input order (`0..items.len()`).
///
/// - When `threads <= 1`, `items.len() <= 1`, or `#[cfg(not(feature = "parallel"))]`,
///   executes directly on the calling thread with zero `ThreadPool` allocation overhead.
/// - When `threads > 1` under `#[cfg(feature = "parallel")]`, builds a **local scoped**
///   `rayon::ThreadPool` (`ThreadPoolBuilder::new().num_threads(threads).build()`) and
///   executes inside `pool.install(|| ...)` — never touching Rayon's global thread pool.
pub fn execute_scoped_map<T, R, F>(
    items: Vec<T>,
    requested_threads: i32,
    f: F,
) -> Result<(Vec<R>, usize), String>
where
    T: Send,
    R: Send,
    F: Fn(T) -> R + Sync + Send,
{
    let threads = resolve_n_threads(requested_threads);

    #[cfg(feature = "parallel")]
    {
        if threads <= 1 || items.len() <= 1 {
            let out: Vec<R> = items.into_iter().map(f).collect();
            return Ok((out, 1.min(threads)));
        }
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .map_err(|e| format!("Failed to construct scoped Rayon ThreadPool: {e}"))?;
        let out: Vec<R> = pool.install(|| {
            use rayon::prelude::*;
            items.into_par_iter().map(f).collect()
        });
        Ok((out, threads))
    }

    #[cfg(not(feature = "parallel"))]
    {
        let _ = threads;
        let out: Vec<R> = items.into_iter().map(f).collect();
        Ok((out, 1))
    }
}

// ============================================================================
// 2. Warm-Started Beta-Multiplier Regularization Path
// ============================================================================

/// Summary and fitted weights for a single $\beta$-multiplier along a regularization path.
#[derive(Debug, Clone)]
pub struct RegularizationPathStep {
    pub beta_multiplier: f64,
    pub loss: f64,
    pub unreg_loss: f64,
    pub entropy: f64,
    pub iterations: usize,
    pub converged: bool,
    pub n_active_features: usize,
    pub lambdas: Vec<f64>,
}

/// Complete regularization path across one or more $\beta$-multipliers.
#[derive(Debug, Clone)]
pub struct RegularizationPathResult {
    pub steps: Vec<RegularizationPathStep>,
    pub feature_names: Vec<String>,
}

/// Fit a sequence of $\beta$-multiplier models on `space`, optionally warm-starting
/// in descending `beta_multiplier` order (reusing the converged `lambdas` of each larger
/// $\beta$ as the initial point for the next smaller $\beta$) and returning results
/// ordered to match `beta_multipliers`.
pub fn run_regularization_path(
    space: &mut FeaturedSpace,
    beta_multipliers: &[f64],
    max_iter: usize,
    convergence_threshold: f64,
    min_deviation: f64,
    warm_start: bool,
) -> Result<RegularizationPathResult, String> {
    if beta_multipliers.is_empty() {
        return Err(
            "run_regularization_path: beta_multipliers must contain at least one value".to_string(),
        );
    }
    for (i, &b) in beta_multipliers.iter().enumerate() {
        if !b.is_finite() || b < 0.0 {
            return Err(format!(
                "run_regularization_path: beta_multipliers[{i}] ({b}) must be finite and >= 0"
            ));
        }
    }
    if !convergence_threshold.is_finite() || convergence_threshold < 0.0 {
        return Err(
            "run_regularization_path: convergence_threshold must be finite and >= 0".to_string(),
        );
    }
    if !min_deviation.is_finite() || min_deviation < 0.0 {
        return Err("run_regularization_path: min_deviation must be finite and >= 0".to_string());
    }

    let nf = space.num_features();
    let feature_names = space.feature_names()?;
    let zeros = vec![0.0_f64; nf];
    let n_betas = beta_multipliers.len();

    let mut exec_order: Vec<usize> = (0..n_betas).collect();
    if warm_start {
        // Descending beta order: strongest L1 regularization first, progressively relaxing.
        exec_order.sort_by(|&a, &b| {
            beta_multipliers[b]
                .total_cmp(&beta_multipliers[a])
                .then_with(|| a.cmp(&b))
        });
    }

    let mut steps_opt: Vec<Option<RegularizationPathStep>> = vec![None; n_betas];
    space.set_lambdas(&zeros)?;

    for (run_idx, &orig_idx) in exec_order.iter().enumerate() {
        let beta = beta_multipliers[orig_idx];
        if !warm_start && run_idx > 0 {
            space.set_lambdas(&zeros)?;
        }

        let params = SequentialParams {
            max_iter,
            convergence_threshold,
            beta_multiplier: beta,
            min_deviation,
            ..SequentialParams::default()
        };
        let mut opt = Sequential::new(space, params)?;
        if warm_start && run_idx > 0 {
            opt.set_warm_start(true);
        }
        let fit = opt.fit()?;
        let unreg_loss = space.get_loss()?;
        let n_active = fit.lambdas.iter().filter(|&&l| l.abs() > 0.0).count();

        steps_opt[orig_idx] = Some(RegularizationPathStep {
            beta_multiplier: beta,
            loss: fit.loss,
            unreg_loss,
            entropy: fit.entropy,
            iterations: fit.iterations,
            converged: fit.converged,
            n_active_features: n_active,
            lambdas: fit.lambdas,
        });
    }

    let steps: Vec<RegularizationPathStep> = steps_opt
        .into_iter()
        .map(|s| s.expect("all beta steps populated"))
        .collect();

    // Leave `space` synchronized with the final caller-ordered beta_multiplier.
    if let Some(last) = steps.last() {
        space.set_lambdas(&last.lambdas)?;
        space.set_sample_expectations(last.beta_multiplier, min_deviation)?;
    }

    Ok(RegularizationPathResult {
        steps,
        feature_names,
    })
}

// ============================================================================
// 3. Deterministic Spatial-Block Fold Assignment
// ============================================================================

/// Spatial block partitioning strategy for [`assign_spatial_blocks`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpatialBlockMethod {
    /// Generalized Latin/checkerboard grid coloring separating adjacent cells.
    Checkerboard,
    /// Intact rectangular `nx x ny` spatial blocks distributed across `1..=k`.
    Grid,
    /// Non-overlapping contiguous latitude (`y`) bands distributed across `1..=k`.
    LatBands,
}

impl SpatialBlockMethod {
    /// Parse `"checkerboard"`, `"grid"`, or `"lat_bands"` (case-insensitive).
    pub fn parse(method: &str) -> Result<Self, String> {
        match method.trim().to_ascii_lowercase().as_str() {
            "checkerboard" => Ok(Self::Checkerboard),
            "grid" => Ok(Self::Grid),
            "lat_bands" | "latbands" => Ok(Self::LatBands),
            other => Err(format!(
                "Invalid spatial block method '{other}': expected 'checkerboard', 'grid', or 'lat_bands'"
            )),
        }
    }
}

/// Output of [`assign_spatial_blocks`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpatialBlocksResult {
    /// 1-based fold assignments in `1..=k` of length `xs.len()`.
    pub folds: Vec<i32>,
    /// Number of distinct occupied spatial blocks before fold mapping.
    pub occupied_blocks: usize,
    /// `true` if extreme spatial clumping left `< k` distinct spatial blocks occupied,
    /// triggering deterministic redistribution so all `1..=k` folds remain populated.
    pub fallback_used: bool,
}

#[inline]
fn bin_coord(v: f64, vmin: f64, vmax: f64, n_bins: usize) -> usize {
    if n_bins <= 1 || !(vmax > vmin) {
        return 0;
    }
    let t = ((v - vmin) / (vmax - vmin)).clamp(0.0, 1.0);
    ((t * (n_bins as f64)).floor() as usize).min(n_bins - 1)
}

/// Assign `n` coordinates `(xs, ys)` deterministically into `1..=k` spatial folds.
pub fn assign_spatial_blocks(
    xs: &[f64],
    ys: &[f64],
    k: usize,
    nx: usize,
    ny: usize,
    method: SpatialBlockMethod,
) -> Result<SpatialBlocksResult, String> {
    let n = xs.len();
    if ys.len() != n {
        return Err("assign_spatial_blocks: xs and ys must have equal length".to_string());
    }
    if k < 2 {
        return Err("assign_spatial_blocks: k must be >= 2".to_string());
    }
    if n < k {
        return Err(format!(
            "assign_spatial_blocks: number of occurrences ({n}) must be >= k ({k})"
        ));
    }
    if nx == 0 || ny == 0 {
        return Err("assign_spatial_blocks: nx and ny must be >= 1".to_string());
    }
    for i in 0..n {
        if !xs[i].is_finite() || !ys[i].is_finite() {
            return Err(format!(
                "assign_spatial_blocks: coordinates at row {} must be finite",
                i + 1
            ));
        }
    }

    let xmin = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let xmax = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let ymin = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let ymax = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);

    // Compute per-point spatial block IDs and initial fold proposals in 1..=k.
    let mut block_ids = vec![0usize; n];
    let mut folds = vec![1i32; n];

    match method {
        SpatialBlockMethod::Checkerboard => {
            let stride = if k <= 3 { 1 } else { 2 };
            for i in 0..n {
                let cx = bin_coord(xs[i], xmin, xmax, nx);
                let cy = bin_coord(ys[i], ymin, ymax, ny);
                block_ids[i] = cy * nx + cx;
                folds[i] = (((cx + stride * cy) % k) + 1) as i32;
            }
        }
        SpatialBlockMethod::Grid => {
            for i in 0..n {
                let cx = bin_coord(xs[i], xmin, xmax, nx);
                let cy = bin_coord(ys[i], ymin, ymax, ny);
                block_ids[i] = cy * nx + cx;
            }
            let mut distinct_blocks: Vec<usize> = block_ids.clone();
            distinct_blocks.sort_unstable();
            distinct_blocks.dedup();
            for i in 0..n {
                let rank = distinct_blocks
                    .binary_search(&block_ids[i])
                    .expect("block_id present");
                folds[i] = ((rank % k) + 1) as i32;
            }
        }
        SpatialBlockMethod::LatBands => {
            // Group identical latitudes together so tied latitudes never split across folds,
            // then partition distinct sorted latitudes into `n_bands = ny.max(k)` contiguous bands.
            let mut order: Vec<usize> = (0..n).collect();
            order.sort_by(|&a, &b| ys[a].total_cmp(&ys[b]).then_with(|| xs[a].total_cmp(&xs[b])));

            let mut distinct_y_groups: Vec<Vec<usize>> = Vec::new();
            for idx in order {
                if let Some(last_grp) = distinct_y_groups.last_mut()
                    && ys[last_grp[0]] == ys[idx]
                {
                    last_grp.push(idx);
                } else {
                    distinct_y_groups.push(vec![idx]);
                }
            }

            let n_bands = ny.max(k).min(distinct_y_groups.len()).max(1);
            let mut seen = 0usize;
            for (g_idx, grp) in distinct_y_groups.iter().enumerate() {
                let band = if distinct_y_groups.len() <= n_bands {
                    g_idx
                } else {
                    ((seen * n_bands) / n).min(n_bands - 1)
                };
                for &pt_idx in grp {
                    block_ids[pt_idx] = band;
                    folds[pt_idx] = ((band % k) + 1) as i32;
                }
                seen += grp.len();
            }
        }
    }

    let mut distinct_blocks: Vec<usize> = block_ids.clone();
    distinct_blocks.sort_unstable();
    distinct_blocks.dedup();
    let occupied_blocks = distinct_blocks.len();

    // Check whether all folds 1..=k are populated.
    let count_populated = |fs: &[i32]| -> usize {
        let mut counts = vec![0usize; k];
        for &f in fs {
            counts[(f as usize) - 1] += 1;
        }
        counts.into_iter().filter(|&c| c > 0).count()
    };

    if count_populated(&folds) < k && occupied_blocks >= k {
        // Enough distinct spatial blocks exist (e.g. checkerboard modular collision on sparse blocks):
        // remap intact spatial blocks round-robin in spatial order without splitting any block!
        for i in 0..n {
            let rank = distinct_blocks
                .binary_search(&block_ids[i])
                .expect("block_id present");
            folds[i] = ((rank % k) + 1) as i32;
        }
    }

    let mut fallback_used = false;
    if count_populated(&folds) < k {
        // Fewer than `k` distinct spatial blocks were occupied (degenerate / hyper-clumped coords):
        // deterministically assign points sorted by (y, x, index) round-robin to guarantee all 1..=k folds exist.
        fallback_used = true;
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&a, &b| {
            ys[a]
                .total_cmp(&ys[b])
                .then_with(|| xs[a].total_cmp(&xs[b]))
                .then_with(|| a.cmp(&b))
        });
        for (rank, idx) in order.into_iter().enumerate() {
            folds[idx] = ((rank % k) + 1) as i32;
        }
    }

    Ok(SpatialBlocksResult {
        folds,
        occupied_blocks,
        fallback_used,
    })
}

/// Deterministic seeded random `k`-fold assignment returning 1-based folds in `1..=k`.
pub fn assign_random_folds(n: usize, k: usize, seed: u64) -> Result<Vec<i32>, String> {
    if k < 2 {
        return Err("assign_random_folds: k must be >= 2".to_string());
    }
    if n < k {
        return Err(format!(
            "assign_random_folds: number of occurrences ({n}) must be >= k ({k})"
        ));
    }
    let mut perm: Vec<usize> = (0..n).collect();
    let mut rng = SplitMixRng::new(seed);
    for i in (1..n).rev() {
        let j = rng.gen_index(i + 1);
        perm.swap(i, j);
    }
    let mut folds = vec![1i32; n];
    for (rank, idx) in perm.into_iter().enumerate() {
        folds[idx] = ((rank % k) + 1) as i32;
    }
    Ok(folds)
}

// ============================================================================
// 4. Parallel Spatial CV & Leakage-Free Nested ENMeval Engine
// ============================================================================

/// Specification of one candidate feature-class combination in `maxent_enmeval`.
#[derive(Debug, Clone)]
pub struct FeatureClassSpec {
    /// Human-readable `+`-joined feature class string (e.g. `"linear+quadratic+hinge"`).
    pub label: String,
    /// Compact ENMeval code (e.g. `"L"`, `"LQ"`, `"LQH"`, `"LQPTH"`).
    pub fc_code: String,
    /// Underlying canonical feature type names.
    pub types: Vec<String>,
    /// Feature generator configuration.
    pub config: FeatureConfig,
}

impl FeatureClassSpec {
    /// Build a [`FeatureClassSpec`] from a list of feature type names (`"linear"`, `"quadratic"`,
    /// `"product"`, `"threshold"`, `"hinge"` or compact codes `"L"`, `"Q"`, `"P"`, `"T"`, `"H"`).
    pub fn from_types(
        raw_types: &[String],
        n_thresholds: usize,
        n_hinges: usize,
    ) -> Result<Self, String> {
        if raw_types.is_empty() {
            return Err("feature_classes entry must not be empty".to_string());
        }
        let mut cfg = FeatureConfig {
            linear: false,
            quadratic: false,
            product: false,
            threshold: false,
            hinge: false,
            n_thresholds,
            n_hinges,
            ..FeatureConfig::default()
        };
        for raw in raw_types {
            let trimmed = raw.trim();
            let lower = trimmed.to_ascii_lowercase();
            match lower.as_str() {
                "linear" | "l" => cfg.linear = true,
                "quadratic" | "q" => cfg.quadratic = true,
                "product" | "p" => cfg.product = true,
                "threshold" | "t" => cfg.threshold = true,
                "hinge" | "h" => cfg.hinge = true,
                _ => {
                    // Support compact multi-letter ENMeval shorthands like "LQH" or "LQ"
                    let upper = trimmed.to_ascii_uppercase();
                    if !upper.is_empty()
                        && upper
                            .chars()
                            .all(|c| matches!(c, 'L' | 'Q' | 'P' | 'T' | 'H'))
                    {
                        for c in upper.chars() {
                            match c {
                                'L' => cfg.linear = true,
                                'Q' => cfg.quadratic = true,
                                'P' => cfg.product = true,
                                'T' => cfg.threshold = true,
                                'H' => cfg.hinge = true,
                                _ => unreachable!(),
                            }
                        }
                    } else {
                        return Err(format!(
                            "Unknown feature class '{trimmed}': expected subset of c('linear', 'quadratic', 'product', 'threshold', 'hinge') or 'L'/'Q'/'P'/'T'/'H'"
                        ));
                    }
                }
            }
        }

        let mut canonical_types = Vec::new();
        let mut code = String::new();
        if cfg.linear {
            canonical_types.push("linear".to_string());
            code.push('L');
        }
        if cfg.quadratic {
            canonical_types.push("quadratic".to_string());
            code.push('Q');
        }
        if cfg.product {
            canonical_types.push("product".to_string());
            code.push('P');
        }
        if cfg.threshold {
            canonical_types.push("threshold".to_string());
            code.push('T');
        }
        if cfg.hinge {
            canonical_types.push("hinge".to_string());
            code.push('H');
        }
        if canonical_types.is_empty() {
            return Err("feature_classes entry enabled zero feature types".to_string());
        }

        Ok(Self {
            label: canonical_types.join("+"),
            fc_code: code,
            types: canonical_types,
            config: cfg,
        })
    }
}

/// Per-fold evaluation metrics for one `(feature_class, beta_multiplier, fold)` run.
#[derive(Debug, Clone)]
pub struct FoldEvalRecord {
    pub fold: usize,
    pub fc_idx: usize,
    pub beta_idx: usize,
    pub beta_multiplier: f64,
    pub n_train: usize,
    pub n_test: usize,
    pub train_loss: f64,
    pub test_ipp_loglik: f64,
    pub test_gain: f64,
    pub test_auc: f64,
    pub test_tss: f64,
    pub omission_10pct: f64,
    pub omission_min: f64,
    pub n_active_features: usize,
    pub iterations: usize,
    pub converged: bool,
}

/// Ranked candidate summary row in `maxent_enmeval()$results`.
#[derive(Debug, Clone)]
pub struct CandidateSummaryRow {
    pub fc_idx: usize,
    pub feature_classes: String,
    pub fc_code: String,
    pub beta_idx: usize,
    pub beta_multiplier: f64,
    pub test_ipp_loglik: f64,
    pub test_ipp_loglik_sd: f64,
    pub test_gain: f64,
    pub test_gain_sd: f64,
    pub test_auc: f64,
    pub test_auc_sd: f64,
    pub test_tss: f64,
    pub test_tss_sd: f64,
    pub omission_10pct: f64,
    pub omission_10pct_sd: f64,
    pub omission_min: f64,
    pub omission_min_sd: f64,
    pub n_active_features: usize,
    pub mean_fold_active_features: f64,
    pub full_loss: f64,
    pub full_entropy: f64,
    pub full_iterations: usize,
}

/// Leakage-free outer-fold evaluation row when `nested = TRUE`.
#[derive(Debug, Clone)]
pub struct NestedOuterFoldRow {
    pub outer_fold: usize,
    pub selected_fc_idx: usize,
    pub selected_feature_classes: String,
    pub selected_fc_code: String,
    pub selected_beta_idx: usize,
    pub selected_beta_multiplier: f64,
    pub inner_cv_ipp_loglik: f64,
    pub n_train: usize,
    pub n_test: usize,
    pub test_ipp_loglik: f64,
    pub test_gain: f64,
    pub test_auc: f64,
    pub p_roc: f64,
    pub p_roc_p_value: f64,
    pub test_tss: f64,
    pub omission_10pct: f64,
    pub omission_min: f64,
    pub n_active_features: usize,
}

/// Input specification for [`run_enmeval`].
pub struct EnmevalRequest {
    pub columns: Vec<(String, Arc<Vec<f64>>)>,
    pub categorical_indices: Vec<usize>,
    pub sample_indices: Vec<usize>,
    pub folds: Vec<i32>,
    pub k: usize,
    pub occ_xy: Option<(Vec<f64>, Vec<f64>)>,
    pub feature_classes: Vec<FeatureClassSpec>,
    pub beta_multipliers: Vec<f64>,
    pub bias_weights: Option<Vec<f64>>,
    pub prior_offsets: Option<Vec<f64>>,
    pub max_iter: usize,
    pub convergence_threshold: f64,
    pub min_deviation: f64,
    pub nested: bool,
    pub n_threads: i32,
    pub seed: u64,
}

/// Complete output of [`run_enmeval`].
pub struct EnmevalOutput {
    pub results: Vec<CandidateSummaryRow>,
    pub fold_results: Vec<FoldEvalRecord>,
    pub best_fc_idx: usize,
    pub best_beta_idx: usize,
    pub best_model: FeaturedSpace,
    pub folds: Vec<i32>,
    pub n_threads_used: usize,
    pub nested_outer_folds: Option<Vec<NestedOuterFoldRow>>,
}

/// R `stats::quantile(..., type = 7)` exact linear interpolation on non-empty slice.
fn quantile_type7(values: &[f64], prob: f64) -> f64 {
    if values.is_empty() {
        return f64::NAN;
    }
    let mut sorted: Vec<f64> = values.iter().copied().filter(|x| x.is_finite()).collect();
    if sorted.is_empty() {
        return f64::NAN;
    }
    sorted.sort_by(f64::total_cmp);
    if sorted.len() == 1 {
        return sorted[0];
    }
    let p = prob.clamp(0.0, 1.0);
    let h = ((sorted.len() - 1) as f64) * p;
    let lo = h.floor() as usize;
    let hi = h.ceil() as usize;
    if lo == hi {
        sorted[lo]
    } else {
        sorted[lo] + (h - (lo as f64)) * (sorted[hi] - sorted[lo])
    }
}

fn mean_and_sd_finite(values: &[f64]) -> (f64, f64) {
    let fin: Vec<f64> = values.iter().copied().filter(|x| x.is_finite()).collect();
    if fin.is_empty() {
        return (f64::NAN, f64::NAN);
    }
    let mean = fin.iter().sum::<f64>() / (fin.len() as f64);
    if fin.len() <= 1 {
        return (mean, 0.0);
    }
    let var = fin
        .iter()
        .map(|&v| {
            let d = v - mean;
            d * d
        })
        .sum::<f64>()
        / ((fin.len() - 1) as f64);
    (mean, var.max(0.0).sqrt())
}

fn compare_metric_desc(a: f64, b: f64) -> Ordering {
    match (a.is_finite(), b.is_finite()) {
        (true, true) => b.total_cmp(&a),
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => Ordering::Equal,
    }
}

fn compare_candidates(a: &CandidateSummaryRow, b: &CandidateSummaryRow) -> Ordering {
    compare_metric_desc(a.test_ipp_loglik, b.test_ipp_loglik)
        .then_with(|| compare_metric_desc(a.test_auc, b.test_auc))
        .then_with(|| a.n_active_features.cmp(&b.n_active_features))
        .then_with(|| a.fc_idx.cmp(&b.fc_idx))
        .then_with(|| a.beta_idx.cmp(&b.beta_idx))
}

struct EvaluatedScores {
    test_ipp_loglik: f64,
    test_gain: f64,
    test_auc: f64,
    test_tss: f64,
    omission_10pct: f64,
    omission_min: f64,
    p_roc: Option<(f64, f64)>,
}

fn evaluate_fitted_fold(
    fs: &FeaturedSpace,
    train_indices: &[usize],
    test_indices: &[usize],
    with_partial_roc: Option<u64>,
) -> Result<EvaluatedScores, String> {
    let n = fs.num_points();
    let lp = fs.linear_predictor_slice();
    let lpn = fs.get_linear_predictor_normalizer();
    let dn = fs.get_density_normalizer();
    let exp_h = fs.get_entropy().exp();

    let mut bg_raw_scale = Vec::with_capacity(n);
    let mut bg_cloglog = Vec::with_capacity(n);
    for &lp_i in lp.iter().take(n) {
        let unnorm = (lp_i - lpn).exp();
        let raw_s = if dn > 0.0 { unnorm / dn } else { unnorm };
        let raw_java = raw_s.min(1.0);
        let cloglog_i = 1.0 - (-exp_h * raw_java).exp();
        bg_raw_scale.push(raw_s);
        bg_cloglog.push(cloglog_i);
    }

    let train_raw: Vec<f64> = train_indices.iter().map(|&idx| bg_raw_scale[idx]).collect();
    let test_raw: Vec<f64> = test_indices.iter().map(|&idx| bg_raw_scale[idx]).collect();
    let test_cloglog: Vec<f64> = test_indices.iter().map(|&idx| bg_cloglog[idx]).collect();

    let ipp = ModelEvaluation::ipp_loglik(&test_raw, &bg_raw_scale, fs.bias_weights())?;
    let test_auc = ModelEvaluation::auc_with_kappa(&test_cloglog, &bg_cloglog).0;
    let test_tss = ModelEvaluation::tss(&test_cloglog, &bg_cloglog)?.max_tss;

    let min_train = train_raw.iter().copied().fold(f64::INFINITY, f64::min);
    let pct10_train = quantile_type7(&train_raw, 0.10);
    let inv_test = 1.0 / (test_raw.len() as f64);
    let omission_min =
        (test_raw.iter().filter(|&&v| v < min_train).count() as f64) * inv_test;
    let omission_10pct =
        (test_raw.iter().filter(|&&v| v < pct10_train).count() as f64) * inv_test;

    let p_roc = if let Some(proc_seed) = with_partial_roc {
        let pr =
            ModelEvaluation::partial_roc(&test_cloglog, &bg_cloglog, 0.05, 500, 0.5, proc_seed)?;
        Some((pr.auc_ratio_mean, pr.p_value))
    } else {
        None
    };

    Ok(EvaluatedScores {
        test_ipp_loglik: ipp.mean_loglik,
        test_gain: ipp.test_gain,
        test_auc,
        test_tss,
        omission_10pct,
        omission_min,
        p_roc,
    })
}

fn run_warm_beta_sweep_on_fold(
    shared: &SharedFeatureSpace,
    fc_idx: usize,
    fold: usize,
    train_indices: Vec<usize>,
    test_indices: Vec<usize>,
    beta_multipliers: &[f64],
    beta_desc_order: &[usize],
    max_iter: usize,
    convergence_threshold: f64,
    min_deviation: f64,
) -> Result<Vec<FoldEvalRecord>, String> {
    let n_train = train_indices.len();
    let n_test = test_indices.len();
    let mut fold_fs = shared.fork_workspace(train_indices.clone())?;
    let n_betas = beta_multipliers.len();
    let mut records_opt: Vec<Option<FoldEvalRecord>> = vec![None; n_betas];

    for (run_pos, &beta_idx) in beta_desc_order.iter().enumerate() {
        let beta = beta_multipliers[beta_idx];
        let params = SequentialParams {
            max_iter,
            convergence_threshold,
            beta_multiplier: beta,
            min_deviation,
            ..SequentialParams::default()
        };
        let mut opt = Sequential::new(&mut fold_fs, params)?;
        if run_pos > 0 {
            opt.set_warm_start(true);
        }
        let fit = opt.fit()?;
        let n_active = fit.lambdas.iter().filter(|&&l| l.abs() > 0.0).count();
        let eval = evaluate_fitted_fold(&fold_fs, &train_indices, &test_indices, None)?;

        records_opt[beta_idx] = Some(FoldEvalRecord {
            fold,
            fc_idx,
            beta_idx,
            beta_multiplier: beta,
            n_train,
            n_test,
            train_loss: fit.loss,
            test_ipp_loglik: eval.test_ipp_loglik,
            test_gain: eval.test_gain,
            test_auc: eval.test_auc,
            test_tss: eval.test_tss,
            omission_10pct: eval.omission_10pct,
            omission_min: eval.omission_min,
            n_active_features: n_active,
            iterations: fit.iterations,
            converged: fit.converged,
        });
    }

    Ok(records_opt
        .into_iter()
        .map(|r| r.expect("all fold beta records populated"))
        .collect())
}

/// Execute parallel spatial cross-validation and (optionally) leakage-free nested spatial CV
/// across a `(feature_classes x beta_multipliers)` grid.
pub fn run_enmeval(req: EnmevalRequest) -> Result<EnmevalOutput, String> {
    if req.columns.is_empty() {
        return Err("maxent_enmeval: data must contain at least one environmental variable".to_string());
    }
    let num_points = req.columns[0].1.len();
    if num_points == 0 {
        return Err("maxent_enmeval: data contains 0 rows".to_string());
    }
    for (nm, col) in &req.columns {
        if col.len() != num_points {
            return Err(format!(
                "maxent_enmeval: column '{nm}' has length {}, expected {num_points}",
                col.len()
            ));
        }
    }
    let m = req.sample_indices.len();
    if req.k < 2 {
        return Err("maxent_enmeval: k must be >= 2".to_string());
    }
    if m < req.k {
        return Err(format!(
            "maxent_enmeval: number of occurrences ({m}) must be >= k ({})",
            req.k
        ));
    }
    if req.folds.len() != m {
        return Err(format!(
            "maxent_enmeval: folds length ({}) must equal sample_indices length ({m})",
            req.folds.len()
        ));
    }
    for (s, &f) in req.folds.iter().enumerate() {
        if f < 1 || (f as usize) > req.k {
            return Err(format!(
                "maxent_enmeval: folds[{}] = {} is outside 1..={}",
                s + 1,
                f,
                req.k
            ));
        }
    }
    for f in 1..=req.k {
        let f_i32 = f as i32;
        let n_test = req.folds.iter().filter(|&&x| x == f_i32).count();
        let n_train = m - n_test;
        if n_test == 0 || n_train == 0 {
            return Err(format!(
                "maxent_enmeval: fold {f} has n_train={n_train}, n_test={n_test}; every fold 1..={} must be non-empty",
                req.k
            ));
        }
    }
    if req.feature_classes.is_empty() {
        return Err("maxent_enmeval: feature_classes must contain at least one specification".to_string());
    }
    if req.beta_multipliers.is_empty() {
        return Err("maxent_enmeval: beta_multipliers must contain at least one value".to_string());
    }
    for (i, &b) in req.beta_multipliers.iter().enumerate() {
        if !b.is_finite() || b < 0.0 {
            return Err(format!(
                "maxent_enmeval: beta_multipliers[{i}] ({b}) must be finite and >= 0"
            ));
        }
    }
    if let Some((ref xs, ref ys)) = req.occ_xy
        && (xs.len() != m || ys.len() != m)
    {
        return Err(format!(
            "maxent_enmeval: xy length ({}) must match sample_indices length ({m})",
            xs.len()
        ));
    }

    let n_fc = req.feature_classes.len();
    let n_betas = req.beta_multipliers.len();

    let mut beta_desc_order: Vec<usize> = (0..n_betas).collect();
    beta_desc_order.sort_by(|&a, &b| {
        req.beta_multipliers[b]
            .total_cmp(&req.beta_multipliers[a])
            .then_with(|| a.cmp(&b))
    });

    // 1. Precompute ONE zero-copy `SharedFeatureSpace` per feature-class combination!
    let mut shared_spaces: Vec<SharedFeatureSpace> = Vec::with_capacity(n_fc);
    for spec in &req.feature_classes {
        let raw_feats = FeatureGenerator::generate_shared(
            &req.columns,
            &spec.config,
            &req.categorical_indices,
        );
        if raw_feats.is_empty() {
            return Err(format!(
                "maxent_enmeval: feature class '{}' produced 0 features",
                spec.label
            ));
        }
        let arc_feats: Vec<Arc<RwLock< crate::feature::Feature >>> = raw_feats
            .into_iter()
            .map(|f| Arc::new(RwLock::new(f)))
            .collect();
        let mut base_fs = FeaturedSpace::new(
            num_points,
            req.sample_indices.clone(),
            arc_feats,
            req.bias_weights.clone(),
        )?;
        if let Some(ref po) = req.prior_offsets {
            base_fs.set_prior_log_offsets(Some(po.clone()))?;
        }
        shared_spaces.push(base_fs.share_workspace()?);
    }

    // 2. Build outer `(fc_idx, fold)` tasks + full-dataset `(fc_idx)` path tasks and run on scoped pool.
    struct OuterFoldTask {
        fc_idx: usize,
        fold: usize,
        train_indices: Vec<usize>,
        test_indices: Vec<usize>,
    }

    let mut outer_tasks: Vec<OuterFoldTask> = Vec::with_capacity(n_fc * req.k);
    for fc_idx in 0..n_fc {
        for fold in 1..=req.k {
            let f_i32 = fold as i32;
            let mut train_indices = Vec::with_capacity(m);
            let mut test_indices = Vec::new();
            for (s, &idx) in req.sample_indices.iter().enumerate() {
                if req.folds[s] == f_i32 {
                    test_indices.push(idx);
                } else {
                    train_indices.push(idx);
                }
            }
            outer_tasks.push(OuterFoldTask {
                fc_idx,
                fold,
                train_indices,
                test_indices,
            });
        }
    }

    let betas_ref = &req.beta_multipliers;
    let beta_desc_ref = &beta_desc_order;
    let shared_ref = &shared_spaces;
    let max_iter = req.max_iter;
    let conv = req.convergence_threshold;
    let min_dev = req.min_deviation;

    let (outer_task_outputs, n_threads_used) =
        execute_scoped_map(outer_tasks, req.n_threads, |task| {
            run_warm_beta_sweep_on_fold(
                &shared_ref[task.fc_idx],
                task.fc_idx,
                task.fold,
                task.train_indices,
                task.test_indices,
                betas_ref,
                beta_desc_ref,
                max_iter,
                conv,
                min_dev,
            )
        })?;

    let mut fold_results: Vec<FoldEvalRecord> = Vec::with_capacity(n_fc * req.k * n_betas);
    // Indexed by `[fc_idx][beta_idx]` -> Vec<FoldEvalRecord> across folds 1..=k
    let mut grouped_folds: Vec<Vec<Vec<FoldEvalRecord>>> =
        vec![vec![Vec::with_capacity(req.k); n_betas]; n_fc];
    for task_res in outer_task_outputs {
        let recs = task_res?;
        for rec in recs {
            grouped_folds[rec.fc_idx][rec.beta_idx].push(rec.clone());
            fold_results.push(rec);
        }
    }

    // Run full-dataset warm-started paths across all `n_fc` feature classes on the scoped pool.
    let full_tasks: Vec<usize> = (0..n_fc).collect();
    let sample_idx_ref = &req.sample_indices;
    let (full_paths_raw, _) = execute_scoped_map(full_tasks, req.n_threads, |fc_idx| {
        let mut full_fs = shared_ref[fc_idx].fork_workspace(sample_idx_ref.clone())?;
        run_regularization_path(&mut full_fs, betas_ref, max_iter, conv, min_dev, true)
    })?;
    let mut full_paths = Vec::with_capacity(n_fc);
    for fp in full_paths_raw {
        full_paths.push(fp?);
    }

    // 3. Aggregate `$results` table and rank candidates by highest `test_ipp_loglik`,
    //    tie-broken by highest `test_auc`, then lowest `n_active_features`.
    let mut results: Vec<CandidateSummaryRow> = Vec::with_capacity(n_fc * n_betas);
    for fc_idx in 0..n_fc {
        let spec = &req.feature_classes[fc_idx];
        for beta_idx in 0..n_betas {
            let recs = &grouped_folds[fc_idx][beta_idx];
            let (ipp_m, ipp_sd) = mean_and_sd_finite(
                &recs.iter().map(|r| r.test_ipp_loglik).collect::<Vec<_>>(),
            );
            let (gain_m, gain_sd) =
                mean_and_sd_finite(&recs.iter().map(|r| r.test_gain).collect::<Vec<_>>());
            let (auc_m, auc_sd) =
                mean_and_sd_finite(&recs.iter().map(|r| r.test_auc).collect::<Vec<_>>());
            let (tss_m, tss_sd) =
                mean_and_sd_finite(&recs.iter().map(|r| r.test_tss).collect::<Vec<_>>());
            let (om10_m, om10_sd) =
                mean_and_sd_finite(&recs.iter().map(|r| r.omission_10pct).collect::<Vec<_>>());
            let (ommin_m, ommin_sd) =
                mean_and_sd_finite(&recs.iter().map(|r| r.omission_min).collect::<Vec<_>>());
            let mean_fold_active = recs
                .iter()
                .map(|r| r.n_active_features as f64)
                .sum::<f64>()
                / (recs.len() as f64);

            let full_step = &full_paths[fc_idx].steps[beta_idx];
            results.push(CandidateSummaryRow {
                fc_idx,
                feature_classes: spec.label.clone(),
                fc_code: spec.fc_code.clone(),
                beta_idx,
                beta_multiplier: req.beta_multipliers[beta_idx],
                test_ipp_loglik: ipp_m,
                test_ipp_loglik_sd: ipp_sd,
                test_gain: gain_m,
                test_gain_sd: gain_sd,
                test_auc: auc_m,
                test_auc_sd: auc_sd,
                test_tss: tss_m,
                test_tss_sd: tss_sd,
                omission_10pct: om10_m,
                omission_10pct_sd: om10_sd,
                omission_min: ommin_m,
                omission_min_sd: ommin_sd,
                n_active_features: full_step.n_active_features,
                mean_fold_active_features: mean_fold_active,
                full_loss: full_step.loss,
                full_entropy: full_step.entropy,
                full_iterations: full_step.iterations,
            });
        }
    }

    results.sort_by(compare_candidates);
    let best_fc_idx = results[0].fc_idx;
    let best_beta_idx = results[0].beta_idx;

    // Refit clean full `$best_model` so feature contributions, expectations, and serialization
    // metadata match a standalone `maxent_fit()` 1:1.
    let mut best_model = shared_spaces[best_fc_idx].fork_workspace(req.sample_indices.clone())?;
    {
        let best_params = SequentialParams {
            max_iter,
            convergence_threshold: conv,
            beta_multiplier: req.beta_multipliers[best_beta_idx],
            min_deviation: min_dev,
            ..SequentialParams::default()
        };
        let mut opt = Sequential::new(&mut best_model, best_params)?;
        let _ = opt.fit()?;
    }

    // 4. Optional leakage-free nested spatial CV (`nested = TRUE`).
    let nested_outer_folds = if req.nested {
        struct InnerTask {
            outer_fold: usize,
            fc_idx: usize,
            inner_fold: usize,
            train_indices: Vec<usize>,
            test_indices: Vec<usize>,
        }

        struct OuterFoldSplit {
            outer_fold: usize,
            k_inner: usize,
            outer_train_indices: Vec<usize>,
            outer_test_indices: Vec<usize>,
        }

        let mut outer_splits: Vec<OuterFoldSplit> = Vec::with_capacity(req.k);
        let mut inner_tasks: Vec<InnerTask> = Vec::new();

        for outer_fold in 1..=req.k {
            let f_i32 = outer_fold as i32;
            let mut outer_train_pos = Vec::new();
            let mut outer_train_indices = Vec::new();
            let mut outer_test_indices = Vec::new();
            for (s, &idx) in req.sample_indices.iter().enumerate() {
                if req.folds[s] == f_i32 {
                    outer_test_indices.push(idx);
                } else {
                    outer_train_pos.push(s);
                    outer_train_indices.push(idx);
                }
            }
            if outer_train_indices.len() < 2 {
                return Err(format!(
                    "maxent_enmeval(nested = TRUE): outer fold {outer_fold} has only {} training occurrence(s); need >= 2 for inner CV",
                    outer_train_indices.len()
                ));
            }
            let k_inner = req.k.min(outer_train_indices.len()).max(2);
            let inner_folds = if let Some((ref xs, ref ys)) = req.occ_xy {
                let sub_x: Vec<f64> = outer_train_pos.iter().map(|&p| xs[p]).collect();
                let sub_y: Vec<f64> = outer_train_pos.iter().map(|&p| ys[p]).collect();
                assign_spatial_blocks(
                    &sub_x,
                    &sub_y,
                    k_inner,
                    k_inner,
                    k_inner,
                    SpatialBlockMethod::Checkerboard,
                )?
                .folds
            } else {
                let inner_seed =
                    req.seed ^ ((outer_fold as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
                assign_random_folds(outer_train_indices.len(), k_inner, inner_seed)?
            };

            for fc_idx in 0..n_fc {
                for inner_f in 1..=k_inner {
                    let inf_i32 = inner_f as i32;
                    let mut in_train = Vec::new();
                    let mut in_test = Vec::new();
                    for (pos, &bg_idx) in outer_train_indices.iter().enumerate() {
                        if inner_folds[pos] == inf_i32 {
                            in_test.push(bg_idx);
                        } else {
                            in_train.push(bg_idx);
                        }
                    }
                    inner_tasks.push(InnerTask {
                        outer_fold,
                        fc_idx,
                        inner_fold: inner_f,
                        train_indices: in_train,
                        test_indices: in_test,
                    });
                }
            }

            outer_splits.push(OuterFoldSplit {
                outer_fold,
                k_inner,
                outer_train_indices,
                outer_test_indices,
            });
        }

        let (inner_outputs, _) = execute_scoped_map(inner_tasks, req.n_threads, |task| {
            let recs = run_warm_beta_sweep_on_fold(
                &shared_ref[task.fc_idx],
                task.fc_idx,
                task.inner_fold,
                task.train_indices,
                task.test_indices,
                betas_ref,
                beta_desc_ref,
                max_iter,
                conv,
                min_dev,
            )?;
            Ok::<(usize, Vec<FoldEvalRecord>), String>((task.outer_fold, recs))
        })?;

        // `[outer_fold - 1][fc_idx][beta_idx]` -> inner FoldEvalRecords
        let mut inner_grouped: Vec<Vec<Vec<Vec<FoldEvalRecord>>>> =
            vec![vec![vec![Vec::new(); n_betas]; n_fc]; req.k];
        for item in inner_outputs {
            let (ofold, recs) = item?;
            for rec in recs {
                inner_grouped[ofold - 1][rec.fc_idx][rec.beta_idx].push(rec);
            }
        }

        // Select winning `(fc_idx, beta_idx)` strictly on inner folds for each outer fold!
        struct SelectedOuterRefit {
            outer_fold: usize,
            sel_fc_idx: usize,
            sel_beta_idx: usize,
            inner_cv_ipp_loglik: f64,
            outer_train_indices: Vec<usize>,
            outer_test_indices: Vec<usize>,
        }

        let mut outer_refits: Vec<SelectedOuterRefit> = Vec::with_capacity(req.k);
        for split in outer_splits {
            let of_idx = split.outer_fold - 1;
            let _ = split.k_inner;
            let mut inner_cands: Vec<CandidateSummaryRow> = Vec::with_capacity(n_fc * n_betas);
            for fc_idx in 0..n_fc {
                let spec = &req.feature_classes[fc_idx];
                for beta_idx in 0..n_betas {
                    let recs = &inner_grouped[of_idx][fc_idx][beta_idx];
                    let (ipp_m, ipp_sd) = mean_and_sd_finite(
                        &recs.iter().map(|r| r.test_ipp_loglik).collect::<Vec<_>>(),
                    );
                    let (auc_m, auc_sd) =
                        mean_and_sd_finite(&recs.iter().map(|r| r.test_auc).collect::<Vec<_>>());
                    let mean_active = recs
                        .iter()
                        .map(|r| r.n_active_features as f64)
                        .sum::<f64>()
                        / (recs.len().max(1) as f64);
                    inner_cands.push(CandidateSummaryRow {
                        fc_idx,
                        feature_classes: spec.label.clone(),
                        fc_code: spec.fc_code.clone(),
                        beta_idx,
                        beta_multiplier: req.beta_multipliers[beta_idx],
                        test_ipp_loglik: ipp_m,
                        test_ipp_loglik_sd: ipp_sd,
                        test_gain: 0.0,
                        test_gain_sd: 0.0,
                        test_auc: auc_m,
                        test_auc_sd: auc_sd,
                        test_tss: 0.0,
                        test_tss_sd: 0.0,
                        omission_10pct: 0.0,
                        omission_10pct_sd: 0.0,
                        omission_min: 0.0,
                        omission_min_sd: 0.0,
                        n_active_features: mean_active.round() as usize,
                        mean_fold_active_features: mean_active,
                        full_loss: 0.0,
                        full_entropy: 0.0,
                        full_iterations: 0,
                    });
                }
            }
            inner_cands.sort_by(compare_candidates);
            let winner = &inner_cands[0];
            outer_refits.push(SelectedOuterRefit {
                outer_fold: split.outer_fold,
                sel_fc_idx: winner.fc_idx,
                sel_beta_idx: winner.beta_idx,
                inner_cv_ipp_loglik: winner.test_ipp_loglik,
                outer_train_indices: split.outer_train_indices,
                outer_test_indices: split.outer_test_indices,
            });
        }

        // Refit each outer fold's inner-selected model on outer training occurrences and evaluate
        // on untouched outer test occurrences (including Partial ROC!).
        let fc_specs_ref = &req.feature_classes;
        let base_seed = req.seed;
        let (outer_eval_raw, _) = execute_scoped_map(outer_refits, req.n_threads, |refit| {
            let mut outer_fs =
                shared_ref[refit.sel_fc_idx].fork_workspace(refit.outer_train_indices.clone())?;
            let beta = betas_ref[refit.sel_beta_idx];
            // Warm-start from largest beta down to `sel_beta_idx` or direct cold fit?
            // Direct fit with `Sequential` matches standalone `maxent_fit` 1:1 on the outer training fold!
            let params = SequentialParams {
                max_iter,
                convergence_threshold: conv,
                beta_multiplier: beta,
                min_deviation: min_dev,
                ..SequentialParams::default()
            };
            let mut opt = Sequential::new(&mut outer_fs, params)?;
            let fit = opt.fit()?;
            let n_active = fit.lambdas.iter().filter(|&&l| l.abs() > 0.0).count();
            let proc_seed = base_seed ^ (refit.outer_fold as u64);
            let eval = evaluate_fitted_fold(
                &outer_fs,
                &refit.outer_train_indices,
                &refit.outer_test_indices,
                Some(proc_seed),
            )?;
            let (p_roc, p_roc_p_value) = eval.p_roc.unwrap_or((f64::NAN, f64::NAN));
            let spec = &fc_specs_ref[refit.sel_fc_idx];
            Ok::<NestedOuterFoldRow, String>(NestedOuterFoldRow {
                outer_fold: refit.outer_fold,
                selected_fc_idx: refit.sel_fc_idx,
                selected_feature_classes: spec.label.clone(),
                selected_fc_code: spec.fc_code.clone(),
                selected_beta_idx: refit.sel_beta_idx,
                selected_beta_multiplier: beta,
                inner_cv_ipp_loglik: refit.inner_cv_ipp_loglik,
                n_train: refit.outer_train_indices.len(),
                n_test: refit.outer_test_indices.len(),
                test_ipp_loglik: eval.test_ipp_loglik,
                test_gain: eval.test_gain,
                test_auc: eval.test_auc,
                p_roc,
                p_roc_p_value,
                test_tss: eval.test_tss,
                omission_10pct: eval.omission_10pct,
                omission_min: eval.omission_min,
                n_active_features: n_active,
            })
        })?;

        let mut nested_rows = Vec::with_capacity(req.k);
        for r in outer_eval_raw {
            nested_rows.push(r?);
        }
        Some(nested_rows)
    } else {
        None
    };

    Ok(EnmevalOutput {
        results,
        fold_results,
        best_fc_idx,
        best_beta_idx,
        best_model,
        folds: req.folds,
        n_threads_used,
        nested_outer_folds,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_landscape(n_bg: usize, n_occ: usize) -> (Vec<(String, Arc<Vec<f64>>)>, Vec<usize>, Vec<f64>, Vec<f64>) {
        let mut rng = SplitMixRng::new(20260301);
        let mut bio1 = Vec::with_capacity(n_bg);
        let mut bio12 = Vec::with_capacity(n_bg);
        let mut xs = Vec::with_capacity(n_bg);
        let mut ys = Vec::with_capacity(n_bg);

        for i in 0..n_bg {
            let gx = (i % 25) as f64 / 24.0;
            let gy = (i / 25) as f64 / ((n_bg / 25).max(1) as f64);
            let jitter_x = ((rng.next_u64() % 1000) as f64 / 1000.0 - 0.5) * 0.02;
            let jitter_y = ((rng.next_u64() % 1000) as f64 / 1000.0 - 0.5) * 0.02;
            let x = gx + jitter_x;
            let y = gy + jitter_y;
            xs.push(x * 10.0 - 100.0);
            ys.push(y * 10.0 + 15.0);
            bio1.push(10.0 + 15.0 * x + 3.0 * (y * std::f64::consts::PI).sin());
            bio12.push(500.0 + 1200.0 * y - 200.0 * x * x);
        }

        // Sample occurrences preferentially from warm & wet niche (high bio1, moderate-high bio12).
        let mut scored: Vec<(usize, f64)> = (0..n_bg)
            .map(|i| {
                let z1 = (bio1[i] - 21.0) / 4.0;
                let z2 = (bio12[i] - 1200.0) / 300.0;
                let intensity = (-0.5 * (z1 * z1 + z2 * z2)).exp();
                let u = ((rng.next_u64() % 1_000_000) as f64 + 1.0) / 1_000_001.0;
                // Efraimidis-Spirakis weighted sampling key u^(1/w)
                (i, u.ln() / intensity.max(1e-6))
            })
            .collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut sample_indices: Vec<usize> = scored.into_iter().take(n_occ).map(|p| p.0).collect();
        sample_indices.sort_unstable();

        let occ_x: Vec<f64> = sample_indices.iter().map(|&idx| xs[idx]).collect();
        let occ_y: Vec<f64> = sample_indices.iter().map(|&idx| ys[idx]).collect();

        let cols = vec![
            ("bio1".to_string(), Arc::new(bio1)),
            ("bio12".to_string(), Arc::new(bio12)),
        ];
        (cols, sample_indices, occ_x, occ_y)
    }

    #[test]
    fn shared_feature_space_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<SharedFeatureSpace>();
    }

    #[test]
    fn cran_thread_limiter_honors_r_check_limit_cores_and_omp() {
        assert_eq!(resolve_n_threads_with_env(1, None, None), 1);
        assert_eq!(resolve_n_threads_with_env(8, None, None), 8);
        assert!(resolve_n_threads_with_env(0, None, None) >= 1);
        assert!(resolve_n_threads_with_env(-1, None, None) >= 1);

        // Mandatory CRAN guard: any truthy _R_CHECK_LIMIT_CORES_ caps to <= 2
        assert_eq!(resolve_n_threads_with_env(8, Some("TRUE"), None), 2);
        assert_eq!(resolve_n_threads_with_env(8, Some("true"), None), 2);
        assert_eq!(resolve_n_threads_with_env(8, Some("warn"), None), 2);
        assert_eq!(resolve_n_threads_with_env(8, Some("1"), None), 2);
        assert_eq!(resolve_n_threads_with_env(1, Some("TRUE"), None), 1);

        // Explicitly disabled _R_CHECK_LIMIT_CORES_ values do not cap
        assert_eq!(resolve_n_threads_with_env(6, Some(""), None), 6);
        assert_eq!(resolve_n_threads_with_env(6, Some("0"), None), 6);
        assert_eq!(resolve_n_threads_with_env(6, Some("false"), None), 6);
        assert_eq!(resolve_n_threads_with_env(6, Some("FALSE"), None), 6);

        // OMP_THREAD_LIMIT is also respected
        assert_eq!(resolve_n_threads_with_env(8, None, Some("3")), 3);
        assert_eq!(resolve_n_threads_with_env(8, Some("TRUE"), Some("1")), 1);
    }

    #[test]
    fn warm_started_regularization_path_matches_cold_fits_in_fewer_iterations() {
        let (cols, sample_indices, _, _) = synthetic_landscape(500, 45);
        let cfg = FeatureConfig {
            linear: true,
            quadratic: true,
            product: false,
            threshold: false,
            hinge: true,
            n_thresholds: 10,
            n_hinges: 12,
            ..FeatureConfig::default()
        };
        let raw_feats = FeatureGenerator::generate_shared(&cols, &cfg, &[]);
        let arc_feats: Vec<Arc<RwLock<crate::feature::Feature>>> = raw_feats
            .into_iter()
            .map(|f| Arc::new(RwLock::new(f)))
            .collect();
        let mut fs_warm = FeaturedSpace::new(500, sample_indices.clone(), arc_feats, None).unwrap();
        let mut fs_cold = fs_warm.fork_workspace(sample_indices).unwrap();

        let betas = [4.0, 2.0, 1.5, 1.0, 0.75, 0.5];
        let warm = run_regularization_path(&mut fs_warm, &betas, 500, 1e-6, 0.001, true).unwrap();
        let cold = run_regularization_path(&mut fs_cold, &betas, 500, 1e-6, 0.001, false).unwrap();

        let total_warm_iters: usize = warm.steps.iter().map(|s| s.iterations).sum();
        let total_cold_iters: usize = cold.steps.iter().map(|s| s.iterations).sum();
        assert!(
            total_warm_iters < total_cold_iters,
            "Expected warm_iters ({total_warm_iters}) < cold_iters ({total_cold_iters})"
        );

        for (w, c) in warm.steps.iter().zip(cold.steps.iter()) {
            assert!((w.beta_multiplier - c.beta_multiplier).abs() < 1e-12);
            assert!(
                (w.loss - c.loss).abs() < 1e-4,
                "beta {}: warm loss {} vs cold loss {}",
                w.beta_multiplier,
                w.loss,
                c.loss
            );
            assert!(
                (w.entropy - c.entropy).abs() < 1e-3,
                "beta {}: warm entropy {} vs cold entropy {}",
                w.beta_multiplier,
                w.entropy,
                c.entropy
            );
        }
    }

    #[test]
    fn spatial_blocks_methods_and_degenerate_coordinates() {
        let (_, _, occ_x, occ_y) = synthetic_landscape(500, 50);
        for method in [
            SpatialBlockMethod::Checkerboard,
            SpatialBlockMethod::Grid,
            SpatialBlockMethod::LatBands,
        ] {
            let res = assign_spatial_blocks(&occ_x, &occ_y, 5, 5, 5, method).unwrap();
            assert_eq!(res.folds.len(), 50);
            assert!(!res.fallback_used);
            for f in 1..=5 {
                assert!(res.folds.contains(&f), "missing fold {f} for {method:?}");
            }
        }

        // Degenerate zero-extent coordinates still populate all 1..=k folds cleanly with fallback flag
        let deg_x = vec![42.0; 15];
        let deg_y = vec![-10.0; 15];
        let deg =
            assign_spatial_blocks(&deg_x, &deg_y, 5, 5, 5, SpatialBlockMethod::Checkerboard)
                .unwrap();
        assert!(deg.fallback_used);
        for f in 1..=5 {
            assert_eq!(deg.folds.iter().filter(|&&x| x == f).count(), 3);
        }
    }

    #[test]
    fn parallel_and_sequential_enmeval_are_deterministic_and_nested_works() {
        let (cols, sample_indices, occ_x, occ_y) = synthetic_landscape(400, 40);
        let folds = assign_spatial_blocks(
            &occ_x,
            &occ_y,
            4,
            4,
            4,
            SpatialBlockMethod::Checkerboard,
        )
        .unwrap()
        .folds;

        let fcs = vec![
            FeatureClassSpec::from_types(&["linear".to_string()], 10, 10).unwrap(),
            FeatureClassSpec::from_types(
                &["linear".to_string(), "quadratic".to_string()],
                10,
                10,
            )
            .unwrap(),
        ];
        let betas = vec![2.0, 1.0];

        let out_1 = run_enmeval(EnmevalRequest {
            columns: cols.clone(),
            categorical_indices: Vec::new(),
            sample_indices: sample_indices.clone(),
            folds: folds.clone(),
            k: 4,
            occ_xy: Some((occ_x.clone(), occ_y.clone())),
            feature_classes: fcs.clone(),
            beta_multipliers: betas.clone(),
            bias_weights: None,
            prior_offsets: None,
            max_iter: 300,
            convergence_threshold: 1e-5,
            min_deviation: 0.001,
            nested: true,
            n_threads: 1,
            seed: 42,
        })
        .unwrap();

        let out_2 = run_enmeval(EnmevalRequest {
            columns: cols,
            categorical_indices: Vec::new(),
            sample_indices,
            folds,
            k: 4,
            occ_xy: Some((occ_x, occ_y)),
            feature_classes: fcs,
            beta_multipliers: betas,
            bias_weights: None,
            prior_offsets: None,
            max_iter: 300,
            convergence_threshold: 1e-5,
            min_deviation: 0.001,
            nested: true,
            n_threads: 2,
            seed: 42,
        })
        .unwrap();

        assert_eq!(out_1.results.len(), 4);
        assert_eq!(out_1.results.len(), out_2.results.len());
        for (r1, r2) in out_1.results.iter().zip(out_2.results.iter()) {
            assert_eq!(r1.fc_code, r2.fc_code);
            assert_eq!(r1.beta_multiplier.to_bits(), r2.beta_multiplier.to_bits());
            assert_eq!(r1.test_ipp_loglik.to_bits(), r2.test_ipp_loglik.to_bits());
            assert_eq!(r1.test_auc.to_bits(), r2.test_auc.to_bits());
            assert_eq!(r1.test_tss.to_bits(), r2.test_tss.to_bits());
        }

        let nested1 = out_1.nested_outer_folds.as_ref().unwrap();
        let nested2 = out_2.nested_outer_folds.as_ref().unwrap();
        assert_eq!(nested1.len(), 4);
        for (n1, n2) in nested1.iter().zip(nested2.iter()) {
            assert!(n1.test_ipp_loglik.is_finite());
            assert!(n1.p_roc.is_finite() && n1.p_roc > 1.0);
            assert_eq!(n1.test_ipp_loglik.to_bits(), n2.test_ipp_loglik.to_bits());
            assert_eq!(n1.p_roc.to_bits(), n2.p_roc.to_bits());
        }

        // Verify best_model serializes cleanly
        let model_bytes = out_1.best_model.to_model_bytes().unwrap();
        assert!(model_bytes.starts_with(b"MXRS\x01"));
    }
}
