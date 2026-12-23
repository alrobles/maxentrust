//! Java Maxent 3.4.4 `density.Sequential` coordinate-ascent + secant optimizer.
//!
//! Line-by-line Rust port of `maxentcpp/src/cpp/include/maxent/sequential.hpp`
//! (`density/Sequential.java`), instrumented with the zero-cost
//! [`OptimizationObserver`](crate::telemetry::OptimizationObserver) telemetry seam.

use crate::featured_space::{ColSupport, FeaturedSpace, TrainResult};
use crate::telemetry::{IterationTelemetry, NoopObserver, OptimizationObserver, UpdateKind};

const EPS: f64 = 1e-6;

/// Per-feature optimization state tracked across [`Sequential`] iterations.
#[derive(Debug, Clone, Copy)]
pub struct FeatureState {
    pub previous_lambda: f64,
    pub contribution: f64,
    pub previous_contribution: f64,
    pub last_change: i32,
    pub last_expectation_update: i32,
}

impl Default for FeatureState {
    fn default() -> Self {
        Self {
            previous_lambda: 0.0,
            contribution: 0.0,
            previous_contribution: 0.0,
            last_change: -1,
            last_expectation_update: -1,
        }
    }
}

/// Per-iteration checkpoint snapshot (`iteration` is 1-based completed count, matching Java goldens).
#[derive(Debug, Clone)]
pub struct SequentialSnapshot {
    pub iteration: i32,
    pub loss: f64,
    pub entropy: f64,
    pub lambdas: Vec<f64>,
}

/// Configuration parameters for [`Sequential`], defaulting to Java Maxent 3.4.4 constants.
#[derive(Debug, Clone, Copy)]
pub struct SequentialParams {
    pub max_iter: usize,
    pub convergence_threshold: f64,
    pub beta_multiplier: f64,
    pub min_deviation: f64,
    pub parallel_update_frequency: usize,
    pub convergence_test_frequency: usize,
    pub update_cycle: usize,
    pub recent_change: usize,
    pub top_select: usize,
    pub disable_convergence_test: bool,
    pub java_reg_schedule: bool,
}

impl Default for SequentialParams {
    fn default() -> Self {
        Self {
            max_iter: 500,
            convergence_threshold: 1e-5,
            beta_multiplier: 1.0,
            min_deviation: 0.001,
            parallel_update_frequency: 10,
            convergence_test_frequency: 20,
            update_cycle: 20,
            recent_change: 10,
            top_select: 5,
            disable_convergence_test: false,
            java_reg_schedule: false,
        }
    }
}

struct StepOutcome {
    new_loss: f64,
    selected_idx: usize,
    update_kind: UpdateKind,
    alpha: f64,
    delta_lambda: f64,
    new_lambda: f64,
}

/// Full Java Maxent 3.4.4 sequential coordinate-ascent + parallel secant optimizer.
pub struct Sequential<'a> {
    space: &'a mut FeaturedSpace,
    params: SequentialParams,
    state: Vec<FeatureState>,
    iteration: usize,
    reg: f64,
    old_loss: f64,
    previous_loss: f64,
    final_loss: f64,
    converged: bool,
    warm_started: bool,
    // Pre-allocated scratch buffers eliminating per-iteration heap allocations
    dlb_buf: Vec<f64>,
    to_update_buf: Vec<usize>,
    taken_buf: Vec<bool>,
    top_k_buf: Vec<usize>,
    ftu_buf: Vec<f64>,
    alpha_buf: Vec<f64>,
    undo_buf: Vec<f64>,
    contrib_delta_buf: Vec<f64>,
    secant_idx_buf: Vec<usize>,
    secant_uu_buf: Vec<f64>,
    secant_sum_buf: Vec<f64>,
}

impl<'a> Sequential<'a> {
    /// Create a [`Sequential`] optimizer bound to `space`.
    pub fn new(space: &'a mut FeaturedSpace, params: SequentialParams) -> Result<Self, String> {
        space.sync_soa_from_features()?;
        let has_nonzero_lambda = space.lambdas_slice().iter().any(|&l| l != 0.0);
        if has_nonzero_lambda {
            space.set_linear_predictor()?;
            space.set_density()?;
        }
        let nf = space.num_features();
        let n = space.num_points();
        let mut state = vec![FeatureState::default(); nf];
        let lams = space.lambdas_slice();
        for (j, st) in state.iter_mut().enumerate() {
            st.previous_lambda = lams[j];
        }
        let top_k_cap = params.top_select.min(nf);
        Ok(Self {
            space,
            params,
            state,
            iteration: 0,
            reg: 0.0,
            old_loss: 0.0,
            previous_loss: f64::INFINITY,
            final_loss: f64::INFINITY,
            converged: false,
            warm_started: false,
            dlb_buf: vec![0.0; nf],
            to_update_buf: Vec::with_capacity(nf),
            taken_buf: vec![false; nf],
            top_k_buf: Vec::with_capacity(top_k_cap),
            ftu_buf: Vec::with_capacity(n),
            alpha_buf: vec![0.0; nf],
            undo_buf: vec![0.0; nf],
            contrib_delta_buf: vec![0.0; nf],
            secant_idx_buf: Vec::with_capacity(nf),
            secant_uu_buf: Vec::with_capacity(nf),
            secant_sum_buf: Vec::with_capacity(nf),
        })
    }

    /// Enable warm-start step sizing when `space` already holds a non-zero initial `lambda`
    /// vector from an adjacent regularization multiplier (`beta_multiplier`), bypassing the
    /// 50-iteration cold-start `reduce_alpha` step damping.
    pub fn set_warm_start(&mut self, warm: bool) {
        self.warm_started = warm && self.space.lambdas_slice().iter().any(|&l| l != 0.0);
    }

