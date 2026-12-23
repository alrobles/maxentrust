use std::sync::Arc;

/// Configuration flags and knot counts for [`FeatureGenerator`].
///
/// Mirrors `maxent::FeatureConfig` in `maxentcpp/src/cpp/include/maxent/feature.hpp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeatureConfig {
    /// Generate linear (min-max normalized) features.
    pub linear: bool,
    /// Generate quadratic (squared normalized) features.
    pub quadratic: bool,
    /// Generate pairwise product features across continuous variables.
    pub product: bool,
    /// Generate binary step threshold features.
    pub threshold: bool,
    /// Generate forward and reverse piecewise-linear hinge features.
    pub hinge: bool,
    /// Number of interior threshold knots per continuous variable.
    pub n_thresholds: usize,
    /// Number of interior hinge knots per continuous variable.
    pub n_hinges: usize,
    /// Use Java Maxent post-operation scaling (`x^2` and `x*y`) for quadratic/product features.
    pub java_scaling: bool,
    /// Place threshold knots at midpoints of unique sorted values when `true`.
    pub java_thresholds: bool,
}

impl Default for FeatureConfig {
    fn default() -> Self {
        Self {
            linear: true,
            quadratic: true,
            product: true,
            threshold: true,
            hinge: true,
            n_thresholds: 10,
            n_hinges: 10,
            java_scaling: false,
            java_thresholds: false,
        }
    }
}

impl FeatureConfig {
    /// Build a [`FeatureConfig`] from an iterator of feature type names
    /// (`"linear"`, `"quadratic"`, `"product"`, `"threshold"`, `"hinge"`).
    pub fn from_type_names<'a>(
        feature_types: impl IntoIterator<Item = &'a str>,
        n_thresholds: usize,
        n_hinges: usize,
    ) -> Self {
        let mut cfg = Self {
            linear: false,
            quadratic: false,
            product: false,
            threshold: false,
            hinge: false,
            n_thresholds,
            n_hinges,
            java_scaling: false,
            java_thresholds: false,
        };
        for t in feature_types {
            match t {
                "linear" => cfg.linear = true,
                "quadratic" => cfg.quadratic = true,
                "product" => cfg.product = true,
                "threshold" => cfg.threshold = true,
                "hinge" => cfg.hinge = true,
                _ => {}
            }
        }
        cfg
    }
}

/// Summary specification for a single environmental variable used in streaming
/// (out-of-core) feature generation without holding full background vectors.
#[derive(Debug, Clone, PartialEq)]
pub struct VarSpec {
    /// Environmental variable name.
    pub name: String,
    /// Minimum observed value over valid background points.
    pub min_val: f64,
    /// Maximum observed value over valid background points.
    pub max_val: f64,
    /// Distinct category values if categorical (`None` for continuous variables).
    pub categories: Option<Vec<f64>>,
}

impl VarSpec {
    /// Construct a continuous variable specification.
    pub fn continuous(name: impl Into<String>, min_val: f64, max_val: f64) -> Self {
        Self {
            name: name.into(),
            min_val,
            max_val,
            categories: None,
        }
    }

    /// Construct a categorical variable specification from observed levels.
    pub fn categorical(name: impl Into<String>, levels: impl IntoIterator<Item = f64>) -> Self {
        let raw: Vec<f64> = levels.into_iter().collect();
        let distinct = sorted_distinct_values(&raw);
        let (min_val, max_val) = slice_min_max(&distinct);
        Self {
            name: name.into(),
            min_val,
            max_val,
            categories: Some(distinct),
        }
    }
}

/// Variant-specific parameters for a Maxent [`Feature`].
#[derive(Debug, Clone)]
pub enum FeatureKind {
    /// Linear normalized feature: `(x - min) / (max - min)`.
    Linear,
    /// Quadratic normalized feature: `((x - min) / (max - min))^2`.
    Quadratic,
    /// Pairwise interaction of two normalized continuous variables.
    Product {
        /// Optional stored sample vector for the second variable (`None` in env-only mode).
        values2: Option<Arc<Vec<f64>>>,
        /// Minimum of the second variable.
        min2: f64,
        /// Maximum of the second variable.
        max2: f64,
    },
    /// Non-strict step indicator: `1.0` if `x >= threshold` else `0.0`.
    Threshold {
        /// Step knot threshold.
        threshold: f64,
    },
    /// Piecewise-linear forward (`[min_knot, max_knot]`) or reverse (`[min_knot, max_knot]`) hinge.
    Hinge {
        /// Lower hinge knot.
        min_knot: f64,
        /// Upper hinge knot (`> min_knot`).
        max_knot: f64,
        /// `false` for forward hinge (`"hinge"`), `true` for reverse hinge (`"reverse_hinge"`).
        reverse: bool,
    },
    /// Categorical binary indicator: `1.0` if `x == target` else `0.0`.
    Binary {
        /// Category code tested by this indicator.
        target: f64,
    },
    /// Java Maxent post-squaring normalized quadratic: `(x^2 - min_sq) / (max_sq - min_sq)`.
    QuadraticJava {
        raw_min: f64,
        raw_max: f64,
    },
    /// Java Maxent post-product normalized interaction: `(x*y - min_xy) / (max_xy - min_xy)`.
    ProductJava {
        values2: Option<Arc<Vec<f64>>>,
        raw_min1: f64,
        raw_max1: f64,
        raw_min2: f64,
        raw_max2: f64,
    },
}

/// A Maxent feature transformation and its associated model parameters.
///
/// Matches the mathematical semantics, naming conventions, clamping rules, and
/// state fields of `maxent::Feature` and its subclasses in `maxentcpp` (ported
/// from original Java Maxent `density/Feature.java`).
#[derive(Debug, Clone)]
pub struct Feature {
    /// Feature identifier (e.g. `"bio1_linear"`, `"bio1_x_bio2"`, `"(soil=1)"`).
    pub name: String,
    /// Transformation variant and variant-specific parameters.
    pub kind: FeatureKind,
    /// Regularization weight / coefficient (`lambda`).
    pub lambda: f64,
    /// Primary normalization / knot minimum (`0.0` for `Binary`).
    pub min_val: f64,
    /// Primary normalization / knot maximum (`1.0` for `Binary`).
    pub max_val: f64,
    /// Optional shared data vector for index-based `eval(idx)` (`None` for env-only streaming).
    pub values: Option<Arc<Vec<f64>>>,
    /// 0-based index of the primary environmental variable (for `eval_from_env`).
    pub var_index: Option<usize>,
    /// 0-based index of the second environmental variable (`Product` features only).
    pub var_index2: Option<usize>,
    /// Model expectation under the current Gibbs distribution.
    pub expectation: f64,
    /// Empirical expectation over occurrence samples.
    pub sample_expectation: f64,
    /// Regularization deviation bound (`beta * std / sqrt(n)` with floor).
    pub sample_deviation: f64,
    /// Accumulated regularized loss reduction attributed to this feature during `Sequential` fitting.
    pub contribution: f64,
}

