//! Statistical evaluation of Maxent model predictions (`ModelEvaluation` and `EvalMetrics`).
//!
//! Direct 1:1 port of `maxent::ModelEvaluation` and `maxent::EvalResult` in
//! `maxentcpp/src/cpp/include/maxent/model_evaluation.hpp` (originally
//! `density/tools/Stats.java` and `density/tools/Eval.java` in Java Maxent 3.4.4).

/// Aggregate container for all Maxent model evaluation metrics.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EvalMetrics {
    /// Area Under the ROC Curve (Wilcoxon-Mann-Whitney tie-aware statistic in `[0, 1]`).
    pub auc: f64,
    /// Maximum Cohen's Kappa across candidate presence thresholds.
    pub max_kappa: f64,
    /// Threshold at which `max_kappa` is attained.
    pub max_kappa_thresh: f64,
    /// Point-biserial Pearson correlation between predictions and `{1, 0}` presence/absence labels.
    pub correlation: f64,
    /// Mean squared error (`(1 - p)^2` on presences, `a^2` on absences).
    pub square_error: f64,
    /// Average cross-entropy log-loss (with `exp(-20)` probability floor).
    pub logloss: f64,
    /// Misclassification rate at threshold `0.5`.
    pub misclassification: f64,
    /// Sample prevalence (`n_presence / (n_presence + n_absence)`).
    pub prevalence: f64,
}

/// Result of held-out inhomogeneous Poisson process (IPP) occurrence-event log-likelihood evaluation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IppLogLikResult {
    /// Total conditional Poisson-process event log-likelihood `\sum_{s=1}^{m} (\ln \hat{r}(x_s) - \ln Z)`.
    pub loglik: f64,
    /// Mean per-occurrence event log-likelihood `\ell_{\text{IPP}} / m_{\text{test}}`.
    pub mean_loglik: f64,
    /// Held-out test gain in nats over a uniform spatial intensity (`mean_loglik + \ln W`).
    pub test_gain: f64,
    /// Number of finite held-out test presence records evaluated.
    pub n_presence: usize,
    /// Number of finite background quadrature points evaluated.
    pub n_background: usize,
}

/// Result of Peterson, Papeş & Soberón (2008) bootstrap Partial ROC evaluation.
#[derive(Debug, Clone, PartialEq)]
pub struct PartialRocResult {
    /// Mean partial ROC AUC ratio across bootstrap replicates (`> 1.0` indicates better than random).
    pub auc_ratio_mean: f64,
    /// Sample standard deviation of bootstrap partial ROC AUC ratios.
    pub auc_ratio_sd: f64,
    /// Empirical one-sided p-value `(#{ratio <= 1.0}) / n_bootstrap`.
    pub p_value: f64,
    /// Per-replicate partial ROC AUC ratios (length `n_bootstrap`).
    pub auc_ratios: Vec<f64>,
}

/// Result of threshold-optimized True Skill Statistic (Allouche, Tsoar & Kadmon 2006).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TssResult {
    /// Maximum True Skill Statistic (`sensitivity + specificity - 1.0`) in `[-1, 1]`.
    pub max_tss: f64,
    /// Threshold `t` (where `score >= t` is predicted positive) achieving `max_tss`.
    pub max_tss_thresh: f64,
    /// Sensitivity (`TP / P`) at `max_tss_thresh`.
    pub sensitivity: f64,
    /// Specificity (`TN / A`) at `max_tss_thresh`.
    pub specificity: f64,
}

/// Deterministic SplitMix64 + Xoshiro256** PRNG for reproducible bootstrap partial ROC.
struct DeterministicRng {
    s: [u64; 4],
}

impl DeterministicRng {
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

    /// Unbiased uniform integer in `[0, bound)` via Lemire / rejection sampling.
    #[inline]
    fn gen_index(&mut self, bound: usize) -> usize {
        debug_assert!(bound > 0);
        let b = bound as u64;
        if b <= 1 {
            return 0;
        }
        let threshold = b.wrapping_neg() % b;
        loop {
            let r = self.next_u64();
            if r >= threshold {
                return (r % b) as usize;
            }
        }
    }
}