    /// Run optimization with [`NoopObserver`] and no trajectory checkpoints.
    pub fn fit(&mut self) -> Result<TrainResult, String> {
        let mut noop = NoopObserver;
        let (res, _) = self.fit_with_observer(&mut noop, &[])?;
        Ok(res)
    }

    /// Run optimization with [`NoopObserver`] and optional 1-based `trajectory_iterations` snapshots.
    pub fn fit_with_checkpoints(
        &mut self,
        trajectory_iterations: &[i32],
    ) -> Result<(TrainResult, Vec<SequentialSnapshot>), String> {
        let mut noop = NoopObserver;
        self.fit_with_observer(&mut noop, trajectory_iterations)
    }

    /// Run optimization with a generic [`OptimizationObserver`] and optional 1-based checkpoints.
    ///
    /// When `O = NoopObserver`, `observer.is_enabled()` inlines to `false` and the
    /// telemetry block is completely eliminated by LLVM with zero allocations or branches.
    pub fn fit_with_observer<O: OptimizationObserver>(
        &mut self,
        observer: &mut O,
        trajectory_iterations: &[i32],
    ) -> Result<(TrainResult, Vec<SequentialSnapshot>), String> {
        self.space.set_sample_expectations_schedule(
            self.params.beta_multiplier,
            self.params.min_deviation,
            self.params.java_reg_schedule,
        )?;
        self.set_reg();

        let mut checkpoints: Vec<i32> = trajectory_iterations.to_vec();
        checkpoints.sort_unstable();
        let mut cp_idx = 0usize;
        let mut snapshots = Vec::new();

        // Support optional iteration-0 anchor checkpoint if requested.
        let mut new_loss = self.get_loss();
        while cp_idx < checkpoints.len() && checkpoints[cp_idx] < 0 {
            cp_idx += 1;
        }
        if cp_idx < checkpoints.len() && checkpoints[cp_idx] == 0 {
            snapshots.push(self.capture_snapshot(0, new_loss));
            cp_idx += 1;
        }

        self.iteration = 0;
        while self.iteration < self.params.max_iter {
            self.old_loss = new_loss;

            let parallel_iter = (self.iteration > 0)
                && (self.params.parallel_update_frequency > 0)
                && self
                    .iteration
                    .is_multiple_of(self.params.parallel_update_frequency);

            let outcome = if parallel_iter {
                self.do_parallel_update()?
            } else {
                match self.get_best_feature() {
                    Some(j) => self.do_sequential_update(j)?,
                    None => break,
                }
            };
            new_loss = outcome.new_loss;

            let completed_iter = (self.iteration + 1) as i32;

            while cp_idx < checkpoints.len() && checkpoints[cp_idx] < completed_iter {
                cp_idx += 1;
            }
            if cp_idx < checkpoints.len() && checkpoints[cp_idx] == completed_iter {
                snapshots.push(self.capture_snapshot(completed_iter, new_loss));
                cp_idx += 1;
            }

            if observer.is_enabled() {
                let selected_feature_id = if outcome.selected_idx < self.space.num_features() {
                    self.space.features()[outcome.selected_idx]
                        .read()
                        .map_err(|_| "MaxentFeature lock poisoned".to_string())?
                        .canonical_id()
                } else {
                    "batch:parallel_secant".to_string()
                };
                let unregularized_loss = self.space.get_loss_fast();
                let entropy = self.space.get_entropy();
                let active_features = self.count_active_features();

                let frame = IterationTelemetry {
                    iter: completed_iter as u32,
                    selected_feature_id,
                    selected_feature_idx: outcome.selected_idx,
                    update_kind: outcome.update_kind,
                    alpha: outcome.alpha,
                    delta_lambda: outcome.delta_lambda,
                    new_lambda: outcome.new_lambda,
                    regularized_loss: new_loss,
                    unregularized_loss,
                    entropy,
                    active_features,
                };
                observer.on_iteration(&frame);
                if observer.should_cancel() {
                    self.iteration += 1;
                    break;
                }
            }

            if self.termination_test(new_loss) {
                self.iteration += 1;
                self.converged = !self.params.disable_convergence_test;
                break;
            }

            self.iteration += 1;
        }

        self.final_loss = new_loss;
        self.sync_features_and_contributions()?;
        let res = self.result()?;
        Ok((res, snapshots))
    }

    /// Access per-feature optimizer state (`contribution`, `last_change`, etc.).
    pub fn state(&self) -> &[FeatureState] {
        &self.state
    }

    /// Build [`TrainResult`] reflecting the current optimizer and [`FeaturedSpace`] state.
    pub fn result(&self) -> Result<TrainResult, String> {
        let null_l = self.space.null_loss();
        let smooth_l = self.space.get_loss_fast();
        Ok(TrainResult {
            loss: self.final_loss,
            entropy: self.space.get_entropy(),
            iterations: self.iteration,
            converged: self.converged,
            lambdas: self.space.lambdas_slice().to_vec(),
            gain: (null_l - self.final_loss).max(0.0),
            unregularized_gain: null_l - smooth_l,
        })
    }

    fn sync_features_and_contributions(&mut self) -> Result<(), String> {
        let lams = self.space.lambdas_slice();
        let exps = self.space.expectations_slice();
        for (j, st) in self.state.iter().enumerate() {
            let mut guard = self.space.features()[j]
                .write()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            guard.set_lambda(lams[j]);
            guard.set_expectation(exps[j]);
            guard.set_contribution(st.contribution);
        }
        Ok(())
    }