#[inline]
fn clamp_unit(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

#[inline]
fn slice_min_max(values: &[f64]) -> (f64, f64) {
    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    let mut any = false;
    for &v in values {
        if !v.is_nan() {
            if v < min_v {
                min_v = v;
            }
            if v > max_v {
                max_v = v;
            }
            any = true;
        }
    }
    if any { (min_v, max_v) } else { (0.0, 0.0) }
}

fn sorted_distinct_values(values: &[f64]) -> Vec<f64> {
    let mut distinct: Vec<f64> = Vec::new();
    for &v in values {
        if v.is_nan() {
            continue;
        }
        if !distinct.contains(&v) {
            distinct.push(v);
        }
    }
    distinct.sort_by(f64::total_cmp);
    distinct
}

impl Feature {
    /// Construct a `Linear` feature backed by a sample vector.
    pub fn new_linear(
        values: Arc<Vec<f64>>,
        name: impl Into<String>,
        min_val: f64,
        max_val: f64,
    ) -> Self {
        Self {
            name: name.into(),
            kind: FeatureKind::Linear,
            lambda: 0.0,
            min_val,
            max_val,
            values: Some(values),
            var_index: None,
            var_index2: None,
            expectation: 0.0,
            sample_expectation: 0.0,
            sample_deviation: 0.0,
            contribution: 0.0,
        }
    }

    /// Construct an env-only (streaming) `Linear` feature without sample storage.
    pub fn new_linear_env(
        name: impl Into<String>,
        min_val: f64,
        max_val: f64,
        var_index: usize,
    ) -> Self {
        Self {
            name: name.into(),
            kind: FeatureKind::Linear,
            lambda: 0.0,
            min_val,
            max_val,
            values: None,
            var_index: Some(var_index),
            var_index2: None,
            expectation: 0.0,
            sample_expectation: 0.0,
            sample_deviation: 0.0,
            contribution: 0.0,
        }
    }

    /// Construct a `Quadratic` feature backed by a sample vector.
    pub fn new_quadratic(
        values: Arc<Vec<f64>>,
        name: impl Into<String>,
        min_val: f64,
        max_val: f64,
    ) -> Self {
        Self {
            name: name.into(),
            kind: FeatureKind::Quadratic,
            lambda: 0.0,
            min_val,
            max_val,
            values: Some(values),
            var_index: None,
            var_index2: None,
            expectation: 0.0,
            sample_expectation: 0.0,
            sample_deviation: 0.0,
            contribution: 0.0,
        }
    }

    /// Construct an env-only (streaming) `Quadratic` feature without sample storage.
    pub fn new_quadratic_env(
        name: impl Into<String>,
        min_val: f64,
        max_val: f64,
        var_index: usize,
    ) -> Self {
        Self {
            name: name.into(),
            kind: FeatureKind::Quadratic,
            lambda: 0.0,
            min_val,
            max_val,
            values: None,
            var_index: Some(var_index),
            var_index2: None,
            expectation: 0.0,
            sample_expectation: 0.0,
            sample_deviation: 0.0,
            contribution: 0.0,
        }
    }

    /// Construct a `Product` feature backed by two equal-length sample vectors.
    #[allow(clippy::too_many_arguments)]
    pub fn new_product(
        values1: Arc<Vec<f64>>,
        values2: Arc<Vec<f64>>,
        name: impl Into<String>,
        min1: f64,
        max1: f64,
        min2: f64,
        max2: f64,
    ) -> Result<Self, String> {
        if values1.len() != values2.len() {
            return Err("ProductFeature: both value vectors must have the same size".to_string());
        }
        Ok(Self {
            name: name.into(),
            kind: FeatureKind::Product {
                values2: Some(values2),
                min2,
                max2,
            },
            lambda: 0.0,
            min_val: min1,
            max_val: max1,
            values: Some(values1),
            var_index: None,
            var_index2: None,
            expectation: 0.0,
            sample_expectation: 0.0,
            sample_deviation: 0.0,
            contribution: 0.0,
        })
    }

    /// Construct an env-only (streaming) `Product` feature without sample storage.
    pub fn new_product_env(
        name: impl Into<String>,
        min1: f64,
        max1: f64,
        min2: f64,
        max2: f64,
        var_index1: usize,
        var_index2: usize,
    ) -> Self {
        Self {
            name: name.into(),
            kind: FeatureKind::Product {
                values2: None,
                min2,
                max2,
            },
            lambda: 0.0,
            min_val: min1,
            max_val: max1,
            values: None,
            var_index: Some(var_index1),
            var_index2: Some(var_index2),
            expectation: 0.0,
            sample_expectation: 0.0,
            sample_deviation: 0.0,
            contribution: 0.0,
        }
    }

    /// Construct a `Threshold` step feature backed by a sample vector.
    pub fn new_threshold(
        values: Arc<Vec<f64>>,
        name: impl Into<String>,
        threshold: f64,
    ) -> Self {
        let (min_val, max_val) = slice_min_max(&values);
        Self {
            name: name.into(),
            kind: FeatureKind::Threshold { threshold },
            lambda: 0.0,
            min_val,
            max_val,
            values: Some(values),
            var_index: None,
            var_index2: None,
            expectation: 0.0,
            sample_expectation: 0.0,
            sample_deviation: 0.0,
            contribution: 0.0,
        }
    }

    /// Construct an env-only (streaming) `Threshold` feature without sample storage.
    pub fn new_threshold_env(
        name: impl Into<String>,
        threshold: f64,
        min_val: f64,
        max_val: f64,
        var_index: usize,
    ) -> Self {
        Self {
            name: name.into(),
            kind: FeatureKind::Threshold { threshold },
            lambda: 0.0,
            min_val,
            max_val,
            values: None,
            var_index: Some(var_index),
            var_index2: None,
            expectation: 0.0,
            sample_expectation: 0.0,
            sample_deviation: 0.0,
            contribution: 0.0,
        }
    }

    /// Construct a forward or reverse `Hinge` feature backed by a sample vector.
    pub fn new_hinge(
        values: Arc<Vec<f64>>,
        name: impl Into<String>,
        min_knot: f64,
        max_knot: f64,
        reverse: bool,
    ) -> Result<Self, String> {
        if min_knot >= max_knot {
            return Err("HingeFeature: min_knot must be strictly less than max_knot".to_string());
        }
        Ok(Self {
            name: name.into(),
            kind: FeatureKind::Hinge {
                min_knot,
                max_knot,
                reverse,
            },
            lambda: 0.0,
            min_val: min_knot,
            max_val: max_knot,
            values: Some(values),
            var_index: None,
            var_index2: None,
            expectation: 0.0,
            sample_expectation: 0.0,
            sample_deviation: 0.0,
            contribution: 0.0,
        })
    }

    /// Construct an env-only (streaming) `Hinge` feature without sample storage.
    pub fn new_hinge_env(
        name: impl Into<String>,
        min_knot: f64,
        max_knot: f64,
        reverse: bool,
        var_index: usize,
    ) -> Result<Self, String> {
        if min_knot >= max_knot {
            return Err("HingeFeature: min_knot must be strictly less than max_knot".to_string());
        }
        Ok(Self {
            name: name.into(),
            kind: FeatureKind::Hinge {
                min_knot,
                max_knot,
                reverse,
            },
            lambda: 0.0,
            min_val: min_knot,
            max_val: max_knot,
            values: None,
            var_index: Some(var_index),
            var_index2: None,
            expectation: 0.0,
            sample_expectation: 0.0,
            sample_deviation: 0.0,
            contribution: 0.0,
        })
    }

    /// Construct a `Binary` categorical indicator feature backed by a sample vector.
    pub fn new_binary(values: Arc<Vec<f64>>, name: impl Into<String>, target: f64) -> Self {
        Self {
            name: name.into(),
            kind: FeatureKind::Binary { target },
            lambda: 0.0,
            min_val: 0.0,
            max_val: 1.0,
            values: Some(values),
            var_index: None,
            var_index2: None,
            expectation: 0.0,
            sample_expectation: 0.0,
            sample_deviation: 0.0,
            contribution: 0.0,
        }
    }

    /// Construct an env-only (streaming) `Binary` categorical indicator feature.
    pub fn new_binary_env(name: impl Into<String>, target: f64, var_index: usize) -> Self {
        Self {
            name: name.into(),
            kind: FeatureKind::Binary { target },
            lambda: 0.0,
            min_val: 0.0,
            max_val: 1.0,
            values: None,
            var_index: Some(var_index),
            var_index2: None,
            expectation: 0.0,
            sample_expectation: 0.0,
            sample_deviation: 0.0,
            contribution: 0.0,
        }
    }

    /// Create sorted binary indicator features for all distinct values of a categorical variable.
    ///
    /// Mirrors `BinaryFeature::make_all` in `feature.hpp`, naming each feature
    /// `"(<var_name>=<int(cat_val)>)"`.
    pub fn make_all_binary(values: Arc<Vec<f64>>, var_name: &str, var_idx: usize) -> Vec<Self> {
        let distinct = sorted_distinct_values(&values);
        let mut out = Vec::with_capacity(distinct.len());
        for cat_val in distinct {
            let fname = format!("({}={})", var_name, cat_val as i32);
            let mut f = Self::new_binary(Arc::clone(&values), fname, cat_val);
            f.var_index = Some(var_idx);
            out.push(f);
        }
        out
    }

    /// Evaluate the feature at 0-based sample index `idx` with bounds validation.
    pub fn try_eval(&self, idx: usize) -> Result<f64, String> {
        let vals = self
            .values
            .as_ref()
            .ok_or_else(|| format!("feature_eval: feature '{}' has no stored values", self.name))?;
        if idx >= vals.len() {
            return Err(format!(
                "feature_eval: index {} out of range [0, {})",
                idx,
                vals.len()
            ));
        }
        let x = vals[idx];
        match &self.kind {
            FeatureKind::Linear => {
                if self.min_val == self.max_val {
                    Ok(0.0)
                } else {
                    Ok((x - self.min_val) / (self.max_val - self.min_val))
                }
            }
            FeatureKind::Quadratic => {
                if self.min_val == self.max_val {
                    Ok(0.0)
                } else {
                    let lv = (x - self.min_val) / (self.max_val - self.min_val);
                    Ok(lv * lv)
                }
            }
            FeatureKind::Product {
                values2,
                min2,
                max2,
            } => {
                let vals2 = values2.as_ref().ok_or_else(|| {
                    format!(
                        "feature_eval: ProductFeature '{}' lacks second value vector",
                        self.name
                    )
                })?;
                if idx >= vals2.len() {
                    return Err(format!(
                        "feature_eval: index {} out of range [0, {})",
                        idx,
                        vals2.len()
                    ));
                }
                let v1 = if self.min_val == self.max_val {
                    0.0
                } else {
                    (x - self.min_val) / (self.max_val - self.min_val)
                };
                let v2 = if *min2 == *max2 {
                    0.0
                } else {
                    (vals2[idx] - *min2) / (*max2 - *min2)
                };
                Ok(v1 * v2)
            }
            FeatureKind::Threshold { threshold } => Ok(if x >= *threshold { 1.0 } else { 0.0 }),
            FeatureKind::Hinge {
                min_knot,
                max_knot,
                reverse,
            } => {
                let range = *max_knot - *min_knot;
                if *reverse {
                    Ok(if x < *max_knot {
                        (*max_knot - x) / range
                    } else {
                        0.0
                    })
                } else {
                    Ok(if x > *min_knot {
                        (x - *min_knot) / range
                    } else {
                        0.0
                    })
                }
            }
            FeatureKind::Binary { target } => Ok(if x == *target { 1.0 } else { 0.0 }),
            FeatureKind::QuadraticJava { .. } => {
                if self.min_val == self.max_val {
                    Ok(0.0)
                } else {
                    Ok((x * x - self.min_val) / (self.max_val - self.min_val))
                }
            }
            FeatureKind::ProductJava { values2, .. } => {
                let vals2 = values2.as_ref().ok_or_else(|| {
                    format!(
                        "feature_eval: ProductJavaFeature '{}' lacks second value vector",
                        self.name
                    )
                })?;
                if idx >= vals2.len() {
                    return Err(format!(
                        "feature_eval: index {} out of range [0, {})",
                        idx,
                        vals2.len()
                    ));
                }
                if self.min_val == self.max_val {
                    Ok(0.0)
                } else {
                    Ok((x * vals2[idx] - self.min_val) / (self.max_val - self.min_val))
                }
            }
        }
    }

    /// Batch-evaluate the feature across indices `0..dst.len()` into `dst` with hoisted
    /// kind dispatch and bounds validation (zero per-element `Result` branches, auto-vectorized).
    pub fn eval_into_slice(&self, dst: &mut [f64]) -> Result<(), String> {
        if dst.is_empty() {
            return Ok(());
        }
        let vals = self
            .values
            .as_ref()
            .ok_or_else(|| format!("feature_eval: feature '{}' has no stored values", self.name))?;
        let n = dst.len();
        if n > vals.len() {
            return Err(format!(
                "feature_eval: index {} out of range [0, {})",
                vals.len(),
                vals.len()
            ));
        }
        let xs = &vals[..n];

        match &self.kind {
            FeatureKind::Linear => {
                if self.min_val == self.max_val {
                    dst.fill(0.0);
                } else {
                    let min_v = self.min_val;
                    let inv = 1.0 / (self.max_val - min_v);
                    for (d, &x) in dst.iter_mut().zip(xs.iter()) {
                        *d = (x - min_v) * inv;
                    }
                }
            }
            FeatureKind::Quadratic => {
                if self.min_val == self.max_val {
                    dst.fill(0.0);
                } else {
                    let min_v = self.min_val;
                    let inv = 1.0 / (self.max_val - min_v);
                    for (d, &x) in dst.iter_mut().zip(xs.iter()) {
                        let lv = (x - min_v) * inv;
                        *d = lv * lv;
                    }
                }
            }
            FeatureKind::Product {
                values2,
                min2,
                max2,
            } => {
                let vals2 = values2.as_ref().ok_or_else(|| {
                    format!(
                        "feature_eval: ProductFeature '{}' lacks second value vector",
                        self.name
                    )
                })?;
                if n > vals2.len() {
                    return Err(format!(
                        "feature_eval: index {} out of range [0, {})",
                        vals2.len(),
                        vals2.len()
                    ));
                }
                if self.min_val == self.max_val || *min2 == *max2 {
                    dst.fill(0.0);
                } else {
                    let ys = &vals2[..n];
                    let min1 = self.min_val;
                    let inv1 = 1.0 / (self.max_val - min1);
                    let m2 = *min2;
                    let inv2 = 1.0 / (*max2 - m2);
                    for ((d, &x), &y) in dst.iter_mut().zip(xs.iter()).zip(ys.iter()) {
                        *d = ((x - min1) * inv1) * ((y - m2) * inv2);
                    }
                }
            }
            FeatureKind::Threshold { threshold } => {
                let thr = *threshold;
                for (d, &x) in dst.iter_mut().zip(xs.iter()) {
                    *d = if x >= thr { 1.0 } else { 0.0 };
                }
            }
            FeatureKind::Hinge {
                min_knot,
                max_knot,
                reverse,
            } => {
                let mn = *min_knot;
                let mx = *max_knot;
                let inv = 1.0 / (mx - mn);
                if *reverse {
                    for (d, &x) in dst.iter_mut().zip(xs.iter()) {
                        *d = if x < mx { (mx - x) * inv } else { 0.0 };
                    }
                } else {
                    for (d, &x) in dst.iter_mut().zip(xs.iter()) {
                        *d = if x > mn { (x - mn) * inv } else { 0.0 };
                    }
                }
            }
            FeatureKind::Binary { target } => {
                let tgt = *target;
                for (d, &x) in dst.iter_mut().zip(xs.iter()) {
                    *d = if x == tgt { 1.0 } else { 0.0 };
                }
            }
            FeatureKind::QuadraticJava { .. } => {
                if self.min_val == self.max_val {
                    dst.fill(0.0);
                } else {
                    let min_sq = self.min_val;
                    let inv = 1.0 / (self.max_val - min_sq);
                    for (d, &x) in dst.iter_mut().zip(xs.iter()) {
                        *d = (x * x - min_sq) * inv;
                    }
                }
            }
            FeatureKind::ProductJava { values2, .. } => {
                let vals2 = values2.as_ref().ok_or_else(|| {
                    format!(
                        "feature_eval: ProductJavaFeature '{}' lacks second value vector",
                        self.name
                    )
                })?;
                if n > vals2.len() {
                    return Err(format!(
                        "feature_eval: index {} out of range [0, {})",
                        vals2.len(),
                        vals2.len()
                    ));
                }
                if self.min_val == self.max_val {
                    dst.fill(0.0);
                } else {
                    let ys = &vals2[..n];
                    let min_xy = self.min_val;
                    let inv = 1.0 / (self.max_val - min_xy);
                    for ((d, &x), &y) in dst.iter_mut().zip(xs.iter()).zip(ys.iter()) {
                        *d = (x * y - min_xy) * inv;
                    }
                }
            }
        }
        Ok(())
    }

    /// Evaluate the feature at 0-based sample index `idx`.
    ///
    /// # Panics
    /// Panics if the feature was constructed in env-only mode without `values`
    /// or if `idx >= self.size()`. Use [`Feature::try_eval`] for fallible evaluation.
    #[inline]
    pub fn eval(&self, idx: usize) -> f64 {
        self.try_eval(idx)
            .unwrap_or_else(|err| panic!("{err}"))
    }

    /// Evaluate the feature from a slice of raw environmental variable values
    /// (one value per environmental variable, indexed by `var_index` / `var_index2`),
    /// applying Maxent's `[0, 1]` clamping semantics for out-of-range continuous inputs.
    pub fn eval_from_env(&self, env_values: &[f64]) -> Result<f64, String> {
        let vi = self.var_index.ok_or_else(|| {
            format!(
                "{}::eval_from_env: var_index not set",
                self.type_name()
            )
        })?;
        if vi >= env_values.len() {
            return Err(format!(
                "{}::eval_from_env: var_index {} out of bounds for env_values of len {}",
                self.type_name(),
                vi,
                env_values.len()
            ));
        }
        let x = env_values[vi];

        match &self.kind {
            FeatureKind::Linear => {
                if self.min_val == self.max_val {
                    Ok(0.0)
                } else {
                    let v = (x - self.min_val) / (self.max_val - self.min_val);
                    Ok(clamp_unit(v))
                }
            }
            FeatureKind::Quadratic => {
                if self.min_val == self.max_val {
                    Ok(0.0)
                } else {
                    let lv = clamp_unit((x - self.min_val) / (self.max_val - self.min_val));
                    Ok(lv * lv)
                }
            }
            FeatureKind::Product { min2, max2, .. } => {
                let vi2 = self.var_index2.ok_or_else(|| {
                    "ProductFeature::eval_from_env: var_index2 not set".to_string()
                })?;
                if vi2 >= env_values.len() {
                    return Err(format!(
                        "ProductFeature::eval_from_env: var_index2 {} out of bounds for env_values of len {}",
                        vi2,
                        env_values.len()
                    ));
                }
                let v1 = if self.min_val == self.max_val {
                    0.0
                } else {
                    clamp_unit((x - self.min_val) / (self.max_val - self.min_val))
                };
                let v2 = if *min2 == *max2 {
                    0.0
                } else {
                    clamp_unit((env_values[vi2] - *min2) / (*max2 - *min2))
                };
                Ok(v1 * v2)
            }
            FeatureKind::Threshold { threshold } => Ok(if x >= *threshold { 1.0 } else { 0.0 }),
            FeatureKind::Hinge {
                min_knot,
                max_knot,
                reverse,
            } => {
                let range = *max_knot - *min_knot;
                if *reverse {
                    if x >= *max_knot {
                        Ok(0.0)
                    } else {
                        let val = (*max_knot - x) / range;
                        Ok(if val > 1.0 { 1.0 } else { val })
                    }
                } else if x <= *min_knot {
                    Ok(0.0)
                } else {
                    let val = (x - *min_knot) / range;
                    Ok(if val > 1.0 { 1.0 } else { val })
                }
            }
            FeatureKind::Binary { target } => Ok(if x == *target { 1.0 } else { 0.0 }),
            FeatureKind::QuadraticJava { raw_min, raw_max } => {
                if self.min_val == self.max_val {
                    Ok(0.0)
                } else {
                    let xc = x.clamp(*raw_min, *raw_max);
                    Ok(clamp_unit((xc * xc - self.min_val) / (self.max_val - self.min_val)))
                }
            }
            FeatureKind::ProductJava {
                raw_min1,
                raw_max1,
                raw_min2,
                raw_max2,
                ..
            } => {
                let vi2 = self.var_index2.ok_or_else(|| {
                    "ProductFeature::eval_from_env: var_index2 not set".to_string()
                })?;
                if vi2 >= env_values.len() {
                    return Err(format!(
                        "ProductFeature::eval_from_env: var_index2 {} out of bounds for env_values of len {}",
                        vi2,
                        env_values.len()
                    ));
                }
                if self.min_val == self.max_val {
                    Ok(0.0)
                } else {
                    let xc = x.clamp(*raw_min1, *raw_max1);
                    let yc = env_values[vi2].clamp(*raw_min2, *raw_max2);
                    Ok(clamp_unit((xc * yc - self.min_val) / (self.max_val - self.min_val)))
                }
            }
        }
    }

    /// Return the Maxent feature type identifier:
    /// `"linear"`, `"quadratic"`, `"product"`, `"threshold"`, `"hinge"`,
    /// `"reverse_hinge"`, or `"binary"`.
    #[inline]
    pub fn type_name(&self) -> &'static str {
        match &self.kind {
            FeatureKind::Linear => "linear",
            FeatureKind::Quadratic | FeatureKind::QuadraticJava { .. } => "quadratic",
            FeatureKind::Product { .. } | FeatureKind::ProductJava { .. } => "product",
            FeatureKind::Threshold { .. } => "threshold",
            FeatureKind::Hinge { reverse, .. } => {
                if *reverse {
                    "reverse_hinge"
                } else {
                    "hinge"
                }
            }
            FeatureKind::Binary { .. } => "binary",
        }
    }

    /// Whether this feature is a pairwise product feature (`Product` or `ProductJava`).
    #[inline]
    pub fn is_product(&self) -> bool {
        matches!(
            self.kind,
            FeatureKind::Product { .. } | FeatureKind::ProductJava { .. }
        )
    }

    /// Alias for [`Feature::type_name`].
    #[inline]
    pub fn feature_type(&self) -> &'static str {
        self.type_name()
    }

    /// Whether this feature is a binary (`0.0`/`1.0`-valued) indicator.
    ///
    /// Returns `true` for `Threshold` and `Binary` features, `false` otherwise
    /// (matching Java Maxent `Feature.isBinary()` and `maxentcpp`).
    #[inline]
    pub fn is_binary(&self) -> bool {
        matches!(
            self.kind,
            FeatureKind::Threshold { .. } | FeatureKind::Binary { .. }
        )
    }

    /// Feature identifier.
    #[inline]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Current regularization weight (`lambda`).
    #[inline]
    pub fn lambda(&self) -> f64 {
        self.lambda
    }

    /// Set regularization weight (`lambda`).
    #[inline]
    pub fn set_lambda(&mut self, l: f64) {
        self.lambda = l;
    }

    /// Increment `lambda` by `delta`.
    #[inline]
    pub fn increase_lambda(&mut self, delta: f64) {
        self.lambda += delta;
    }

    /// Feature normalization / knot minimum (`0.0` for `Binary`).
    #[inline]
    pub fn min_val(&self) -> f64 {
        self.min_val
    }

    /// Feature normalization / knot maximum (`1.0` for `Binary`).
    #[inline]
    pub fn max_val(&self) -> f64 {
        self.max_val
    }

    /// Number of stored sample points (`0` when constructed in env-only mode).
    #[inline]
    pub fn size(&self) -> usize {
        self.values.as_ref().map_or(0, |v| v.len())
    }

    /// Primary environmental variable index (`0`-based), if set.
    #[inline]
    pub fn var_index(&self) -> Option<usize> {
        self.var_index
    }

    /// Set primary environmental variable index (`0`-based).
    #[inline]
    pub fn set_var_index(&mut self, idx: Option<usize>) {
        self.var_index = idx;
    }

    /// Secondary environmental variable index (`0`-based) for `Product` features.
    #[inline]
    pub fn var_index2(&self) -> Option<usize> {
        self.var_index2
    }

    /// Set secondary environmental variable index (`0`-based).
    #[inline]
    pub fn set_var_index2(&mut self, idx: Option<usize>) {
        self.var_index2 = idx;
    }

    /// Model expectation under the current Gibbs distribution.
    #[inline]
    pub fn expectation(&self) -> f64 {
        self.expectation
    }

    /// Set model expectation.
    #[inline]
    pub fn set_expectation(&mut self, e: f64) {
        self.expectation = e;
    }

    /// Sample expectation over occurrence points.
    #[inline]
    pub fn sample_expectation(&self) -> f64 {
        self.sample_expectation
    }

    /// Set sample expectation.
    #[inline]
    pub fn set_sample_expectation(&mut self, e: f64) {
        self.sample_expectation = e;
    }

    /// Sample deviation regularization bound.
    #[inline]
    pub fn sample_deviation(&self) -> f64 {
        self.sample_deviation
    }

    /// Set sample deviation regularization bound.
    #[inline]
    pub fn set_sample_deviation(&mut self, d: f64) {
        self.sample_deviation = d;
    }

    /// Step threshold value if this is a `Threshold` feature.
    #[inline]
    pub fn threshold(&self) -> Option<f64> {
        match self.kind {
            FeatureKind::Threshold { threshold } => Some(threshold),
            _ => None,
        }
    }

    /// Lower knot if this is a `Hinge` feature.
    #[inline]
    pub fn min_knot(&self) -> Option<f64> {
        match self.kind {
            FeatureKind::Hinge { min_knot, .. } => Some(min_knot),
            _ => None,
        }
    }

    /// Upper knot if this is a `Hinge` feature.
    #[inline]
    pub fn max_knot(&self) -> Option<f64> {
        match self.kind {
            FeatureKind::Hinge { max_knot, .. } => Some(max_knot),
            _ => None,
        }
    }

    /// Whether this is a reverse hinge (`true` only for `Hinge { reverse: true, .. }`).
    #[inline]
    pub fn is_reverse(&self) -> bool {
        matches!(self.kind, FeatureKind::Hinge { reverse: true, .. })
    }

    /// Target category value if this is a `Binary` feature.
    #[inline]
    pub fn target(&self) -> Option<f64> {
        match self.kind {
            FeatureKind::Binary { target } => Some(target),
            _ => None,
        }
    }

    /// Second variable minimum if this is a `Product` feature.
    #[inline]
    pub fn min2(&self) -> Option<f64> {
        match self.kind {
            FeatureKind::Product { min2, .. } => Some(min2),
            _ => None,
        }
    }

    /// Second variable maximum if this is a `Product` feature.
    #[inline]
    pub fn max2(&self) -> Option<f64> {
        match self.kind {
            FeatureKind::Product { max2, .. } => Some(max2),
            _ => None,
        }
    }

    /// Accumulated training contribution attributed to this feature.
    #[inline]
    pub fn contribution(&self) -> f64 {
        self.contribution
    }

    /// Set accumulated training contribution attributed to this feature.
    #[inline]
    pub fn set_contribution(&mut self, c: f64) {
        self.contribution = c;
    }

    /// Return a deterministic canonical telemetry identifier for this feature:
    /// - `feat:linear:<var>`
    /// - `feat:quadratic:<var>`
    /// - `feat:product:<v1>*<v2>`
    /// - `feat:threshold:<var>>=<t>`
    /// - `feat:hinge_fwd:<var>@<min>..<max>`
    /// - `feat:hinge_rev:<var>@<min>..<max>`
    /// - `feat:cat:<name>`
    pub fn canonical_id(&self) -> String {
        fn strip_indexed_suffix<'a>(name: &'a str, marker: &str) -> &'a str {
            if let Some((prefix, suffix)) = name.rsplit_once(marker)
                && !prefix.is_empty()
                && !suffix.is_empty()
                && suffix.bytes().all(|b| b.is_ascii_digit())
            {
                return prefix;
            }
            name
        }

        match &self.kind {
            FeatureKind::Linear => {
                let var = self.name.strip_suffix("_linear").unwrap_or(&self.name);
                format!("feat:linear:{var}")
            }
            FeatureKind::Quadratic | FeatureKind::QuadraticJava { .. } => {
                let var = self.name.strip_suffix("_quadratic").unwrap_or(&self.name);
                format!("feat:quadratic:{var}")
            }
            FeatureKind::Product { .. } | FeatureKind::ProductJava { .. } => {
                if let Some((v1, v2)) = self.name.split_once("_x_") {
                    format!("feat:product:{v1}*{v2}")
                } else {
                    format!("feat:product:{}", self.name)
                }
            }
            FeatureKind::Threshold { threshold } => {
                let var = strip_indexed_suffix(&self.name, "_threshold_");
                format!("feat:threshold:{var}>={threshold}")
            }
            FeatureKind::Hinge {
                min_knot,
                max_knot,
                reverse,
            } => {
                if *reverse {
                    let var = strip_indexed_suffix(&self.name, "_hinge_rev_");
                    format!("feat:hinge_rev:{var}@{min_knot}..{max_knot}")
                } else {
                    let var = strip_indexed_suffix(&self.name, "_hinge_fwd_");
                    format!("feat:hinge_fwd:{var}@{min_knot}..{max_knot}")
                }
            }
            FeatureKind::Binary { .. } => format!("feat:cat:{}", self.name),
        }
    }
}