/// Compute 1-based midranks (average rank for ties) of a finite slice.
fn average_ranks(values: &[f64]) -> Vec<f64> {
    let n = values.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| values[a].total_cmp(&values[b]));

    let mut ranks = vec![0.0_f64; n];
    let mut i = 0usize;
    while i < n {
        let v = values[order[i]];
        let mut j = i + 1;
        while j < n && values[order[j]] == v {
            j += 1;
        }
        // 1-based ranks from (i + 1) to j inclusive -> average is 0.5 * (i + 1 + j)
        let avg_rank = 0.5 * ((i + 1 + j) as f64);
        for &idx in &order[i..j] {
            ranks[idx] = avg_rank;
        }
        i = j;
    }
    ranks
}

/// Single-replicate partial ROC AUC ratio on descending-sorted presences and ascending-sorted background.
fn partial_roc_single_sorted_desc(
    pres_desc: &[f64],
    bg_asc: &[f64],
    omission_threshold: f64,
) -> f64 {
    let s_min = (1.0 - omission_threshold).clamp(0.0, 1.0);
    let np = pres_desc.len() as f64;
    let nb_len = bg_asc.len();
    let nb = nb_len as f64;

    let mut crossed = s_min <= 0.0;
    let mut a_star = 0.0_f64;
    let mut auc_model = 0.0_f64;

    #[inline]
    fn add_segment(
        s_min: f64,
        crossed: &mut bool,
        a_star: &mut f64,
        auc_model: &mut f64,
        a0: f64,
        s0: f64,
        a1: f64,
        s1: f64,
    ) {
        if !*crossed {
            if s0 >= s_min {
                *crossed = true;
                *a_star = a0;
                *auc_model += (a1 - a0) * 0.5 * (s0 + s1);
            } else if s1 >= s_min {
                let t = (s_min - s0) / (s1 - s0);
                let ax = a0 + t * (a1 - a0);
                *crossed = true;
                *a_star = ax;
                *auc_model += (a1 - ax) * 0.5 * (s_min + s1);
            }
        } else {
            *auc_model += (a1 - a0) * 0.5 * (s0 + s1);
        }
    }

    let mut prev_a = 0.0_f64;
    let mut prev_s = 0.0_f64;
    let mut i = 0usize;
    let mut p_cum = 0usize;

    while i < pres_desc.len() {
        let u = pres_desc[i];
        let mut cnt = 1usize;
        while i + cnt < pres_desc.len() && pres_desc[i + cnt] == u {
            cnt += 1;
        }
        let next_s = ((p_cum + cnt) as f64) / np;

        if crossed || next_s >= s_min {
            let idx_ge = bg_asc.partition_point(|&x| x < u);
            let idx_gt = bg_asc.partition_point(|&x| x <= u);
            let a_pre = ((nb_len - idx_gt) as f64) / nb;
            let a_post = ((nb_len - idx_ge) as f64) / nb;

            if crossed {
                add_segment(
                    s_min,
                    &mut crossed,
                    &mut a_star,
                    &mut auc_model,
                    prev_a,
                    prev_s,
                    a_pre,
                    prev_s,
                );
            }
            add_segment(
                s_min,
                &mut crossed,
                &mut a_star,
                &mut auc_model,
                a_pre,
                prev_s,
                a_post,
                next_s,
            );
            prev_a = a_post;
        }

        prev_s = next_s;
        p_cum += cnt;
        i += cnt;
    }

    add_segment(
        s_min,
        &mut crossed,
        &mut a_star,
        &mut auc_model,
        prev_a,
        prev_s,
        1.0,
        1.0,
    );

    let auc_null = 0.5 * (1.0 - a_star) * (1.0 + a_star);
    if auc_null <= 0.0 {
        1.0 - 0.5 * omission_threshold
    } else {
        auc_model / auc_null
    }
}

/// Statistical evaluation methods for presence/absence species distribution predictions.
pub struct ModelEvaluation;

impl ModelEvaluation {
    /// Arithmetic mean (`0.0` for empty slices).
    #[inline]
    pub fn mean(x: &[f64]) -> f64 {
        if x.is_empty() {
            return 0.0;
        }
        let sum: f64 = x.iter().sum();
        sum / (x.len() as f64)
    }