    fn count_active_features(&self) -> usize {
        self.space
            .lambdas_slice()
            .iter()
            .filter(|&&lam| lam != 0.0)
            .count()
    }

    fn capture_snapshot(&self, iteration: i32, loss: f64) -> SequentialSnapshot {
        SequentialSnapshot {
            iteration,
            loss,
            entropy: self.space.get_entropy(),
            lambdas: self.space.lambdas_slice().to_vec(),
        }
    }

    #[inline]
    fn get_loss(&self) -> f64 {
        self.space.get_loss_fast() + self.reg
    }

    #[inline]
    fn set_reg(&mut self) {
        self.reg = self.space.get_l1_reg_fast();
    }

    #[inline]
    fn good_alpha_val(n1: f64, w1: f64, lam: f64, beta1: f64) -> f64 {
        let w0 = 1.0 - w1;
        let n0 = 1.0 - n1;

        if w0 < EPS || w1 < EPS {
            return 0.0;
        }

        if n1 - beta1 > EPS {
            let alpha = ((n1 - beta1) * w0 / ((n0 + beta1) * w1)).ln();
            if alpha.is_finite() && alpha + lam > 0.0 {
                return alpha;
            }
        }
        if n0 - beta1 > EPS {
            let alpha = ((n1 + beta1) * w0 / ((n0 - beta1) * w1)).ln();
            if alpha.is_finite() && alpha + lam < 0.0 {
                return alpha;
            }
        }
        -lam
    }

    #[inline]
    fn good_alpha(&self, j: usize) -> f64 {
        Self::good_alpha_val(
            self.space.sample_expectations_slice()[j],
            self.space.expectations_slice()[j],
            self.space.lambdas_slice()[j],
            self.space.sample_deviations_slice()[j],
        )
    }

    #[inline]
    fn delta_loss_bound_val(n1: f64, w1: f64, lam: f64, beta1: f64) -> f64 {
        if n1 == -1.0 {
            return 0.0;
        }
        let w0 = 1.0 - w1;
        let alpha = Self::good_alpha_val(n1, w1, lam, beta1);
        if !alpha.is_finite() {
            return 0.0;
        }
        let bound = -n1 * alpha
            + (w0 + w1 * crate::math::fast_exp(alpha)).ln()
            + beta1 * ((lam + alpha).abs() - lam.abs());
        if bound.is_nan() { 0.0 } else { bound }
    }

    #[inline]
    fn delta_loss_bound(&self, j: usize) -> f64 {
        Self::delta_loss_bound_val(
            self.space.sample_expectations_slice()[j],
            self.space.expectations_slice()[j],
            self.space.lambdas_slice()[j],
            self.space.sample_deviations_slice()[j],
        )
    }

    #[inline]
    fn derivative(&self, j: usize) -> f64 {
        let n1 = self.space.sample_expectations_slice()[j];
        let w1 = self.space.expectations_slice()[j];
        let beta1 = self.space.sample_deviations_slice()[j];
        let unreg = w1 - n1;
        let lam = self.space.lambdas_slice()[j];
        if lam > 0.0 {
            unreg + beta1
        } else if lam < 0.0 {
            unreg - beta1
        } else if unreg + beta1 > 0.0 {
            unreg + beta1
        } else if unreg - beta1 < 0.0 {
            unreg - beta1
        } else {
            0.0
        }
    }

    fn newton_step_feature(&self, j: usize) -> Result<f64, String> {
        let u_ty = self.space.expectations_slice()[j];
        let lam = self.space.lambdas_slice()[j];
        let dn = self.space.get_density_normalizer();

        let mut u_thu = self.space.compute_feature_sq_sum_fast(j)?;
        u_thu = u_thu / dn - u_ty * u_ty;
        if u_thu < EPS * EPS {
            return Ok(0.0);
        }

        let mut step = -self.derivative(j) / u_thu;
        if (step + lam) * lam < 0.0 {
            step = -lam;
        }
        Ok(step)
    }

