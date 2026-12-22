//! Rust-only numerical kernel helpers on [`FeaturedSpace`] for downstream
//! gradient-based optimizers (`eval_loss_and_grad`, `centered_gram_subset`,
//! `hessian_vec_prod`, `log_likelihood_multinomial`).
//!
//! Zero changes to the R-facing API of `maxentrust`.

use crate::featured_space::{ColSupport, FeaturedSpace};

impl FeaturedSpace {
    /// Exact multinomial log-likelihood at the occurrence presences:
    /// `sum_{k in sample_indices} ln(density[k] / density_normalizer)`.
    pub fn log_likelihood_multinomial(&self) -> f64 {
        if self.density_normalizer <= 0.0 || !self.density_normalizer.is_finite() {
            return f64::NEG_INFINITY;
        }
        let log_dn = self.density_normalizer.ln();
        let mut ll = 0.0;
        for &idx in &self.sample_indices {
            if idx >= self.num_points {
                return f64::NEG_INFINITY;
            }
            let d = self.density[idx];
            if d <= 0.0 || !d.is_finite() {
                return f64::NEG_INFINITY;
            }
            ll += d.ln() - log_dn;
        }
        ll
    }

    /// Exact log-normalizer `linear_predictor_normalizer + ln(density_normalizer)`
    /// such that `exp(eta(x) - log_normalizer)` equals the calibrated raw Gibbs density.
    pub fn log_normalizer(&self) -> f64 {
        if self.density_normalizer > 0.0 && self.density_normalizer.is_finite() {
            self.linear_predictor_normalizer + self.density_normalizer.ln()
        } else {
            f64::NAN
        }
    }

    /// Update `lambdas`, refresh linear predictor + density + expectations for
    /// `active` (or all columns when `active.is_empty()`), write the smooth
    /// gradient `g[m] = E_q[f_j] - sample_expectation_j` into `grad_out`, and
    /// return `(smooth_loss, l1_reg)`.
    pub fn eval_loss_and_grad(
        &mut self,
        lambdas: &[f64],
        active: &[usize],
        grad_out: &mut [f64],
    ) -> Result<(f64, f64), String> {
        let nf = self.features.len();
        if lambdas.len() != nf {
            return Err(format!(
                "Expected {} lambdas, got {}",
                nf,
                lambdas.len()
            ));
        }
        self.set_lambdas(lambdas)?;
        self.set_linear_predictor()?;
        if active.is_empty() {
            if grad_out.len() != nf {
                return Err(format!(
                    "grad_out length ({}) must equal num_features ({})",
                    grad_out.len(),
                    nf
                ));
            }
            let all: Vec<usize> = (0..nf).collect();
            self.set_density_selective_fast(&all)?;
            for j in 0..nf {
                grad_out[j] = self.expectations[j] - self.sample_expectations[j];
            }
        } else {
            if grad_out.len() != active.len() {
                return Err(format!(
                    "grad_out length ({}) must equal active.len() ({})",
                    grad_out.len(),
                    active.len()
                ));
            }
            for &j in active {
                if j >= nf {
                    return Err(format!("Active column index {j} out of bounds ({nf})"));
                }
            }
            self.set_density_selective_fast(active)?;
            for (m, &j) in active.iter().enumerate() {
                grad_out[m] = self.expectations[j] - self.sample_expectations[j];
            }
        }
        Ok((self.get_loss_fast(), self.get_l1_reg_fast()))
    }

    /// Resolve a column `j` into a centered vector `f_{.,j} - mu_j` of length `N`.
    fn fill_centered_col(&self, j: usize, out: &mut [f64]) -> Result<(), String> {
        let n = self.num_points;
        let mu = self.expectations[j];
        if !self.feature_matrix.is_empty() {
            match &self.col_supports[j] {
                ColSupport::BinaryOnes(ones) => {
                    out.fill(-mu);
                    let one_val = 1.0 - mu;
                    for &idx in ones {
                        out[idx as usize] = one_val;
                    }
                }
                ColSupport::Sparse { idx, val } => {
                    out.fill(-mu);
                    for (&i, &v) in idx.iter().zip(val.iter()) {
                        out[i as usize] = v - mu;
                    }
                }
                ColSupport::Dense => {
                    let col = &self.feature_matrix[j * n..(j + 1) * n];
                    for (dst, &v) in out.iter_mut().zip(col.iter()) {
                        *dst = v - mu;
                    }
                }
            }
            return Ok(());
        }
        let guard = self.features[j]
            .read()
            .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
        for (i, dst) in out.iter_mut().enumerate().take(n) {
            *dst = guard.try_eval(i)? - mu;
        }
        Ok(())
    }