    /// Population variance (`E[X^2] - E[X]^2`, clamped at `0.0`; matches `Stats.java`).
    #[inline]
    pub fn variance(x: &[f64]) -> f64 {
        if x.is_empty() {
            return 0.0;
        }
        let m = Self::mean(x);
        let sum_sq: f64 = x.iter().map(|&v| v * v).sum();
        let var = sum_sq / (x.len() as f64) - m * m;
        if var < 0.0 { 0.0 } else { var }
    }

    /// Population standard deviation (`sqrt(variance(x))`).
    #[inline]
    pub fn stddev(x: &[f64]) -> f64 {
        Self::variance(x).sqrt()
    }

    /// Cohen's Kappa statistic ported verbatim from `Stats.kappa()` in Java Maxent 3.4.4.
    ///
    /// Note: in `Stats.auc()`, `np` is the count of sorted presence values strictly below the
    /// current threshold (false negatives) and `nn` is the count of sorted absence values
    /// strictly below the current threshold (true negatives).
    #[inline]
    pub fn kappa(np: usize, nn: usize, tp: usize, tn: usize) -> f64 {
        let observed = (nn + tp - np) as f64;
        let all = (tn + tp) as f64;
        if all == 0.0 {
            return 0.0;
        }
        let nn_np = (nn + np) as f64;
        let expected = nn_np * (tn as f64) / all + (all - nn_np) * (tp as f64) / all;
        let denom = all - expected;
        if denom == 0.0 {
            return 0.0;
        }
        (observed - expected) / denom
    }

    /// Tie-aware $O(P \log P + A \log A)$ Wilcoxon-Mann-Whitney AUC returning
    /// `(auc, max_kappa, max_kappa_thresh)`, matching `Stats.auc()` in Java Maxent 3.4.4.
    pub fn auc_with_kappa(presence: &[f64], absence: &[f64]) -> (f64, f64, f64) {
        if presence.is_empty() || absence.is_empty() {
            return (0.5, 0.0, 0.0);
        }

        let mut pres = presence.to_vec();
        let mut abs = absence.to_vec();
        pres.sort_by(f64::total_cmp);
        abs.sort_by(f64::total_cmp);

        let tp = pres.len();
        let tn = abs.len();

        let mut mk = 0.0_f64;
        let mut mkt = abs[0] - 1.0;

        let mut auc_sum: i128 = 0;
        let mut j: usize = 0;
        let mut i: usize = 0;

        while i < tp {
            while j < tn && abs[j] < pres[i] {
                j += 1;
            }

            let k = Self::kappa(i, j, tp, tn);
            let less = j;
            let mut icnt: usize = 1;
            let mut jcnt: usize = 0;

            while j < tn && abs[j] == pres[i] {
                j += 1;
                jcnt += 1;
            }

            while i + 1 < tp && pres[i + 1] == pres[i] {
                i += 1;
                icnt += 1;
            }

            auc_sum += ((2 * less + jcnt) as i128) * (icnt as i128);

            if k > mk {
                mk = k;
                mkt = pres[i];
            }

            i += 1;
        }

        let auc_val = (auc_sum as f64) / (2.0 * (tp as f64) * (tn as f64));
        (auc_val, mk, mkt)
    }

    /// Convenience wrapper returning only the scalar AUC value in `[0, 1]`.
    #[inline]
    pub fn auc(presence: &[f64], absence: &[f64]) -> f64 {
        Self::auc_with_kappa(presence, absence).0
    }

    /// Pearson correlation coefficient in `[-1, 1]`, matching `Stats.correlation()`.
    pub fn correlation(x: &[f64], y: &[f64]) -> Result<f64, String> {
        if x.len() != y.len() {
            return Err("correlation: vectors have different lengths".to_string());
        }
        if x.is_empty() {
            return Ok(0.0);
        }

        let n = x.len() as f64;
        let sum_xy: f64 = x.iter().zip(y.iter()).map(|(&a, &b)| a * b).sum();
        let sx = Self::stddev(x);
        let sy = Self::stddev(y);
        if sx == 0.0 || sy == 0.0 {
            return Ok(0.0);
        }

        Ok((sum_xy / n - Self::mean(x) * Self::mean(y)) / (sx * sy))
    }