    fn newton_step_direction(&mut self) -> Result<f64, String> {
        let nf = self.space.num_features();
        self.secant_idx_buf.clear();
        self.secant_uu_buf.clear();
        for (j, &uj) in self.alpha_buf.iter().enumerate().take(nf) {
            if uj != 0.0 {
                self.secant_idx_buf.push(j);
                self.secant_uu_buf.push(uj);
            }
        }
        let nh = self.secant_idx_buf.len();
        if nh == 0 {
            return Ok(0.0);
        }

        let n = self.space.num_points();
        let dn = self.space.get_density_normalizer();
        self.secant_sum_buf.resize(nh, 0.0);
        self.secant_sum_buf.fill(0.0);
        let mut u_thu = 0.0;
        let mut u_ty = 0.0;

        if !self.space.feature_matrix().is_empty() {
            self.ftu_buf.resize(n, 0.0);
            self.ftu_buf.fill(0.0);
            for jj in 0..nh {
                let j_col = self.secant_idx_buf[jj];
                let weight = self.secant_uu_buf[jj];
                match self.space.col_support(j_col) {
                    ColSupport::BinaryOnes(ones) => {
                        for &i_u32 in ones {
                            self.ftu_buf[i_u32 as usize] += weight;
                        }
                    }
                    ColSupport::Sparse { idx, val } => {
                        for (&i_u32, &v) in idx.iter().zip(val.iter()) {
                            self.ftu_buf[i_u32 as usize] += weight * v;
                        }
                    }
                    ColSupport::Dense => {
                        let col = self.space.feature_col(j_col);
                        crate::math::axpy_unrolled4(&mut self.ftu_buf, col, weight);
                    }
                }
            }
            u_thu = crate::math::dot_sq_unrolled4(self.space.density_slice(), &self.ftu_buf);
            self.space
                .compute_multi_feature_sums_fast(&self.secant_idx_buf, &mut self.secant_sum_buf);
            for jj in 0..nh {
                u_ty += self.secant_uu_buf[jj] * self.secant_sum_buf[jj];
            }
        } else {
            let d = self.space.density_slice();
            let mut snaps = Vec::with_capacity(nh);
            for &j_idx in &self.secant_idx_buf {
                snaps.push(
                    self.space.features()[j_idx]
                        .read()
                        .map_err(|_| "MaxentFeature lock poisoned".to_string())?
                        .clone(),
                );
            }
            for (i, &density_i) in d.iter().enumerate().take(n) {
                let mut f_tu = 0.0;
                for jj in 0..nh {
                    let val = snaps[jj].try_eval(i)?;
                    f_tu += self.secant_uu_buf[jj] * val;
                    self.secant_sum_buf[jj] += density_i * val;
                }
                u_thu += density_i * f_tu * f_tu;
                u_ty += density_i * f_tu;
            }
        }

        let inv_dn = 1.0 / dn;
        let iter_i32 = self.iteration as i32;
        for jj in 0..nh {
            let j_col = self.secant_idx_buf[jj];
            self.space
                .set_expectation_fast(j_col, self.secant_sum_buf[jj] * inv_dn);
            self.state[j_col].last_expectation_update = iter_i32;
        }

        u_ty *= inv_dn;
        u_thu = u_thu * inv_dn - u_ty * u_ty;
        if u_thu < EPS * EPS {
            return Ok(0.0);
        }

        let mut dot = 0.0;
        for jj in 0..nh {
            let j = self.secant_idx_buf[jj];
            dot += self.derivative(j) * self.secant_uu_buf[jj];
        }
        let mut step = -dot / u_thu;

        // Prevent any individual feature weight from flipping sign across zero.
        let lams = self.space.lambdas_slice();
        for jj in 0..nh {
            let j = self.secant_idx_buf[jj];
            let uj = self.secant_uu_buf[jj];
            let lam = lams[j];
            if (step * uj + lam) * lam < 0.0 {
                step = -lam / uj;
            }
        }
        Ok(step)
    }

    fn new_loss_change(&self, j: usize, alpha: f64) -> Result<f64, String> {
        let lam = self.space.lambdas_slice()[j];
        let beta1 = self.space.sample_deviations_slice()[j];
        let sample_exp = self.space.sample_expectations_slice()[j];
        let z = self.space.compute_partition_trial_fast(j, alpha)?;
        Ok(-alpha * sample_exp + z.ln() + ((lam + alpha).abs() - lam.abs()) * beta1)
    }

    fn search_alpha(&self, j: usize, mut alpha: f64) -> Result<f64, String> {
        let mut current = self.new_loss_change(j, alpha)?;
        loop {
            let trial = self.new_loss_change(j, alpha * 4.0)?;
            if trial >= current || !trial.is_finite() {
                break;
            }
            current = trial;
            alpha *= 4.0;
        }
        let trial2 = self.new_loss_change(j, alpha * 2.0)?;
        if trial2 < current && trial2.is_finite() {
            alpha *= 2.0;
        }
        Ok(alpha)
    }

    #[inline]
    fn reduce_alpha(&self, alpha: f64) -> f64 {
        if self.warm_started {
            return alpha;
        }
        if self.iteration < 10 {
            alpha / 50.0
        } else if self.iteration < 20 {
            alpha / 10.0
        } else if self.iteration < 50 {
            alpha / 3.0
        } else {
            alpha
        }
    }

    fn populate_dlb_buf(&mut self) {
        let nf = self.space.num_features();
        let se = self.space.sample_expectations_slice();
        let ex = self.space.expectations_slice();
        let lm = self.space.lambdas_slice();
        let sd = self.space.sample_deviations_slice();
        for j in 0..nf {
            self.dlb_buf[j] = Self::delta_loss_bound_val(se[j], ex[j], lm[j], sd[j]);
        }
    }

    fn get_best_feature(&mut self) -> Option<usize> {
        self.populate_dlb_buf();
        let mut best_lb = 1.0f64;
        let mut best_j: Option<usize> = None;
        for (j, &lb) in self.dlb_buf.iter().enumerate() {
            if lb < best_lb {
                best_lb = lb;
                best_j = Some(j);
            }
        }
        best_j
    }

    /// Populate `self.to_update_buf` in-place (zero allocations).
    /// When `dlb_ready == true`, reuses `self.dlb_buf` directly instead of recomputing
    /// `delta_loss_bound` across all `nf` features.
    fn populate_features_to_update(&mut self, dlb_ready: bool) {
        let nf = self.space.num_features();
        self.to_update_buf.clear();
        self.taken_buf.fill(false);

        let iter_i32 = self.iteration as i32;
        let recent_i32 = self.params.recent_change as i32;
        let cycle = self.params.update_cycle;
        let iter_mod = if cycle > 0 { self.iteration % cycle } else { 0 };

        // Pass 1: recent-change OR cyclic slot.
        for j in 0..nf {
            let last = self.state[j].last_change;
            let recent = iter_i32 < last + recent_i32;
            let cyclic = cycle > 0 && (j % cycle == iter_mod);
            if recent || cyclic {
                self.to_update_buf.push(j);
                self.taken_buf[j] = true;
            }
        }

        // Pass 2: linear top-`top_select` by `dlb_buf` ascending with exact stable tie-breaking (`a < b`).
        if !dlb_ready {
            self.populate_dlb_buf();
        }
        let k = self.params.top_select.min(nf);
        if k > 0 {
            self.top_k_buf.clear();
            for j in 0..nf {
                let val = self.dlb_buf[j];
                let cur_len = self.top_k_buf.len();
                if cur_len == k && !(val < self.dlb_buf[self.top_k_buf[k - 1]]) {
                    continue;
                }
                let mut pos = cur_len;
                while pos > 0 && val < self.dlb_buf[self.top_k_buf[pos - 1]] {
                    pos -= 1;
                }
                if cur_len < k {
                    self.top_k_buf.push(j);
                    for s in (pos..cur_len).rev() {
                        self.top_k_buf[s + 1] = self.top_k_buf[s];
                    }
                    self.top_k_buf[pos] = j;
                } else {
                    for s in (pos..(k - 1)).rev() {
                        self.top_k_buf[s + 1] = self.top_k_buf[s];
                    }
                    self.top_k_buf[pos] = j;
                }
            }
            for &j in &self.top_k_buf {
                if !self.taken_buf[j] {
                    self.to_update_buf.push(j);
                    self.taken_buf[j] = true;
                }
            }
        }
    }