    /// Compute the pre-centered variance diagonal
    /// `diag_out[a] = sum_i q_i (f_{i, j_a} - mu_{j_a})^2` in `O(N * |A|)`
    /// using a single length-`N` scratch buffer (`8 * N` bytes).
    pub fn centered_variance_diag(
        &self,
        active: &[usize],
        diag_out: &mut [f64],
    ) -> Result<(), String> {
        let nf = self.features.len();
        let cols_owned: Vec<usize>;
        let cols: &[usize] = if active.is_empty() {
            cols_owned = (0..nf).collect();
            &cols_owned
        } else {
            active
        };
        if diag_out.len() != cols.len() {
            return Err(format!(
                "diag_out length ({}) must equal k ({})",
                diag_out.len(),
                cols.len()
            ));
        }
        if cols.is_empty() {
            return Ok(());
        }
        for &j in cols {
            if j >= nf {
                return Err(format!("Column index {j} out of bounds ({nf})"));
            }
        }
        if self.density_normalizer <= 0.0 || !self.density_normalizer.is_finite() {
            diag_out.fill(0.0);
            return Ok(());
        }
        let n = self.num_points;
        let inv_dn = 1.0 / self.density_normalizer;
        let mut col_buf = vec![0.0; n];
        for (a, &j) in cols.iter().enumerate() {
            self.fill_centered_col(j, &mut col_buf)?;
            let mut sum = 0.0;
            for (i, &c) in col_buf.iter().enumerate() {
                sum += (self.density[i] * inv_dn) * c * c;
            }
            diag_out[a] = sum;
        }
        Ok(())
    }

    /// Compute a single pre-centered covariance column between `pivot_col` and
    /// each `j` in `targets`: `cov_out[t] = sum_i q_i (f_{i, pivot} - mu_{pivot})(f_{i, j} - mu_j)`
    /// in `O(N * targets.len())` using only two length-`N` scratch buffers.
    pub fn centered_cov_column(
        &self,
        pivot_col: usize,
        targets: &[usize],
        cov_out: &mut [f64],
    ) -> Result<(), String> {
        let nf = self.features.len();
        if pivot_col >= nf {
            return Err(format!("Pivot column {pivot_col} out of bounds ({nf})"));
        }
        if cov_out.len() != targets.len() {
            return Err(format!(
                "cov_out length ({}) must equal targets.len() ({})",
                cov_out.len(),
                targets.len()
            ));
        }
        if targets.is_empty() {
            return Ok(());
        }
        for &j in targets {
            if j >= nf {
                return Err(format!("Target column {j} out of bounds ({nf})"));
            }
        }
        if self.density_normalizer <= 0.0 || !self.density_normalizer.is_finite() {
            cov_out.fill(0.0);
            return Ok(());
        }
        let n = self.num_points;
        let inv_dn = 1.0 / self.density_normalizer;
        let mut piv_buf = vec![0.0; n];
        self.fill_centered_col(pivot_col, &mut piv_buf)?;
        for (i, p) in piv_buf.iter_mut().enumerate() {
            *p *= self.density[i] * inv_dn;
        }
        let mut col_buf = vec![0.0; n];
        for (t, &j) in targets.iter().enumerate() {
            self.fill_centered_col(j, &mut col_buf)?;
            let mut sum = 0.0;
            for (&qp, &c) in piv_buf.iter().zip(col_buf.iter()) {
                sum += qp * c;
            }
            cov_out[t] = sum;
        }
        Ok(())
    }