    /// Average cross-entropy log-loss (`-log(p)` on presences, `-log(1 - a)` on absences)
    /// with finite prediction clamping to `[0, 1]` and `exp(-20)` floor (`Eval.computeLogloss()`).
    pub fn logloss(presence: &[f64], absence: &[f64]) -> Result<f64, String> {
        let mut error = 0.0_f64;
        let mut cnt: usize = 0;
        let floor = (-20.0_f64).exp();

        for &p in presence {
            if !p.is_finite() {
                return Err("logloss: presence predictions must be finite".to_string());
            }
            let bounded = p.clamp(0.0, 1.0);
            error += bounded.max(floor).ln();
            cnt += 1;
        }
        for &a in absence {
            if !a.is_finite() {
                return Err("logloss: absence predictions must be finite".to_string());
            }
            let bounded = a.clamp(0.0, 1.0);
            error += (1.0 - bounded).max(floor).ln();
            cnt += 1;
        }

        if cnt == 0 {
            Ok(0.0)
        } else {
            Ok(-error / (cnt as f64))
        }
    }

    /// Mean squared error (`(1 - pred)^2` on presences, `pred^2` on absences).
    pub fn square_error(presence: &[f64], absence: &[f64]) -> f64 {
        let mut error = 0.0_f64;
        for &p in presence {
            let d = 1.0 - p;
            error += d * d;
        }
        for &a in absence {
            error += a * a;
        }
        let n = presence.len() + absence.len();
        if n == 0 {
            0.0
        } else {
            error / (n as f64)
        }
    }

    /// Misclassification rate at fixed threshold `0.5`.
    pub fn misclassification(presence: &[f64], absence: &[f64]) -> f64 {
        let mut error = 0.0_f64;
        for &p in presence {
            if p < 0.5 {
                error += 1.0;
            }
        }
        for &a in absence {
            if a >= 0.5 {
                error += 1.0;
            }
        }
        let n = presence.len() + absence.len();
        if n == 0 {
            0.0
        } else {
            error / (n as f64)
        }
    }

    /// Compute all evaluation metrics in a single [`EvalMetrics`] struct.
    pub fn evaluate(presence: &[f64], absence: &[f64]) -> Result<EvalMetrics, String> {
        let (auc, max_kappa, max_kappa_thresh) = Self::auc_with_kappa(presence, absence);

        let n_total = presence.len() + absence.len();
        let mut pred = Vec::with_capacity(n_total);
        let mut truth = Vec::with_capacity(n_total);
        for &p in presence {
            pred.push(p);
            truth.push(1.0);
        }
        for &a in absence {
            pred.push(a);
            truth.push(0.0);
        }
        let correlation = Self::correlation(&pred, &truth)?;
        let square_error = Self::square_error(presence, absence);
        let logloss = Self::logloss(presence, absence)?;
        let misclassification = Self::misclassification(presence, absence);
        let prevalence = if n_total > 0 {
            (presence.len() as f64) / (n_total as f64)
        } else {
            0.0
        };

        Ok(EvalMetrics {
            auc,
            max_kappa,
            max_kappa_thresh,
            correlation,
            square_error,
            logloss,
            misclassification,
            prevalence,
        })
    }