    fn set_feature_expectation(&mut self, j: usize) -> Result<(), String> {
        let dn = self.space.get_density_normalizer();
        if dn <= 0.0 {
            return Ok(());
        }
        let sum = self.space.compute_feature_sum_fast(j)?;
        self.space.set_expectation_fast(j, sum / dn);
        self.state[j].last_expectation_update = self.iteration as i32;
        Ok(())
    }

    fn increase_lambda_with_to_update_buf(&mut self, j: usize, alpha: f64) -> Result<f64, String> {
        let lam = self.space.lambdas_slice()[j];
        let dev = self.space.sample_deviations_slice()[j];
        self.reg += ((lam + alpha).abs() - lam.abs()) * dev;
        self.space
            .increase_lambda_selective_fast(j, alpha, &self.to_update_buf)?;
        let iter_i32 = self.iteration as i32;
        for &jj in &self.to_update_buf {
            self.state[jj].last_expectation_update = iter_i32;
        }
        Ok(self.get_loss())
    }

    fn increase_lambda_single(&mut self, j: usize, alpha: f64) -> Result<f64, String> {
        let lam = self.space.lambdas_slice()[j];
        let dev = self.space.sample_deviations_slice()[j];
        self.reg += ((lam + alpha).abs() - lam.abs()) * dev;
        let single = [j];
        self.space
            .increase_lambda_selective_fast(j, alpha, &single)?;
        self.state[j].last_expectation_update = self.iteration as i32;
        Ok(self.get_loss())
    }

    fn apply_alpha_buf_batch(&mut self) -> Result<f64, String> {
        self.space
            .increase_lambda_batch_selective_fast(&self.alpha_buf, &self.to_update_buf)?;
        self.set_reg();
        let iter_i32 = self.iteration as i32;
        for &jj in &self.to_update_buf {
            self.state[jj].last_expectation_update = iter_i32;
        }
        Ok(self.get_loss())
    }

    fn apply_undo_buf_batch(&mut self) -> Result<f64, String> {
        self.space
            .increase_lambda_batch_selective_fast(&self.undo_buf, &self.to_update_buf)?;
        self.set_reg();
        let iter_i32 = self.iteration as i32;
        for &jj in &self.to_update_buf {
            self.state[jj].last_expectation_update = iter_i32;
        }
        Ok(self.get_loss())
    }

    fn do_sequential_update(&mut self, j: usize) -> Result<StepOutcome, String> {
        let old_lambda = self.space.lambdas_slice()[j];
        let is_binary = self.space.is_binary_slice()[j];

        if self.state[j].last_expectation_update != (self.iteration as i32) - 1 {
            self.set_feature_expectation(j)?;
            self.dlb_buf[j] = self.delta_loss_bound(j);
        }
        self.state[j].last_change = self.iteration as i32;

        let dlb = self.dlb_buf[j];
        self.populate_features_to_update(true);

        let mut alpha;
        let mut new_loss;
        let update_kind;

        if is_binary {
            alpha = self.good_alpha(j);
            alpha = self.reduce_alpha(alpha);
            new_loss = self.increase_lambda_with_to_update_buf(j, alpha)?;
            update_kind = UpdateKind::CoordinateBinary;
        } else {
            alpha = self.newton_step_feature(j)?;
            alpha = self.reduce_alpha(alpha);
            new_loss = self.increase_lambda_with_to_update_buf(j, alpha)?;

            if new_loss - self.old_loss > dlb {
                // Undo the overshoot Newton step and line-search from good_alpha.
                let _ = self.increase_lambda_single(j, -alpha)?;
                let seed = self.good_alpha(j);
                alpha = self.search_alpha(j, seed)?;
                alpha = self.reduce_alpha(alpha);
                new_loss = self.increase_lambda_with_to_update_buf(j, alpha)?;
                update_kind = UpdateKind::CoordinateLineSearch;
            } else {
                update_kind = UpdateKind::CoordinateNewton;
            }
        }

        // Contribution bookkeeping (Sequential.java:447..462).
        let undoing = alpha * old_lambda < 0.0;
        if undoing {
            self.state[j].contribution += new_loss - self.old_loss;
            if self.state[j].contribution < 0.0 {
                self.state[j].contribution = 0.0;
            }
        } else {
            self.state[j].contribution += self.old_loss - new_loss;
        }

        let new_lambda = self.space.lambdas_slice()[j];

        Ok(StepOutcome {
            new_loss,
            selected_idx: j,
            update_kind,
            alpha,
            delta_lambda: new_lambda - old_lambda,
            new_lambda,
        })
    }