/// Factory that generates Maxent [`Feature`] vectors from environmental variable data.
///
/// Matches the exact feature ordering, knot formulas, and naming conventions of
/// `maxent::FeatureGenerator` in `maxentcpp/src/cpp/include/maxent/feature.hpp`.
pub struct FeatureGenerator;

impl FeatureGenerator {
    /// Generate features from owned `(name, values)` variable pairs.
    pub fn generate(
        data: &[(String, Vec<f64>)],
        cfg: &FeatureConfig,
        categorical_indices: &[usize],
    ) -> Vec<Feature> {
        let shared: Vec<(String, Arc<Vec<f64>>)> = data
            .iter()
            .map(|(nm, vals)| (nm.clone(), Arc::new(vals.clone())))
            .collect();
        Self::generate_shared(&shared, cfg, categorical_indices)
    }

    /// Generate features from pre-shared `(name, Arc<Vec<f64>>)` variable columns
    /// without duplicating underlying sample vectors.
    pub fn generate_shared(
        data: &[(String, Arc<Vec<f64>>)],
        cfg: &FeatureConfig,
        categorical_indices: &[usize],
    ) -> Vec<Feature> {
        let mut features = Vec::new();
        let mut is_categorical = vec![false; data.len()];
        for &idx in categorical_indices {
            if idx < data.len() {
                is_categorical[idx] = true;
            }
        }

        let mut mins = Vec::with_capacity(data.len());
        let mut maxs = Vec::with_capacity(data.len());
        for (_, vals) in data {
            let (vmin, vmax) = slice_min_max(vals);
            mins.push(vmin);
            maxs.push(vmax);
        }

        let mut cont_indices = Vec::new();

        for (i, (vname, sp)) in data.iter().enumerate() {
            let vmin = mins[i];
            let vmax = maxs[i];

            if is_categorical[i] {
                let bins = Feature::make_all_binary(Arc::clone(sp), vname, i);
                features.extend(bins);
                continue;
            }

            cont_indices.push(i);

            if cfg.linear {
                let mut f =
                    Feature::new_linear(Arc::clone(sp), format!("{vname}_linear"), vmin, vmax);
                f.var_index = Some(i);
                features.push(f);
            }

            if cfg.quadratic {
                let mut f = if cfg.java_scaling {
                    let (min_sq, max_sq) = if vmin <= 0.0 && vmax >= 0.0 {
                        (0.0, (vmin * vmin).max(vmax * vmax))
                    } else {
                        let a = vmin * vmin;
                        let b = vmax * vmax;
                        (a.min(b), a.max(b))
                    };
                    Feature {
                        name: format!("{vname}_quadratic"),
                        kind: FeatureKind::QuadraticJava {
                            raw_min: vmin,
                            raw_max: vmax,
                        },
                        lambda: 0.0,
                        min_val: min_sq,
                        max_val: max_sq,
                        values: Some(Arc::clone(sp)),
                        var_index: Some(i),
                        var_index2: None,
                        expectation: 0.0,
                        sample_expectation: 0.0,
                        sample_deviation: 0.0,
                        contribution: 0.0,
                    }
                } else {
                    Feature::new_quadratic(
                        Arc::clone(sp),
                        format!("{vname}_quadratic"),
                        vmin,
                        vmax,
                    )
                };
                f.var_index = Some(i);
                features.push(f);
            }

            if cfg.threshold && vmin < vmax {
                if cfg.java_thresholds {
                    let knots =
                        crate::java_compat::unique_midpoint_thresholds(sp, cfg.n_thresholds);
                    for (idx, t) in knots.into_iter().enumerate() {
                        let mut f = Feature::new_threshold(
                            Arc::clone(sp),
                            format!("{vname}_threshold_{}", idx + 1),
                            t,
                        );
                        f.var_index = Some(i);
                        features.push(f);
                    }
                } else if cfg.n_thresholds > 0 {
                    let denom = (cfg.n_thresholds as f64) + 1.0;
                    for k in 1..=cfg.n_thresholds {
                        let t = vmin + (vmax - vmin) * (k as f64) / denom;
                        let mut f = Feature::new_threshold(
                            Arc::clone(sp),
                            format!("{vname}_threshold_{k}"),
                            t,
                        );
                        f.var_index = Some(i);
                        features.push(f);
                    }
                }
            }

            if cfg.hinge && cfg.n_hinges > 0 && vmin < vmax {
                let denom = (cfg.n_hinges as f64) + 1.0;
                for k in 1..=cfg.n_hinges {
                    let knot = vmin + (vmax - vmin) * (k as f64) / denom;
                    // Forward hinge: [knot, vmax]
                    if let Ok(mut fwd) = Feature::new_hinge(
                        Arc::clone(sp),
                        format!("{vname}_hinge_fwd_{k}"),
                        knot,
                        vmax,
                        false,
                    ) {
                        fwd.var_index = Some(i);
                        features.push(fwd);
                    }
                    // Reverse hinge: [vmin, knot]
                    if let Ok(mut rev) = Feature::new_hinge(
                        Arc::clone(sp),
                        format!("{vname}_hinge_rev_{k}"),
                        vmin,
                        knot,
                        true,
                    ) {
                        rev.var_index = Some(i);
                        features.push(rev);
                    }
                }
            }
        }

        // Pairwise product features across continuous variables only
        if cfg.product && cont_indices.len() >= 2 {
            for ci in 0..cont_indices.len() {
                for cj in (ci + 1)..cont_indices.len() {
                    let i = cont_indices[ci];
                    let j = cont_indices[cj];
                    let pname = format!("{}_x_{}", data[i].0, data[j].0);
                    if cfg.java_scaling {
                        let x1 = &data[i].1;
                        let x2 = &data[j].1;
                        let mut mn = f64::INFINITY;
                        let mut mx = f64::NEG_INFINITY;
                        for (&a, &b) in x1.iter().zip(x2.iter()) {
                            let p = a * b;
                            if p < mn { mn = p; }
                            if p > mx { mx = p; }
                        }
                        if mn.is_finite() && mx.is_finite() {
                            features.push(Feature {
                                name: pname,
                                kind: FeatureKind::ProductJava {
                                    values2: Some(Arc::clone(x2)),
                                    raw_min1: mins[i],
                                    raw_max1: maxs[i],
                                    raw_min2: mins[j],
                                    raw_max2: maxs[j],
                                },
                                lambda: 0.0,
                                min_val: mn,
                                max_val: mx,
                                values: Some(Arc::clone(x1)),
                                var_index: Some(i),
                                var_index2: Some(j),
                                expectation: 0.0,
                                sample_expectation: 0.0,
                                sample_deviation: 0.0,
                                contribution: 0.0,
                            });
                        }
                    } else if let Ok(mut f) = Feature::new_product(
                        Arc::clone(&data[i].1),
                        Arc::clone(&data[j].1),
                        pname,
                        mins[i],
                        maxs[i],
                        mins[j],
                        maxs[j],
                    ) {
                        f.var_index = Some(i);
                        f.var_index2 = Some(j);
                        features.push(f);
                    }
                }
            }
        }

        features
    }