    /// Held-out inhomogeneous Poisson process (IPP) occurrence-event log-likelihood
    /// (Fithian & Hastie 2013), normalized over background quadrature points.
    ///
    /// - `presence`: held-out test occurrence intensity/raw suitability predictions
    ///   (`NaN` ignored; finite non-negative values clamped to `1e-300` floor).
    /// - `background`: background quadrature intensity/raw suitability predictions (`NaN` ignored).
    /// - `bg_weights`: optional non-negative quadrature weights `w_i` (defaults to uniform `1.0`).
    pub fn ipp_loglik(
        presence: &[f64],
        background: &[f64],
        bg_weights: Option<&[f64]>,
    ) -> Result<IppLogLikResult, String> {
        const INTENSITY_FLOOR: f64 = 1e-300;

        if let Some(w) = bg_weights
            && w.len() != background.len()
        {
            return Err("ipp_loglik: weights length must match background length".to_string());
        }

        let mut sum_ln_pres = 0.0_f64;
        let mut n_presence = 0usize;
        for &p in presence {
            if p.is_nan() {
                continue;
            }
            if !p.is_finite() || p < 0.0 {
                return Err(
                    "ipp_loglik: presence predictions must be finite and non-negative".to_string(),
                );
            }
            sum_ln_pres += p.max(INTENSITY_FLOOR).ln();
            n_presence += 1;
        }
        if n_presence == 0 {
            return Err("ipp_loglik: presence must contain at least one finite value".to_string());
        }

        let mut z = 0.0_f64;
        let mut total_weight = 0.0_f64;
        let mut n_background = 0usize;
        match bg_weights {
            None => {
                for &b in background {
                    if b.is_nan() {
                        continue;
                    }
                    if !b.is_finite() || b < 0.0 {
                        return Err(
                            "ipp_loglik: background predictions must be finite and non-negative"
                                .to_string(),
                        );
                    }
                    z += b;
                    total_weight += 1.0;
                    n_background += 1;
                }
            }
            Some(weights) => {
                for (&b, &w) in background.iter().zip(weights.iter()) {
                    if b.is_nan() || w.is_nan() {
                        continue;
                    }
                    if !b.is_finite() || b < 0.0 {
                        return Err(
                            "ipp_loglik: background predictions must be finite and non-negative"
                                .to_string(),
                        );
                    }
                    if !w.is_finite() || w < 0.0 {
                        return Err(
                            "ipp_loglik: background weights must be finite and non-negative"
                                .to_string(),
                        );
                    }
                    z += w * b;
                    total_weight += w;
                    n_background += 1;
                }
            }
        }

        if n_background == 0 || total_weight <= 0.0 {
            return Err(
                "ipp_loglik: background must contain finite values with positive total weight"
                    .to_string(),
            );
        }
        if z <= 0.0 || !z.is_finite() {
            return Err(
                "ipp_loglik: background total weighted intensity Z must be > 0 and finite"
                    .to_string(),
            );
        }

        let ln_z = z.ln();
        let loglik = sum_ln_pres - (n_presence as f64) * ln_z;
        let mean_loglik = loglik / (n_presence as f64);
        let test_gain = mean_loglik + total_weight.ln();

        Ok(IppLogLikResult {
            loglik,
            mean_loglik,
            test_gain,
            n_presence,
            n_background,
        })
    }

    /// Tie-aware Spearman rank correlation coefficient in `[-1, 1]` (`NaN` when `< 2` points
    /// or zero rank variance).
    pub fn spearman_correlation(x: &[f64], y: &[f64]) -> Result<f64, String> {
        if x.len() != y.len() {
            return Err("spearman_correlation: vectors have different lengths".to_string());
        }
        let n = x.len();
        if n < 2 {
            return Ok(f64::NAN);
        }
        let rx = average_ranks(x);
        let ry = average_ranks(y);
        let mean_rank = 0.5 * ((n + 1) as f64);

        let mut num = 0.0_f64;
        let mut sum_sq_x = 0.0_f64;
        let mut sum_sq_y = 0.0_f64;
        for (&a, &b) in rx.iter().zip(ry.iter()) {
            let dx = a - mean_rank;
            let dy = b - mean_rank;
            num += dx * dy;
            sum_sq_x += dx * dx;
            sum_sq_y += dy * dy;
        }
        let den = (sum_sq_x * sum_sq_y).sqrt();
        if den == 0.0 {
            Ok(f64::NAN)
        } else {
            Ok((num / den).clamp(-1.0, 1.0))
        }
    }