    fn do_parallel_update(&mut self) -> Result<StepOutcome, String> {
        let nf = self.space.num_features();
        let lams = self.space.lambdas_slice();
        let is_bins = self.space.is_binary_slice();

        for j in 0..nf {
            let lam = lams[j];
            if is_bins[j] || lam == 0.0 {
                self.alpha_buf[j] = 0.0;
            } else {
                self.alpha_buf[j] = lam - self.state[j].previous_lambda;
            }
            self.state[j].previous_lambda = lam;
            let mut cd = self.state[j].contribution - self.state[j].previous_contribution;
            if cd < 0.0 {
                cd = 0.0;
            }
            self.contrib_delta_buf[j] = cd;
            self.state[j].previous_contribution = self.state[j].contribution;
        }

        let step = self.newton_step_direction()?;
        let lams = self.space.lambdas_slice();
        for (j, a_j) in self.alpha_buf.iter_mut().enumerate().take(nf) {
            let lam = lams[j];
            *a_j *= step;
            if *a_j != -lam && (*a_j + lam).abs() < EPS {
                *a_j = -lam;
            }
        }

        let loss_was = self.get_loss();
        self.populate_features_to_update(false);
        let mut loss_now = self.apply_alpha_buf_batch()?;

        let applied_step;
        let max_delta;
        if loss_now > loss_was {
            for j in 0..nf {
                self.undo_buf[j] = -self.alpha_buf[j];
            }
            loss_now = self.apply_undo_buf_batch()?;
            applied_step = 0.0;
            max_delta = 0.0;
        } else {
            let delta_loss = loss_was - loss_now;
            let mut contrib_sum = 0.0;
            for j in 0..nf {
                if self.alpha_buf[j] != 0.0 {
                    contrib_sum += self.contrib_delta_buf[j];
                }
            }
            if contrib_sum > 0.0 {
                for j in 0..nf {
                    if self.alpha_buf[j] != 0.0 {
                        self.state[j].contribution +=
                            delta_loss * self.contrib_delta_buf[j] / contrib_sum;
                    }
                }
            }
            applied_step = step;
            max_delta = self
                .alpha_buf
                .iter()
                .fold(0.0f64, |acc, &v| acc.max(v.abs()));
        }

        Ok(StepOutcome {
            new_loss: loss_now,
            selected_idx: usize::MAX,
            update_kind: UpdateKind::ParallelSecant,
            alpha: applied_step,
            delta_lambda: max_delta,
            new_lambda: 0.0,
        })
    }

    fn termination_test(&mut self, new_loss: f64) -> bool {
        if self.params.disable_convergence_test {
            return false;
        }
        if self.iteration == 0 {
            self.previous_loss = new_loss;
            return false;
        }
        if self.params.convergence_test_frequency == 0
            || !self
                .iteration
                .is_multiple_of(self.params.convergence_test_frequency)
        {
            return false;
        }
        if self.previous_loss - new_loss < self.params.convergence_threshold {
            return true;
        }
        self.previous_loss = new_loss;
        false
    }
}

#[cfg(test)]
#[allow(clippy::excessive_precision)]
mod tests {
    use std::sync::{Arc, RwLock};

    use super::*;
    use crate::feature::{FeatureConfig, FeatureGenerator};
    use crate::telemetry::RecordingObserver;

    fn build_asym_fixture() -> (Vec<f64>, Vec<f64>, usize, Vec<usize>) {
        let nrows = 10usize;
        let ncols = 10usize;
        let n = nrows * ncols;
        let mut bio1_raw = vec![0.0; n];
        let mut bio2_raw = vec![0.0; n];
        for r in 0..nrows {
            for c in 0..ncols {
                let idx = r * ncols + c;
                bio1_raw[idx] = (10 + c + 2 * r) as f64;
                bio2_raw[idx] = (100 + 50 * c + 10 * r) as f64;
            }
        }
        let prescale = |v: &[f64]| -> Vec<f64> {
            let mn = v.iter().copied().fold(f64::INFINITY, f64::min);
            let mx = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            v.iter().map(|&x| (x - mn) / (mx - mn)).collect()
        };
        let sample_idx = vec![
            6 * ncols + 8,
            7 * ncols + 7,
            7 * ncols + 8,
            7 * ncols + 9,
            8 * ncols + 7,
            8 * ncols + 8,
            8 * ncols + 9,
            9 * ncols + 7,
            9 * ncols + 8,
            9 * ncols + 9,
        ];
        (prescale(&bio1_raw), prescale(&bio2_raw), n, sample_idx)
    }