    /// Generate env-only (streaming) features from variable extrema and category sets
    /// without storing background sample vectors in memory.
    ///
    /// Produces features in the exact same order, naming, knots, and variable indices
    /// as [`FeatureGenerator::generate`], ready for evaluation via [`Feature::eval_from_env`].
    pub fn generate_from_specs(specs: &[VarSpec], cfg: &FeatureConfig) -> Vec<Feature> {
        let mut features = Vec::new();
        let mut cont_indices = Vec::new();

        for (i, spec) in specs.iter().enumerate() {
            let vname = &spec.name;
            let vmin = spec.min_val;
            let vmax = spec.max_val;

            if let Some(cats) = &spec.categories {
                let distinct = sorted_distinct_values(cats);
                for cat_val in distinct {
                    let fname = format!("({}={})", vname, cat_val as i32);
                    features.push(Feature::new_binary_env(fname, cat_val, i));
                }
                continue;
            }

            cont_indices.push(i);

            if cfg.linear {
                features.push(Feature::new_linear_env(
                    format!("{vname}_linear"),
                    vmin,
                    vmax,
                    i,
                ));
            }

            if cfg.quadratic {
                features.push(Feature::new_quadratic_env(
                    format!("{vname}_quadratic"),
                    vmin,
                    vmax,
                    i,
                ));
            }

            if cfg.threshold && cfg.n_thresholds > 0 && vmin < vmax {
                let denom = (cfg.n_thresholds as f64) + 1.0;
                for k in 1..=cfg.n_thresholds {
                    let t = vmin + (vmax - vmin) * (k as f64) / denom;
                    features.push(Feature::new_threshold_env(
                        format!("{vname}_threshold_{k}"),
                        t,
                        vmin,
                        vmax,
                        i,
                    ));
                }
            }

            if cfg.hinge && cfg.n_hinges > 0 && vmin < vmax {
                let denom = (cfg.n_hinges as f64) + 1.0;
                for k in 1..=cfg.n_hinges {
                    let knot = vmin + (vmax - vmin) * (k as f64) / denom;
                    if let Ok(fwd) = Feature::new_hinge_env(
                        format!("{vname}_hinge_fwd_{k}"),
                        knot,
                        vmax,
                        false,
                        i,
                    ) {
                        features.push(fwd);
                    }
                    if let Ok(rev) = Feature::new_hinge_env(
                        format!("{vname}_hinge_rev_{k}"),
                        vmin,
                        knot,
                        true,
                        i,
                    ) {
                        features.push(rev);
                    }
                }
            }
        }

        if cfg.product && cont_indices.len() >= 2 {
            for ci in 0..cont_indices.len() {
                for cj in (ci + 1)..cont_indices.len() {
                    let i = cont_indices[ci];
                    let j = cont_indices[cj];
                    let pname = format!("{}_x_{}", specs[i].name, specs[j].name);
                    features.push(Feature::new_product_env(
                        pname,
                        specs[i].min_val,
                        specs[i].max_val,
                        specs[j].min_val,
                        specs[j].max_val,
                        i,
                        j,
                    ));
                }
            }
        }

        features
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(a: f64, b: f64) {
        assert!(
            (a - b).abs() < 1e-12,
            "expected {b}, got {a} (diff = {})",
            (a - b).abs()
        );
    }

    #[test]
    fn linear_eval_and_clamping() {
        let vals = Arc::new(vec![-5.0, 0.0, 5.0, 10.0, 15.0]);
        let mut f = Feature::new_linear(vals, "temp_linear", 0.0, 10.0);
        f.set_var_index(Some(0));

        assert_eq!(f.type_name(), "linear");
        assert!(!f.is_binary());
        assert_eq!(f.size(), 5);

        // eval(idx) does NOT clamp out-of-range values
        assert_close(f.eval(0), -0.5);
        assert_close(f.eval(1), 0.0);
        assert_close(f.eval(2), 0.5);
        assert_close(f.eval(3), 1.0);
        assert_close(f.eval(4), 1.5);

        // eval_from_env clamps to [0.0, 1.0]
        assert_close(f.eval_from_env(&[-5.0]).unwrap(), 0.0);
        assert_close(f.eval_from_env(&[3.0]).unwrap(), 0.3);
        assert_close(f.eval_from_env(&[15.0]).unwrap(), 1.0);

        // Degenerate min == max returns 0.0
        let mut flat = Feature::new_linear(Arc::new(vec![5.0, 5.0]), "flat", 5.0, 5.0);
        flat.set_var_index(Some(0));
        assert_close(flat.eval(0), 0.0);
        assert_close(flat.eval_from_env(&[5.0]).unwrap(), 0.0);
        assert_close(flat.eval_from_env(&[9.0]).unwrap(), 0.0);
    }

    #[test]
    fn quadratic_eval_and_clamping() {
        let vals = Arc::new(vec![-5.0, 0.0, 5.0, 10.0, 15.0]);
        let mut f = Feature::new_quadratic(vals, "temp_quadratic", 0.0, 10.0);
        f.set_var_index(Some(0));

        assert_eq!(f.type_name(), "quadratic");
        assert!(!f.is_binary());

        // Unclamped in eval(idx)
        assert_close(f.eval(0), 0.25); // (-0.5)^2
        assert_close(f.eval(1), 0.0);
        assert_close(f.eval(2), 0.25);
        assert_close(f.eval(3), 1.0);
        assert_close(f.eval(4), 2.25); // (1.5)^2

        // Clamped BEFORE squaring in eval_from_env: (-5 -> clamp(-0.5, 0, 1) = 0 -> 0^2 = 0)
        assert_close(f.eval_from_env(&[-5.0]).unwrap(), 0.0);
        assert_close(f.eval_from_env(&[5.0]).unwrap(), 0.25);
        assert_close(f.eval_from_env(&[15.0]).unwrap(), 1.0);
    }

    #[test]
    fn product_eval_and_clamping() {
        let v1 = Arc::new(vec![0.0, 5.0, 10.0]);
        let v2 = Arc::new(vec![0.0, 2.0, 4.0]);
        let mut f = Feature::new_product(v1, v2, "t_x_p", 0.0, 10.0, 0.0, 4.0).unwrap();
        f.set_var_index(Some(0));
        f.set_var_index2(Some(1));

        assert_eq!(f.type_name(), "product");
        assert!(!f.is_binary());
        assert_close(f.eval(0), 0.0);
        assert_close(f.eval(1), 0.25);
        assert_close(f.eval(2), 1.0);

        // Out-of-range clamping per factor in eval_from_env
        assert_close(f.eval_from_env(&[-3.0, 2.0]).unwrap(), 0.0);
        assert_close(f.eval_from_env(&[20.0, 2.0]).unwrap(), 0.5);
        assert_close(f.eval_from_env(&[5.0, 10.0]).unwrap(), 0.5);

        // Mismatched lengths rejected
        assert!(
            Feature::new_product(
                Arc::new(vec![1.0, 2.0]),
                Arc::new(vec![1.0]),
                "bad",
                0.0,
                2.0,
                0.0,
                1.0
            )
            .is_err()
        );
    }

    #[test]
    fn threshold_non_strict_and_binary_flag() {
        let vals = Arc::new(vec![1.0, 5.0, 10.0, 4.999999999]);
        let mut f = Feature::new_threshold(vals, "t_thresh", 5.0);
        f.set_var_index(Some(0));

        assert_eq!(f.type_name(), "threshold");
        assert!(f.is_binary());
        assert_close(f.min_val(), 1.0);
        assert_close(f.max_val(), 10.0);
        assert_close(f.threshold().unwrap(), 5.0);

        assert_close(f.eval(0), 0.0);
        assert_close(f.eval(1), 1.0); // non-strict >=
        assert_close(f.eval(2), 1.0);
        assert_close(f.eval(3), 0.0);

        assert_close(f.eval_from_env(&[5.0]).unwrap(), 1.0);
        assert_close(f.eval_from_env(&[4.999999999]).unwrap(), 0.0);
    }

    #[test]
    fn hinge_forward_and_reverse() {
        let vals = Arc::new(vec![0.0, 2.0, 5.0, 8.0, 10.0]);
        let mut fwd = Feature::new_hinge(Arc::clone(&vals), "h_fwd", 2.0, 8.0, false).unwrap();
        fwd.set_var_index(Some(0));

        assert_eq!(fwd.type_name(), "hinge");
        assert!(!fwd.is_binary());
        assert!(!fwd.is_reverse());
        assert_close(fwd.min_val(), 2.0);
        assert_close(fwd.max_val(), 8.0);

        assert_close(fwd.eval(0), 0.0);
        assert_close(fwd.eval(1), 0.0);
        assert_close(fwd.eval(2), 0.5);
        assert_close(fwd.eval(3), 1.0);
        assert_close(fwd.eval(4), 8.0 / 6.0); // unclamped in eval(idx)
        assert_close(fwd.eval_from_env(&[10.0]).unwrap(), 1.0); // clamped in eval_from_env
        assert_close(fwd.eval_from_env(&[1.0]).unwrap(), 0.0);

        let mut rev = Feature::new_hinge(vals, "h_rev", 2.0, 8.0, true).unwrap();
        rev.set_var_index(Some(0));
        assert_eq!(rev.type_name(), "reverse_hinge");
        assert!(!rev.is_binary());
        assert!(rev.is_reverse());

        assert_close(rev.eval(0), 8.0 / 6.0); // unclamped in eval(idx)
        assert_close(rev.eval(1), 1.0);
        assert_close(rev.eval(2), 0.5);
        assert_close(rev.eval(3), 0.0);
        assert_close(rev.eval(4), 0.0);
        assert_close(rev.eval_from_env(&[0.0]).unwrap(), 1.0); // clamped in eval_from_env
        assert_close(rev.eval_from_env(&[8.0]).unwrap(), 0.0);

        assert!(Feature::new_hinge(Arc::new(vec![1.0]), "bad", 5.0, 5.0, false).is_err());
        assert!(Feature::new_hinge(Arc::new(vec![1.0]), "bad", 6.0, 5.0, false).is_err());
    }

    #[test]
    fn binary_feature_and_make_all() {
        let vals = Arc::new(vec![3.0, 1.0, 2.0, 1.0, 3.0]);
        let bins = Feature::make_all_binary(vals, "landcover", 2);
        assert_eq!(bins.len(), 3);
        assert_eq!(bins[0].name(), "(landcover=1)");
        assert_eq!(bins[1].name(), "(landcover=2)");
        assert_eq!(bins[2].name(), "(landcover=3)");

        for b in &bins {
            assert_eq!(b.type_name(), "binary");
            assert!(b.is_binary());
            assert_close(b.min_val(), 0.0);
            assert_close(b.max_val(), 1.0);
            assert_eq!(b.var_index(), Some(2));
        }

        assert_close(bins[0].eval(0), 0.0);
        assert_close(bins[0].eval(1), 1.0);
        assert_close(bins[0].eval_from_env(&[0.0, 0.0, 1.0]).unwrap(), 1.0);
        assert_close(bins[0].eval_from_env(&[0.0, 0.0, 2.0]).unwrap(), 0.0);
    }

    #[test]
    fn feature_generator_ordering_categorical_and_streaming_equivalence() {
        let data = vec![
            ("temp".to_string(), vec![10.0, 20.0, 30.0, 15.0]),
            ("soil".to_string(), vec![2.0, 1.0, 3.0, 1.0]),
            ("prec".to_string(), vec![50.0, 100.0, 200.0, 125.0]),
        ];
        let cfg = FeatureConfig {
            linear: true,
            quadratic: true,
            product: true,
            threshold: true,
            hinge: true,
            n_thresholds: 3,
            n_hinges: 2,
            ..FeatureConfig::default()
        };

        let dense = FeatureGenerator::generate(&data, &cfg, &[1]);
        // Continuous vars (temp, prec): each gets 1 lin + 1 quad + 3 thresh + 4 hinges = 9 (18 total)
        // Categorical var (soil): 3 distinct values -> 3 binary features
        // Product across continuous pairs only (temp_x_prec): 1 product feature
        // Total = 9 + 3 + 9 + 1 = 22
        assert_eq!(dense.len(), 22);

        let expected_names = vec![
            "temp_linear",
            "temp_quadratic",
            "temp_threshold_1",
            "temp_threshold_2",
            "temp_threshold_3",
            "temp_hinge_fwd_1",
            "temp_hinge_rev_1",
            "temp_hinge_fwd_2",
            "temp_hinge_rev_2",
            "(soil=1)",
            "(soil=2)",
            "(soil=3)",
            "prec_linear",
            "prec_quadratic",
            "prec_threshold_1",
            "prec_threshold_2",
            "prec_threshold_3",
            "prec_hinge_fwd_1",
            "prec_hinge_rev_1",
            "prec_hinge_fwd_2",
            "prec_hinge_rev_2",
            "temp_x_prec",
        ];
        let actual_names: Vec<&str> = dense.iter().map(Feature::name).collect();
        assert_eq!(actual_names, expected_names);

        // Streaming spec-based generation produces identical names, types, extrema, and evaluations!
        let specs = vec![
            VarSpec::continuous("temp", 10.0, 30.0),
            VarSpec::categorical("soil", [2.0, 1.0, 3.0, 1.0]),
            VarSpec::continuous("prec", 50.0, 200.0),
        ];
        let streaming = FeatureGenerator::generate_from_specs(&specs, &cfg);
        assert_eq!(streaming.len(), dense.len());

        for row in 0..4 {
            let env = vec![data[0].1[row], data[1].1[row], data[2].1[row]];
            for (df, sf) in dense.iter().zip(streaming.iter()) {
                assert_eq!(df.name(), sf.name());
                assert_eq!(df.type_name(), sf.type_name());
                assert_eq!(df.is_binary(), sf.is_binary());
                assert_close(df.min_val(), sf.min_val());
                assert_close(df.max_val(), sf.max_val());
                assert_eq!(sf.size(), 0);

                let v_idx = df.eval(row);
                let v_env = sf.eval_from_env(&env).unwrap();
                assert_close(v_idx, v_env);
            }
        }
    }

    #[test]
    fn mutable_model_parameters_and_errors() {
        let mut f = Feature::new_linear(Arc::new(vec![0.0, 10.0]), "x", 0.0, 10.0);
        assert_close(f.lambda(), 0.0);
        f.set_lambda(1.25);
        f.increase_lambda(-0.25);
        assert_close(f.lambda(), 1.0);

        f.set_expectation(0.4);
        f.set_sample_expectation(0.6);
        f.set_sample_deviation(0.05);
        assert_close(f.expectation(), 0.4);
        assert_close(f.sample_expectation(), 0.6);
        assert_close(f.sample_deviation(), 0.05);

        // Out-of-bounds index and unset var_index return clean Err
        assert!(f.try_eval(2).is_err());
        assert!(f.eval_from_env(&[5.0]).is_err());
    }

    #[test]
    fn canonical_id_formats_all_feature_variants() {
        let data = vec![
            ("bio1".to_string(), vec![0.0, 5.0, 10.0]),
            ("bio2".to_string(), vec![10.0, 20.0, 30.0]),
            ("soil".to_string(), vec![1.0, 2.0, 1.0]),
        ];
        let cfg = FeatureConfig {
            linear: true,
            quadratic: true,
            product: true,
            threshold: true,
            hinge: true,
            n_thresholds: 1,
            n_hinges: 1,
            ..FeatureConfig::default()
        };
        let feats = FeatureGenerator::generate(&data, &cfg, &[2]);
        let ids: Vec<String> = feats.iter().map(Feature::canonical_id).collect();
        assert!(ids.contains(&"feat:linear:bio1".to_string()));
        assert!(ids.contains(&"feat:quadratic:bio1".to_string()));
        assert!(ids.contains(&"feat:threshold:bio1>=5".to_string()));
        assert!(ids.contains(&"feat:hinge_fwd:bio1@5..10".to_string()));
        assert!(ids.contains(&"feat:hinge_rev:bio1@0..5".to_string()));
        assert!(ids.contains(&"feat:product:bio1*bio2".to_string()));
        assert!(ids.contains(&"feat:cat:(soil=1)".to_string()));
        assert!(ids.contains(&"feat:cat:(soil=2)".to_string()));
    }

    #[test]
    fn eval_into_slice_matches_try_eval_within_1e15() {
        let n = 137usize;
        let bio1: Vec<f64> = (0..n).map(|i| -3.5 + (i as f64) * 0.13).collect();
        let bio2: Vec<f64> = (0..n).map(|i| 10.0 + ((i * 7) % 29) as f64 * 0.41).collect();
        let soil: Vec<f64> = (0..n).map(|i| ((i % 4) + 1) as f64).collect();
        let data = vec![
            ("bio1".to_string(), bio1),
            ("bio2".to_string(), bio2),
            ("soil".to_string(), soil),
        ];
        let cfg = FeatureConfig {
            linear: true,
            quadratic: true,
            product: true,
            threshold: true,
            hinge: true,
            n_thresholds: 5,
            n_hinges: 6,
            ..FeatureConfig::default()
        };
        let feats = FeatureGenerator::generate(&data, &cfg, &[2]);
        let mut buf = vec![0.0; n];
        for f in &feats {
            f.eval_into_slice(&mut buf).unwrap();
            for (i, &got) in buf.iter().enumerate() {
                let expected = f.try_eval(i).unwrap();
                assert!(
                    (got - expected).abs() < 1e-15,
                    "mismatch on {}: got={got}, expected={expected}",
                    f.name()
                );
            }
        }
    }
}