    /// Peterson, Papeş & Soberón (2008) bootstrap Partial ROC evaluation.
    ///
    /// Integrates sensitivity `s(a)` over fractional background area predicted present `a`
    /// restricted to `sensitivity >= 1 - omission_threshold` (with exact linear interpolation
    /// at `s = 1 - omission_threshold`), divided by the null random diagonal area over the
    /// exact same horizontal interval `[a_{1-E}, 1]`.
    pub fn partial_roc(
        presence: &[f64],
        background: &[f64],
        omission_threshold: f64,
        n_bootstrap: usize,
        prop_sample: f64,
        seed: u64,
    ) -> Result<PartialRocResult, String> {
        if !omission_threshold.is_finite() || omission_threshold <= 0.0 || omission_threshold > 1.0
        {
            return Err("partial_roc: omission_threshold must be finite and in (0, 1]".to_string());
        }
        if n_bootstrap == 0 {
            return Err("partial_roc: n_bootstrap must be >= 1".to_string());
        }
        if !prop_sample.is_finite() || prop_sample <= 0.0 || prop_sample > 1.0 {
            return Err("partial_roc: prop_sample must be finite and in (0, 1]".to_string());
        }

        let pres: Vec<f64> = presence.iter().copied().filter(|x| x.is_finite()).collect();
        let mut bg: Vec<f64> = background
            .iter()
            .copied()
            .filter(|x| x.is_finite())
            .collect();

        if pres.is_empty() || bg.is_empty() {
            return Err(
                "partial_roc: presence and background must each contain at least one finite value"
                    .to_string(),
            );
        }

        bg.sort_by(f64::total_cmp);

        let n_sample = ((prop_sample * (pres.len() as f64)).round() as usize).max(1);
        let mut rng = DeterministicRng::new(seed);
        let mut boot_pres = Vec::with_capacity(n_sample);
        let mut auc_ratios = Vec::with_capacity(n_bootstrap);
        let mut non_better_count = 0usize;

        for _ in 0..n_bootstrap {
            boot_pres.clear();
            for _ in 0..n_sample {
                boot_pres.push(pres[rng.gen_index(pres.len())]);
            }
            boot_pres.sort_by(|a, b| b.total_cmp(a));

            let ratio = partial_roc_single_sorted_desc(&boot_pres, &bg, omission_threshold);
            if ratio <= 1.0 {
                non_better_count += 1;
            }
            auc_ratios.push(ratio);
        }

        let auc_ratio_mean = Self::mean(&auc_ratios);
        let auc_ratio_sd = if n_bootstrap > 1 {
            let sum_sq: f64 = auc_ratios
                .iter()
                .map(|&r| {
                    let d = r - auc_ratio_mean;
                    d * d
                })
                .sum();
            (sum_sq / ((n_bootstrap - 1) as f64)).max(0.0).sqrt()
        } else {
            0.0
        };
        let p_value = (non_better_count as f64) / (n_bootstrap as f64);

        Ok(PartialRocResult {
            auc_ratio_mean,
            auc_ratio_sd,
            p_value,
            auc_ratios,
        })
    }