    #[test]
    fn java_3_4_4_golden_linear_trajectory_parity() {
        let (bio1, bio2, n, sample_idx) = build_asym_fixture();
        let cfg = FeatureConfig::from_type_names(["linear"], 0, 0);
        let raw_feats = FeatureGenerator::generate(
            &[("bio1".to_string(), bio1), ("bio2".to_string(), bio2)],
            &cfg,
            &[],
        );
        let feats: Vec<_> = raw_feats
            .into_iter()
            .map(|f| Arc::new(RwLock::new(f)))
            .collect();
        let mut fs = FeaturedSpace::new(n, sample_idx, feats, None).unwrap();

        let params = SequentialParams {
            max_iter: 500,
            convergence_threshold: 0.0,
            disable_convergence_test: true,
            ..SequentialParams::default()
        };
        let checkpoints = [1, 2, 3, 5, 10, 20, 50, 100, 200, 500];
        let mut opt = Sequential::new(&mut fs, params).unwrap();
        let (_res, snaps) = opt.fit_with_checkpoints(&checkpoints).unwrap();

        let golden_loss = [
            4.5534670404943647,
            4.5044834711287370,
            4.4580810114815135,
            4.3720945694427646,
            4.1835670471368118,
            3.2037850143863942,
            3.1709389711531495,
            3.1709389280031175,
            3.1709389280031170,
            3.1709389280031170,
        ];
        let golden_entropy = [
            4.6043911168777019,
            4.6021307223743895,
            4.5985044305670746,
            4.5902747732142490,
            4.5581876611341912,
            3.4675596532919681,
            3.1705613150634631,
            3.1709389276298126,
            3.1709389281312537,
            3.1709389281312537,
        ];
        let golden_lam0 = [
            0.0,
            0.0,
            0.0,
            0.13045194323897974,
            0.50462215463779610,
            4.1326468050985640,
            5.8805050188416480,
            5.8795313549995200,
            5.8795313516019400,
            5.8795313516019400,
        ];
        let golden_lam1 = [
            0.14557239069988340,
            0.28771862438045490,
            0.42652212318552490,
            0.56206675272495440,
            0.81416830898974410,
            4.1203851942018460,
            4.0147649660976490,
            4.0135187975142200,
            4.0135187980476040,
            4.0135187980476040,
        ];

        assert_eq!(snaps.len(), 10);
        let mut worst_lam = 0.0f64;
        let mut worst_loss = 0.0f64;
        let mut worst_ent = 0.0f64;
        for (k, snap) in snaps.iter().enumerate() {
            assert_eq!(snap.iteration, checkpoints[k]);
            worst_loss = worst_loss.max((snap.loss - golden_loss[k]).abs());
            worst_ent = worst_ent.max((snap.entropy - golden_entropy[k]).abs());
            worst_lam = worst_lam
                .max((snap.lambdas[0] - golden_lam0[k]).abs())
                .max((snap.lambdas[1] - golden_lam1[k]).abs());
        }
        assert!(worst_loss < 1e-6, "L worst_loss = {worst_loss:e}");
        assert!(worst_ent < 1e-6, "L worst_ent = {worst_ent:e}");
        assert!(worst_lam < 1e-6, "L worst_lam = {worst_lam:e}");
    }

    #[test]
    fn java_3_4_4_golden_lq_and_lqp_trajectory_parity() {
        let (bio1, bio2, n, sample_idx) = build_asym_fixture();
        let checkpoints = [1, 2, 3, 5, 10, 20, 50, 100, 200, 500];

        // --- L+Q (beta_multiplier = 0.8) ---
        let cfg_lq = FeatureConfig::from_type_names(["linear", "quadratic"], 0, 0);
        let raw_lq = FeatureGenerator::generate(
            &[
                ("bio1".to_string(), bio1.clone()),
                ("bio2".to_string(), bio2.clone()),
            ],
            &cfg_lq,
            &[],
        );
        let mut fs_lq = FeaturedSpace::new(
            n,
            sample_idx.clone(),
            raw_lq
                .into_iter()
                .map(|f| Arc::new(RwLock::new(f)))
                .collect(),
            None,
        )
        .unwrap();
        let params_lq = SequentialParams {
            max_iter: 500,
            convergence_threshold: 0.0,
            beta_multiplier: 0.8,
            disable_convergence_test: true,
            ..SequentialParams::default()
        };
        let mut opt_lq = Sequential::new(&mut fs_lq, params_lq).unwrap();
        let (_, snaps_lq) = opt_lq.fit_with_checkpoints(&checkpoints).unwrap();

        let lq_loss = [
            4.5421182033281940,
            4.4821067643752470,
            4.4247504414752160,
            4.3158369946915425,
            4.0820758340185614,
            3.2325401364872697,
            3.1617709439417760,
            3.1197924344039323,
            3.1197924344039314,
            3.1197924344039314,
        ];
        let lq_lam0 = [
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.1840686396557502,
            1.6527633458811182,
            6.0624645573901740,
            6.0624645574787560,
            6.0624645574787560,
        ];
        let lq_lam1 = [
            0.0,
            0.1440826808525652,
            0.2848388206506464,
            0.4199891999959157,
            0.7973445741951862,
            3.8763474799751347,
            2.6166075278309027,
            0.0,
            0.0,
            0.0,
        ];
        let lq_lam2 = [
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.1918902211537277,
            4.4453724246267360,
            4.1317372609637160,
            4.1317372608782830,
            4.1317372608782830,
        ];
        let lq_lam3 = [
            0.1485486498637492,
            0.1485486498637492,
            0.1485486498637492,
            0.2883496256734949,
            0.5470248844025938,
            2.4854448484169174,
            0.0,
            0.0,
            0.0,
            0.0,
        ];
        for (k, snap) in snaps_lq.iter().enumerate() {
            assert!((snap.loss - lq_loss[k]).abs() < 1e-6);
            assert!((snap.lambdas[0] - lq_lam0[k]).abs() < 1e-6);
            assert!((snap.lambdas[1] - lq_lam1[k]).abs() < 1e-6);
            assert!((snap.lambdas[2] - lq_lam2[k]).abs() < 1e-6);
            assert!((snap.lambdas[3] - lq_lam3[k]).abs() < 1e-6);
        }

        // --- L+Q+P (beta_multiplier = 1.6) ---
        let cfg_lqp = FeatureConfig::from_type_names(["linear", "quadratic", "product"], 0, 0);
        let raw_lqp = FeatureGenerator::generate(
            &[("bio1".to_string(), bio1), ("bio2".to_string(), bio2)],
            &cfg_lqp,
            &[],
        );
        let mut fs_lqp = FeaturedSpace::new(
            n,
            sample_idx,
            raw_lqp
                .into_iter()
                .map(|f| Arc::new(RwLock::new(f)))
                .collect(),
            None,
        )
        .unwrap();
        let params_lqp = SequentialParams {
            max_iter: 500,
            convergence_threshold: 0.0,
            beta_multiplier: 1.6,
            disable_convergence_test: true,
            ..SequentialParams::default()
        };
        let mut opt_lqp = Sequential::new(&mut fs_lqp, params_lqp).unwrap();
        let (_, snaps_lqp) = opt_lqp.fit_with_checkpoints(&checkpoints).unwrap();

        let lqp_loss = [
            4.5445471190472690,
            4.4864626474063850,
            4.4308592054085090,
            4.3268492682186140,
            4.1056844205583840,
            3.3687650148865110,
            3.3161976479591400,
            3.3156340906479533,
            3.3156340906479533,
            3.3156340906479533,
        ];
        let lqp_lam0 = [
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.2871495803078118,
            5.6095976837979840,
            5.3733744303312730,
            5.3733744303312730,
            5.3733744303312730,
        ];
        let lqp_lam2 = [
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            3.4527918072852968,
            3.6925604260961236,
            3.6925604260961236,
            3.6925604260961236,
        ];
        let lqp_lam4 = [
            0.1445946125260754,
            0.2859648790693891,
            0.4241384982541208,
            0.6910226500687243,
            1.3048083334902638,
            5.7652180937050250,
            0.0,
            0.0,
            0.0,
            0.0,
        ];
        for (k, snap) in snaps_lqp.iter().enumerate() {
            assert!((snap.loss - lqp_loss[k]).abs() < 1e-6);
            assert!((snap.lambdas[0] - lqp_lam0[k]).abs() < 1e-6);
            assert!(snap.lambdas[1].abs() < 1e-6);
            assert!((snap.lambdas[2] - lqp_lam2[k]).abs() < 1e-6);
            assert!(snap.lambdas[3].abs() < 1e-6);
            assert!((snap.lambdas[4] - lqp_lam4[k]).abs() < 1e-6);
        }
    }