    /// Compute the **pre-centered** weighted covariance matrix
    /// `H_{ab} = sum_i q_i (f_{i, j_a} - mu_{j_a})(f_{i, j_b} - mu_{j_b})`
    /// in column-major `k x k` layout (`k = active.len()`, or `J` if `active.is_empty()`).
    ///
    /// Centering before multiplying prevents catastrophic cancellation on
    /// near-constant features.
    pub fn centered_gram_subset(
        &self,
        active: &[usize],
        gram_out: &mut [f64],
    ) -> Result<(), String> {
        let nf = self.features.len();
        let cols_owned: Vec<usize>;
        let cols: &[usize] = if active.is_empty() {
            cols_owned = (0..nf).collect();
            &cols_owned
        } else {
            active
        };
        let k = cols.len();
        if gram_out.len() != k * k {
            return Err(format!(
                "gram_out length ({}) must equal k*k ({})",
                gram_out.len(),
                k * k
            ));
        }
        if k == 0 {
            return Ok(());
        }
        for &j in cols {
            if j >= nf {
                return Err(format!("Column index {j} out of bounds ({nf})"));
            }
        }
        if self.density_normalizer <= 0.0 || !self.density_normalizer.is_finite() {
            gram_out.fill(0.0);
            return Ok(());
        }

        let n = self.num_points;
        let inv_dn = 1.0 / self.density_normalizer;
        let mut q = vec![0.0; n];
        for (qi, &di) in q.iter_mut().zip(self.density.iter().take(n)) {
            *qi = di * inv_dn;
        }

        let mut centered = vec![0.0; n * k];
        for (a, &j) in cols.iter().enumerate() {
            self.fill_centered_col(j, &mut centered[a * n..(a + 1) * n])?;
        }

        for a in 0..k {
            let ca = &centered[a * n..(a + 1) * n];
            for b in a..k {
                let cb = &centered[b * n..(b + 1) * n];
                let mut sum = 0.0;
                for i in 0..n {
                    sum += q[i] * ca[i] * cb[i];
                }
                gram_out[b * k + a] = sum;
                gram_out[a * k + b] = sum;
            }
        }
        Ok(())
    }