    /// Exact `O((P + A) log(P + A))` tie-aware threshold-optimized True Skill Statistic
    /// (`TSS = sensitivity + specificity - 1.0`).
    pub fn tss(presence: &[f64], absence: &[f64]) -> Result<TssResult, String> {
        let mut pres: Vec<f64> = presence.iter().copied().filter(|x| x.is_finite()).collect();
        let mut abs: Vec<f64> = absence.iter().copied().filter(|x| x.is_finite()).collect();

        if pres.is_empty() || abs.is_empty() {
            return Err(
                "tss: presence and absence must each contain at least one finite value".to_string(),
            );
        }

        pres.sort_by(f64::total_cmp);
        abs.sort_by(f64::total_cmp);

        let tp_total = pres.len();
        let tn_total = abs.len();
        let inv_p = 1.0 / (tp_total as f64);
        let inv_a = 1.0 / (tn_total as f64);

        let mut max_tss = f64::NEG_INFINITY;
        let mut max_tss_thresh = pres[0];
        let mut best_sens = 1.0_f64;
        let mut best_spec = 0.0_f64;

        let mut j = 0usize;
        let mut i = 0usize;
        while i < tp_total {
            let thresh = pres[i];
            while j < tn_total && abs[j] < thresh {
                j += 1;
            }

            let sens = ((tp_total - i) as f64) * inv_p;
            let spec = (j as f64) * inv_a;
            let tss_val = sens + spec - 1.0;

            if tss_val > max_tss {
                max_tss = tss_val;
                max_tss_thresh = thresh;
                best_sens = sens;
                best_spec = spec;
            }

            while i + 1 < tp_total && pres[i + 1] == thresh {
                i += 1;
            }
            i += 1;
        }

        Ok(TssResult {
            max_tss,
            max_tss_thresh,
            sensitivity: best_sens,
            specificity: best_spec,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auc_ties_and_metrics_match_java_stats() {
        let (auc_perf, mk, _) = ModelEvaluation::auc_with_kappa(&[0.8, 0.9, 1.0], &[0.1, 0.2, 0.3]);
        assert!((auc_perf - 1.0).abs() < 1e-12);
        assert!((mk - 1.0).abs() < 1e-12);

        let (auc_tie, _, _) = ModelEvaluation::auc_with_kappa(&[0.5, 0.5, 0.5], &[0.5, 0.5, 0.5]);
        assert!((auc_tie - 0.5).abs() < 1e-12);

        let r_pos = ModelEvaluation::correlation(&[1.0, 2.0, 3.0], &[2.0, 4.0, 6.0]).unwrap();
        assert!((r_pos - 1.0).abs() < 1e-12);

        let ll_zero = ModelEvaluation::logloss(&[1.0, 1.0], &[0.0, 0.0]).unwrap();
        assert!(ll_zero.abs() < 1e-12);

        // Floor exp(-20) -> -ln(exp(-20)) = 20.0
        let ll_worst = ModelEvaluation::logloss(&[0.0], &[1.0]).unwrap();
        assert!((ll_worst - 20.0).abs() < 1e-12);

        assert!(ModelEvaluation::logloss(&[f64::NAN], &[0.2]).is_err());
        assert!(ModelEvaluation::logloss(&[0.5], &[f64::INFINITY]).is_err());

        let full = ModelEvaluation::evaluate(&[0.9, 0.85, 0.95], &[0.1, 0.15, 0.2]).unwrap();
        assert!((full.auc - 1.0).abs() < 1e-12);
        assert!((full.prevalence - 0.5).abs() < 1e-12);
        assert_eq!(full.misclassification, 0.0);
    }

    #[test]
    fn ipp_loglik_uniform_invariance_weights_and_zero_floor() {
        // Uniform predictions -> test_gain == 0 and mean_loglik == -ln(W)
        let pres = [0.4, 0.4, 0.4];
        let bg = [0.4; 10];
        let res_unif = ModelEvaluation::ipp_loglik(&pres, &bg, None).unwrap();
        assert_eq!(res_unif.n_presence, 3);
        assert_eq!(res_unif.n_background, 10);
        assert!((res_unif.mean_loglik + 10.0_f64.ln()).abs() < 1e-12);
        assert!(res_unif.test_gain.abs() < 1e-12);

        // Multiplicative scale invariance on raw / unnormalized intensities
        let p1 = [0.8, 1.2, 2.0];
        let b1 = [0.1, 0.2, 0.5, 1.0, 2.0];
        let p2: Vec<f64> = p1.iter().map(|x| x * 37.5).collect();
        let b2: Vec<f64> = b1.iter().map(|x| x * 37.5).collect();
        let r1 = ModelEvaluation::ipp_loglik(&p1, &b1, None).unwrap();
        let r2 = ModelEvaluation::ipp_loglik(&p2, &b2, None).unwrap();
        assert!((r1.loglik - r2.loglik).abs() < 1e-12);
        assert!((r1.mean_loglik - r2.mean_loglik).abs() < 1e-12);
        assert!((r1.test_gain - r2.test_gain).abs() < 1e-12);
        assert!(r1.test_gain > 0.0);

        // Weighted quadrature: duplicating a background cell equals weight 2.0
        let weights = [2.0, 1.0, 1.0, 1.0, 1.0];
        let b_dup = [0.1, 0.1, 0.2, 0.5, 1.0, 2.0];
        let rw = ModelEvaluation::ipp_loglik(&p1, &b1, Some(&weights)).unwrap();
        let rd = ModelEvaluation::ipp_loglik(&p1, &b_dup, None).unwrap();
        assert!((rw.loglik - rd.loglik).abs() < 1e-12);
        assert!((rw.test_gain - rd.test_gain).abs() < 1e-12);

        // Exact zero presence prediction hits 1e-300 floor (finite, not -inf)
        let rz = ModelEvaluation::ipp_loglik(&[0.0, 1.0], &[0.5, 0.5], None).unwrap();
        assert!(rz.loglik.is_finite());

        // Invalid inputs rejected
        assert!(ModelEvaluation::ipp_loglik(&[-0.1], &[0.5], None).is_err());
        assert!(ModelEvaluation::ipp_loglik(&[0.5], &[0.5], Some(&[1.0, 2.0])).is_err());
        assert!(ModelEvaluation::ipp_loglik(&[0.5], &[0.0, 0.0], None).is_err());
    }

    #[test]
    fn partial_roc_monte_carlo_null_and_separated_distributions() {
        // Uniform U(0, 1) presence & background -> auc_ratio_mean ≈ 1.00 ± 0.05
        let mut rng = DeterministicRng::new(20260414);
        let inv_u64 = 1.0 / ((u64::MAX) as f64);
        let pres_unif: Vec<f64> = (0..400).map(|_| (rng.next_u64() as f64) * inv_u64).collect();
        let bg_unif: Vec<f64> = (0..4000).map(|_| (rng.next_u64() as f64) * inv_u64).collect();

        let null_res =
            ModelEvaluation::partial_roc(&pres_unif, &bg_unif, 0.05, 500, 0.5, 42).unwrap();
        assert_eq!(null_res.auc_ratios.len(), 500);
        assert!(
            (null_res.auc_ratio_mean - 1.0).abs() <= 0.05,
            "expected uniform pROC ratio near 1.00 ± 0.05, got {}",
            null_res.auc_ratio_mean
        );

        // Deterministic reproducibility with identical seed
        let null_res_2 =
            ModelEvaluation::partial_roc(&pres_unif, &bg_unif, 0.05, 500, 0.5, 42).unwrap();
        assert_eq!(null_res.auc_ratios, null_res_2.auc_ratios);

        // Well-separated distributions -> auc_ratio_mean > 1.5 and p_value == 0.0
        let pres_high: Vec<f64> = (0..200)
            .map(|_| 0.70 + 0.30 * (rng.next_u64() as f64) * inv_u64)
            .collect();
        let sep_res =
            ModelEvaluation::partial_roc(&pres_high, &bg_unif, 0.05, 500, 0.5, 42).unwrap();
        assert!(
            sep_res.auc_ratio_mean > 1.5,
            "expected strong pROC ratio > 1.5, got {}",
            sep_res.auc_ratio_mean
        );
        assert_eq!(sep_res.p_value, 0.0);

        // At E = 1.0 (full ROC), single-sample ratio == 2.0 * Wilcoxon-Mann-Whitney AUC (even with ties!)
        let mut p_tied = vec![0.9_f64, 0.8, 0.5, 0.5, 0.3];
        p_tied.sort_by(|a, b| b.total_cmp(a));
        let mut b_tied = vec![0.1_f64, 0.2, 0.5, 0.6, 0.8];
        b_tied.sort_by(f64::total_cmp);
        let full_ratio = partial_roc_single_sorted_desc(&p_tied, &b_tied, 1.0);
        let wmw_auc = ModelEvaluation::auc(&p_tied, &b_tied);
        assert!((full_ratio - 2.0 * wmw_auc).abs() < 1e-12);
    }

    #[test]
    fn tss_exact_sweep_with_ties_and_perfect_separation() {
        let perf = ModelEvaluation::tss(&[0.8, 0.9, 1.0], &[0.1, 0.2, 0.3]).unwrap();
        assert!((perf.max_tss - 1.0).abs() < 1e-12);
        assert!((perf.max_tss_thresh - 0.8).abs() < 1e-12);
        assert!((perf.sensitivity - 1.0).abs() < 1e-12);
        assert!((perf.specificity - 1.0).abs() < 1e-12);

        // Overlapping with ties: pres = [0.2, 0.6, 0.6, 0.9], abs = [0.1, 0.3, 0.6, 0.8]
        // At t = 0.6: sens = 3/4 = 0.75, spec = 2/4 = 0.50 -> tss = 0.25
        // At t = 0.2: sens = 4/4 = 1.00, spec = 1/4 = 0.25 -> tss = 0.25
        // First attaining max (0.2) or strictly higher if we check a unique optimum:
        let uniq = ModelEvaluation::tss(&[0.2, 0.7, 0.7, 0.9], &[0.1, 0.3, 0.5, 0.8]).unwrap();
        // At t = 0.7: sens = 3/4 = 0.75, spec = 3/4 = 0.75 -> tss = 0.50
        assert!((uniq.max_tss - 0.5).abs() < 1e-12);
        assert!((uniq.max_tss_thresh - 0.7).abs() < 1e-12);
        assert!((uniq.sensitivity - 0.75).abs() < 1e-12);
        assert!((uniq.specificity - 0.75).abs() < 1e-12);

        // Identical tied predictions -> max_tss == 0.0
        let tied = ModelEvaluation::tss(&[0.5, 0.5], &[0.5, 0.5]).unwrap();
        assert!(tied.max_tss.abs() < 1e-12);
    }
}