    #[test]
    fn recording_observer_matches_noop_and_emits_telemetry() {
        let (bio1, bio2, n, sample_idx) = build_asym_fixture();
        let cfg = FeatureConfig::from_type_names(["linear", "quadratic", "product"], 0, 0);
        let raw1 = FeatureGenerator::generate(
            &[
                ("bio1".to_string(), bio1.clone()),
                ("bio2".to_string(), bio2.clone()),
            ],
            &cfg,
            &[],
        );
        let raw2 = FeatureGenerator::generate(
            &[("bio1".to_string(), bio1), ("bio2".to_string(), bio2)],
            &cfg,
            &[],
        );
        let mut fs_noop = FeaturedSpace::new(
            n,
            sample_idx.clone(),
            raw1.into_iter().map(|f| Arc::new(RwLock::new(f))).collect(),
            None,
        )
        .unwrap();
        let mut fs_rec = FeaturedSpace::new(
            n,
            sample_idx,
            raw2.into_iter().map(|f| Arc::new(RwLock::new(f))).collect(),
            None,
        )
        .unwrap();

        let params = SequentialParams {
            max_iter: 50,
            beta_multiplier: 1.6,
            disable_convergence_test: true,
            ..SequentialParams::default()
        };

        let mut opt1 = Sequential::new(&mut fs_noop, params).unwrap();
        let res_noop = opt1.fit().unwrap();

        let mut rec = RecordingObserver::new();
        let mut opt2 = Sequential::new(&mut fs_rec, params).unwrap();
        let (res_rec, _) = opt2.fit_with_observer(&mut rec, &[]).unwrap();

        assert_eq!(rec.frames.len(), 50);
        assert_eq!(res_noop.lambdas, res_rec.lambdas);
        assert_eq!(res_noop.loss, res_rec.loss);
        assert_eq!(res_noop.entropy, res_rec.entropy);
        // Iteration 11 (index 10, 0-based iteration_ == 10) is a ParallelSecant step!
        assert_eq!(rec.frames[10].update_kind, UpdateKind::ParallelSecant);
        assert_eq!(rec.frames[10].selected_feature_id, "batch:parallel_secant");
    }

    #[test]
    fn hybrid_sparse_binary_dense_lqpht_cat_syncs_feature_locks() {
        let (bio1, bio2, n, sample_idx) = build_asym_fixture();
        let soil: Vec<f64> = (0..n).map(|i| ((i % 5) + 1) as f64).collect();
        let cfg = FeatureConfig {
            linear: true,
            quadratic: true,
            product: true,
            threshold: true,
            hinge: true,
            n_thresholds: 6,
            n_hinges: 8,
            ..FeatureConfig::default()
        };
        let raw_feats = FeatureGenerator::generate(
            &[
                ("bio1".to_string(), bio1),
                ("bio2".to_string(), bio2),
                ("soil".to_string(), soil),
            ],
            &cfg,
            &[2],
        );
        let arcs: Vec<_> = raw_feats
            .into_iter()
            .map(|f| Arc::new(RwLock::new(f)))
            .collect();
        let mut fs = FeaturedSpace::new(n, sample_idx, arcs.clone(), None).unwrap();

        let mut opt = Sequential::new(&mut fs, SequentialParams::default()).unwrap();
        let res = opt.fit().unwrap();
        assert!(res.loss.is_finite());

        // Verify all shared Feature locks reflect final SoA lambdas & expectations
        for (j, arc) in arcs.iter().enumerate() {
            let guard = arc.read().unwrap();
            assert_eq!(guard.lambda(), res.lambdas[j]);
            assert!((guard.expectation() - fs.expectations_slice()[j]).abs() < 1e-15);
        }
    }
}