    /// Matrix-free Hessian-vector product `out = H_{AA} * v` in `O(N * |A|)`:
    /// `u_i = sum_a (f_{i, j_a} - mu_{j_a}) v_a`, `u_bar = sum_i q_i u_i`,
    /// `out[a] = sum_i q_i (u_i - u_bar) (f_{i, j_a} - mu_{j_a})`.
    pub fn hessian_vec_prod(
        &self,
        active: &[usize],
        v: &[f64],
        out: &mut [f64],
    ) -> Result<(), String> {
        let nf = self.features.len();
        let cols_owned: Vec<usize>;
        let cols: &[usize] = if active.is_empty() {
            cols_owned = (0..nf).collect();
            &cols_owned
        } else {
            active
        };
        let k = cols.len();
        if v.len() != k || out.len() != k {
            return Err(format!(
                "v.len() ({}) and out.len() ({}) must equal k ({})",
                v.len(),
                out.len(),
                k
            ));
        }
        out.fill(0.0);
        if k == 0 || self.density_normalizer <= 0.0 || !self.density_normalizer.is_finite() {
            return Ok(());
        }
        for &j in cols {
            if j >= nf {
                return Err(format!("Column index {j} out of bounds ({nf})"));
            }
        }

        let n = self.num_points;
        let inv_dn = 1.0 / self.density_normalizer;
        let mut u = vec![0.0; n];
        let mut col_buf = vec![0.0; n];

        for (a, &j) in cols.iter().enumerate() {
            let va = v[a];
            if va == 0.0 {
                continue;
            }
            self.fill_centered_col(j, &mut col_buf)?;
            for i in 0..n {
                u[i] += va * col_buf[i];
            }
        }

        let mut u_bar = 0.0;
        for i in 0..n {
            u_bar += (self.density[i] * inv_dn) * u[i];
        }
        for ui in &mut u {
            *ui -= u_bar;
        }

        for (a, &j) in cols.iter().enumerate() {
            self.fill_centered_col(j, &mut col_buf)?;
            let mut acc = 0.0;
            for i in 0..n {
                acc += (self.density[i] * inv_dn) * u[i] * col_buf[i];
            }
            out[a] = acc;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, RwLock};

    use crate::feature::Feature;
    use crate::featured_space::FeaturedSpace;

    #[test]
    fn eval_loss_and_grad_matches_finite_differences() {
        let env1 = Arc::new(vec![0.1, 0.4, 0.9, 1.5, 2.2, 2.8, 3.1, 3.7]);
        let env2 = Arc::new(vec![2.0, 1.7, 1.2, 0.9, 0.4, 0.3, 0.2, 0.1]);
        let feats = vec![
            Arc::new(RwLock::new(Feature::new_linear(
                Arc::clone(&env1),
                "bio1",
                0.1,
                3.7,
            ))),
            Arc::new(RwLock::new(Feature::new_quadratic(
                Arc::clone(&env1),
                "bio1^2",
                0.1 * 0.1,
                3.7 * 3.7,
            ))),
            Arc::new(RwLock::new(Feature::new_linear(
                Arc::clone(&env2),
                "bio12",
                0.1,
                2.0,
            ))),
            Arc::new(RwLock::new(
                Feature::new_hinge(Arc::clone(&env1), "bio1_h", 1.0, 3.7, false).unwrap(),
            )),
        ];
        let mut fs = FeaturedSpace::new(8, vec![5, 6, 7], feats, None).unwrap();
        fs.set_sample_expectations(1.0, 0.001).unwrap();
        let nf = fs.num_features();
        let mut lam: Vec<f64> = (0..nf).map(|j| 0.05 * ((j as f64) - 1.5)).collect();
        let mut grad = vec![0.0; nf];
        fs.eval_loss_and_grad(&lam, &[], &mut grad).unwrap();

        let eps = 1e-6;
        for j in 0..nf {
            let orig = lam[j];
            lam[j] = orig + eps;
            let (lp, _) = fs.eval_loss_and_grad(&lam, &[], &mut vec![0.0; nf]).unwrap();
            lam[j] = orig - eps;
            let (lm, _) = fs.eval_loss_and_grad(&lam, &[], &mut vec![0.0; nf]).unwrap();
            lam[j] = orig;
            let fd = (lp - lm) / (2.0 * eps);
            assert!(
                (grad[j] - fd).abs() < 1e-7,
                "grad[{j}]={} fd={fd}",
                grad[j]
            );
        }
    }

    #[test]
    fn centered_gram_avoids_cancellation_and_matches_hvp() {
        let n = 12;
        let near_const = Arc::new(
            (0..n)
                .map(|i| 1.0e6 + 1.0e-7 * ((i % 3) as f64))
                .collect::<Vec<f64>>(),
        );
        let hinge_env = Arc::new((0..n).map(|i| i as f64 / (n as f64)).collect::<Vec<f64>>());
        let bin = Arc::new(
            (0..n)
                .map(|i| if i % 4 == 0 { 1.0 } else { 0.0 })
                .collect::<Vec<f64>>(),
        );
        let feats = vec![
            Arc::new(RwLock::new(Feature::new_linear(
                near_const,
                "c",
                1.0e6,
                1.0e6 + 2.0e-7,
            ))),
            Arc::new(RwLock::new(
                Feature::new_hinge(hinge_env, "h", 0.4, 1.0, false).unwrap(),
            )),
            Arc::new(RwLock::new(Feature::new_binary(bin, "b", 1.0))),
        ];

        let mut fs = FeaturedSpace::new(n, vec![8, 9, 10], feats, None).unwrap();
        fs.set_sample_expectations(1.0, 0.001).unwrap();
        let lam = vec![0.0, 0.3, -0.2];
        let mut g = vec![0.0; 3];
        fs.eval_loss_and_grad(&lam, &[], &mut g).unwrap();

        let mut gram = vec![0.0; 9];
        fs.centered_gram_subset(&[], &mut gram).unwrap();
        assert!(gram[0] > 0.0, "diagonal must stay strictly positive: {}", gram[0]);

        let mut diag = vec![0.0; 3];
        fs.centered_variance_diag(&[], &mut diag).unwrap();
        for a in 0..3 {
            assert!(
                (diag[a] - gram[a * 3 + a]).abs() < 1e-14,
                "diag[{a}]={} gram_diag={}",
                diag[a],
                gram[a * 3 + a]
            );
        }

        let v = vec![0.7, -1.1, 0.4];
        let mut hv = vec![0.0; 3];
        fs.hessian_vec_prod(&[], &v, &mut hv).unwrap();
        for a in 0..3 {
            let mut mat_v = 0.0;
            for b in 0..3 {
                mat_v += gram[b * 3 + a] * v[b];
            }
            assert!(
                (hv[a] - mat_v).abs() < 1e-13,
                "hv[{a}]={} mat_v={mat_v}",
                hv[a]
            );
        }

        let ln_z = fs.log_normalizer();
        let raw_sum: f64 = (0..n).map(|i| (fs.linear_predictor[i] - ln_z).exp()).sum();
        assert!((raw_sum - 1.0).abs() < 1e-12, "raw_sum={raw_sum}");
    }
}
