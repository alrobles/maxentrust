//! Variable importance diagnostics: lambda-based percent contribution and
//! AUC-drop permutation importance.
//!
//! Direct 1:1 port of `maxent::VariableImportance` in
//! `maxentcpp/src/cpp/include/maxent/variable_importance.hpp` (originally
//! `density/tools/PermutationImportance.java` and `Stats.auc()` in Java Maxent 3.4.4).

#[cfg(feature = "terrio-fs")]
use terrio::{FloatReadOptions, Window};

use crate::feature::FeatureKind;
use crate::featured_space::FeaturedSpace;
use crate::grid::GridFloatCore;
#[cfg(feature = "terrio-fs")]
use crate::spatial::{LayerBacking, RasterStack};

/// Single-variable importance entry (`percent_contribution` or `permutation_importance`).
#[derive(Debug, Clone, PartialEq)]
pub struct ImportanceRow {
    /// Environmental variable name.
    pub name: String,
    /// Normalized importance percentage in `[0.0, 100.0]` (summing to `100.0`, or `0.0` if total is `0.0`).
    pub value: f64,
}

/// Self-contained 32-bit Mersenne Twister (`MT19937`) deterministic PRNG.
///
/// Matches standard `std::mt19937` state transitions so permutation importance
/// is 100% reproducible across platforms without pulling external RNG crates.
struct Mt19937 {
    mt: [u32; 624],
    index: usize,
}

impl Mt19937 {
    fn new(seed: u32) -> Self {
        let mut mt = [0u32; 624];
        mt[0] = seed;
        for i in 1..624 {
            let prev = mt[i - 1];
            mt[i] = 1812433253u32
                .wrapping_mul(prev ^ (prev >> 30))
                .wrapping_add(i as u32);
        }
        Self { mt, index: 624 }
    }

    fn twist(&mut self) {
        const MAG01: [u32; 2] = [0, 0x9908_b0df];
        for i in 0..624 {
            let y = (self.mt[i] & 0x8000_0000) | (self.mt[(i + 1) % 624] & 0x7fff_ffff);
            self.mt[i] = self.mt[(i + 397) % 624] ^ (y >> 1) ^ MAG01[(y & 1) as usize];
        }
        self.index = 0;
    }

    #[inline]
    fn next_u32(&mut self) -> u32 {
        if self.index >= 624 {
            self.twist();
        }
        let mut y = self.mt[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^= y >> 18;
        y
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        ((self.next_u32() as u64) << 32) | (self.next_u32() as u64)
    }

    /// Unbiased uniform integer in `[0, bound)` via rejection sampling.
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

    /// Deterministic Fisher–Yates shuffle.
    fn shuffle<T>(&mut self, slice: &mut [T]) {
        for i in (1..slice.len()).rev() {
            let j = self.gen_index(i + 1);
            slice.swap(i, j);
        }
    }
}

/// Compute Wilcoxon–Mann–Whitney ROC AUC from presence and absence prediction scores.
///
/// Direct 1:1 port of `ModelEvaluation::auc` (`Stats.auc()` in Java Maxent 3.4.4):
/// returns `0.5` when either vector is empty, and weights tied presence/absence pairs by `0.5`.
pub fn mann_whitney_auc(presence: &[f64], absence: &[f64]) -> f64 {
    if presence.is_empty() || absence.is_empty() {
        return 0.5;
    }

    let mut pres = presence.to_vec();
    let mut abs = absence.to_vec();
    pres.sort_by(f64::total_cmp);
    abs.sort_by(f64::total_cmp);

    let tp = pres.len();
    let tn = abs.len();

    let mut auc_sum: i128 = 0;
    let mut j = 0usize;
    let mut i = 0usize;

    while i < tp {
        while j < tn && abs[j] < pres[i] {
            j += 1;
        }

        let less = j;
        let mut icnt = 1usize;
        let mut jcnt = 0usize;

        while j < tn && abs[j] == pres[i] {
            j += 1;
            jcnt += 1;
        }

        while i + 1 < tp && pres[i + 1] == pres[i] {
            i += 1;
            icnt += 1;
        }

        auc_sum += ((2 * less + jcnt) as i128) * (icnt as i128);
        i += 1;
    }

    (auc_sum as f64) / (2.0 * (tp as f64) * (tn as f64))
}

/// Compute lambda-magnitude percent contribution for each base environmental variable.
///
/// Mirrors `VariableImportance::percent_contribution` in `variable_importance.hpp`:
/// sums `|lambda_j|` per source variable (splitting `Product` features 50/50 across
/// `var_index` and `var_index2` when both are in bounds) and normalizes to sum to `100.0`
/// (or `0.0` when all active lambdas are `0.0`).
pub fn percent_contribution(
    model: &FeaturedSpace,
    feature_names: &[String],
) -> Result<Vec<ImportanceRow>, String> {
    let n_vars = feature_names.len();
    let mut contrib = vec![0.0f64; n_vars];

    for arc in model.features() {
        let f = arc
            .read()
            .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
        let abs_lambda = f.lambda().abs();
        let Some(vidx) = f.var_index() else {
            continue;
        };
        if vidx >= n_vars {
            continue;
        }

        if matches!(f.kind, FeatureKind::Product { .. }) {
            if let Some(vidx2) = f.var_index2()
                && vidx2 < n_vars
            {
                contrib[vidx] += abs_lambda / 2.0;
                contrib[vidx2] += abs_lambda / 2.0;
            } else {
                contrib[vidx] += abs_lambda;
            }
        } else {
            contrib[vidx] += abs_lambda;
        }
    }

    let total: f64 = contrib.iter().sum();
    let results = feature_names
        .iter()
        .enumerate()
        .map(|(k, nm)| ImportanceRow {
            name: nm.clone(),
            value: if total > 0.0 {
                100.0 * contrib[k] / total
            } else {
                0.0
            },
        })
        .collect();

    Ok(results)
}

/// Compute permutation importance directly from column-major `(n_samples x n_vars)`
/// presence and absence covariate matrices using Java Maxent raw predictions.
pub fn permutation_importance_from_matrices(
    model: &FeaturedSpace,
    feature_names: &[String],
    pres_col_major: &[f64],
    n_pres: usize,
    abs_col_major: &[f64],
    n_abs: usize,
    seed: u32,
) -> Result<Vec<ImportanceRow>, String> {
    let n_vars = feature_names.len();
    if n_vars == 0 {
        return Err("permutation_importance: env_grids must not be empty".to_string());
    }
    if pres_col_major.len() != n_pres * n_vars {
        return Err("permutation_importance: presence matrix dimension mismatch".to_string());
    }
    if abs_col_major.len() != n_abs * n_vars {
        return Err("permutation_importance: absence matrix dimension mismatch".to_string());
    }

    let n_env = model.num_env_variables()?;
    if n_env > 0 && n_vars != n_env {
        return Err(format!(
            "permutation_importance: number of env_grids ({n_vars}) must equal number of environmental variables ({n_env})"
        ));
    }

    let pres_scores = model.predict_raw_java_env_matrix_col_major(pres_col_major, n_pres, n_vars)?;
    let abs_scores = model.predict_raw_java_env_matrix_col_major(abs_col_major, n_abs, n_vars)?;
    let baseline_auc = mann_whitney_auc(&pres_scores, &abs_scores);

    let mut raw_importance = vec![0.0f64; n_vars];
    let mut rng = Mt19937::new(seed);

    let mut perm_pres = pres_col_major.to_vec();
    let mut perm_abs = abs_col_major.to_vec();

    for (k, raw_imp_k) in raw_importance.iter_mut().enumerate() {
        let p_range = (k * n_pres)..((k + 1) * n_pres);
        let a_range = (k * n_abs)..((k + 1) * n_abs);

        rng.shuffle(&mut perm_pres[p_range.clone()]);
        rng.shuffle(&mut perm_abs[a_range.clone()]);

        let perm_pres_scores =
            model.predict_raw_java_env_matrix_col_major(&perm_pres, n_pres, n_vars)?;
        let perm_abs_scores =
            model.predict_raw_java_env_matrix_col_major(&perm_abs, n_abs, n_vars)?;
        let perm_auc = mann_whitney_auc(&perm_pres_scores, &perm_abs_scores);

        *raw_imp_k = (baseline_auc - perm_auc).max(0.0);

        // Restore unpermuted column k before moving to variable k + 1.
        perm_pres[p_range.clone()].copy_from_slice(&pres_col_major[p_range]);
        perm_abs[a_range.clone()].copy_from_slice(&abs_col_major[a_range]);
    }

    let total: f64 = raw_importance.iter().sum();
    let results = feature_names
        .iter()
        .enumerate()
        .map(|(k, nm)| ImportanceRow {
            name: nm.clone(),
            value: if total > 0.0 {
                100.0 * raw_importance[k] / total
            } else {
                0.0
            },
        })
        .collect();

    Ok(results)
}

fn extract_env_col_major_from_grids(
    env_grids: &[&GridFloatCore],
    rows: &[i32],
    cols: &[i32],
) -> Result<Vec<f64>, String> {
    let n = rows.len();
    let n_vars = env_grids.len();
    let mut out = vec![0.0f64; n * n_vars];
    for (k, grid) in env_grids.iter().enumerate() {
        let col_slice = &mut out[k * n..(k + 1) * n];
        for i in 0..n {
            let r = rows[i];
            let c = cols[i];
            if grid.has_data(r, c) {
                col_slice[i] = grid.get_value(r, c)? as f64;
            }
        }
    }
    Ok(out)
}

#[cfg(feature = "terrio-fs")]
fn extract_env_col_major_from_raster(
    stack: &RasterStack,
    rows: &[i32],
    cols: &[i32],
) -> Result<Vec<f64>, String> {
    let n = rows.len();
    let n_vars = stack.nlyr();
    let mut out = vec![0.0f64; n * n_vars];
    if n == 0 {
        return Ok(out);
    }

    let s_rows = stack.rows;
    let s_cols = stack.cols;

    for (k, layer) in stack.layers.iter().enumerate() {
        let col_slice = &mut out[k * n..(k + 1) * n];
        match layer {
            LayerBacking::Memory {
                dataset,
                band_1based,
                name,
            } => {
                let opts = FloatReadOptions {
                    bands: vec![*band_1based],
                    overview: None,
                    unscale: true,
                };
                for i in 0..n {
                    let r = rows[i];
                    let c = cols[i];
                    if r >= 0 && (r as usize) < s_rows && c >= 0 && (c as usize) < s_cols {
                        let win = Window::new(c as usize, r as usize, 1, 1);
                        let px = dataset
                            .read_window_f64(win, &opts)
                            .map_err(|e| format!("Memory pixel read failed on '{name}': {e}"))?;
                        if let Some(&v) = px.first()
                            && v.is_finite()
                        {
                            col_slice[i] = v;
                        }
                    }
                }
            }
            LayerBacking::Lazy {
                path, band_1based, ..
            } => {
                let mut lazy = terrio::open_raster_lazy_or_whole(path)
                    .map_err(|e| format!("Failed opening '{path}': {e}"))?
                    .into_lazy();
                let opts = FloatReadOptions {
                    bands: vec![*band_1based],
                    overview: None,
                    unscale: true,
                };
                for i in 0..n {
                    let r = rows[i];
                    let c = cols[i];
                    if r >= 0 && (r as usize) < s_rows && c >= 0 && (c as usize) < s_cols {
                        let win = Window::new(c as usize, r as usize, 1, 1);
                        let px = lazy
                            .read_window_f64(win, &opts)
                            .map_err(|e| format!("Pixel read failed on '{path}': {e}"))?;
                        if let Some(&v) = px.first()
                            && v.is_finite()
                        {
                            col_slice[i] = v;
                        }
                    }
                }
            }
        }
    }
    Ok(out)
}

/// Compute permutation importance across a slice of [`GridFloatCore`] grids at 0-based `(row, col)` locations.
#[allow(clippy::too_many_arguments)]
pub fn permutation_importance(
    model: &FeaturedSpace,
    env_grids: &[&GridFloatCore],
    feature_names: &[String],
    presence_rows: &[i32],
    presence_cols: &[i32],
    absence_rows: &[i32],
    absence_cols: &[i32],
    seed: u32,
) -> Result<Vec<ImportanceRow>, String> {
    if env_grids.is_empty() {
        return Err("permutation_importance: env_grids must not be empty".to_string());
    }
    if env_grids.len() != feature_names.len() {
        return Err(
            "permutation_importance: env_grids and feature_names size mismatch".to_string(),
        );
    }
    if presence_rows.len() != presence_cols.len() {
        return Err("permutation_importance: presence rows/cols size mismatch".to_string());
    }
    if absence_rows.len() != absence_cols.len() {
        return Err("permutation_importance: absence rows/cols size mismatch".to_string());
    }

    let pres_mat = extract_env_col_major_from_grids(env_grids, presence_rows, presence_cols)?;
    let abs_mat = extract_env_col_major_from_grids(env_grids, absence_rows, absence_cols)?;

    permutation_importance_from_matrices(
        model,
        feature_names,
        &pres_mat,
        presence_rows.len(),
        &abs_mat,
        absence_rows.len(),
        seed,
    )
}

/// Compute permutation importance across a [`RasterStack`] (`MaxentRaster`) at 0-based `(row, col)` locations.
#[cfg(feature = "terrio-fs")]
#[allow(clippy::too_many_arguments)]
pub fn permutation_importance_raster(
    model: &FeaturedSpace,
    stack: &RasterStack,
    feature_names: &[String],
    presence_rows: &[i32],
    presence_cols: &[i32],
    absence_rows: &[i32],
    absence_cols: &[i32],
    seed: u32,
) -> Result<Vec<ImportanceRow>, String> {
    if stack.nlyr() == 0 {
        return Err("permutation_importance: env_grids must not be empty".to_string());
    }
    if stack.nlyr() != feature_names.len() {
        return Err(
            "permutation_importance: env_grids and feature_names size mismatch".to_string(),
        );
    }
    if presence_rows.len() != presence_cols.len() {
        return Err("permutation_importance: presence rows/cols size mismatch".to_string());
    }
    if absence_rows.len() != absence_cols.len() {
        return Err("permutation_importance: absence rows/cols size mismatch".to_string());
    }

    let pres_mat = extract_env_col_major_from_raster(stack, presence_rows, presence_cols)?;
    let abs_mat = extract_env_col_major_from_raster(stack, absence_rows, absence_cols)?;

    permutation_importance_from_matrices(
        model,
        feature_names,
        &pres_mat,
        presence_rows.len(),
        &abs_mat,
        absence_rows.len(),
        seed,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, RwLock};

    use crate::feature::{Feature, FeatureConfig, FeatureGenerator};
    use crate::grid::GridDim;
    use crate::sequential::{Sequential, SequentialParams};

    #[test]
    fn mann_whitney_auc_handles_ties_and_extremes() {
        assert!((mann_whitney_auc(&[], &[0.1, 0.2]) - 0.5).abs() < 1e-12);
        assert!((mann_whitney_auc(&[0.8, 0.9], &[0.1, 0.2]) - 1.0).abs() < 1e-12);
        assert!((mann_whitney_auc(&[0.1, 0.2], &[0.8, 0.9]) - 0.0).abs() < 1e-12);
        assert!((mann_whitney_auc(&[0.5, 0.5], &[0.5, 0.5]) - 0.5).abs() < 1e-12);
        // Presences [0.5, 0.9] vs Absences [0.1, 0.5]:
        // 0.5 vs [0.1, 0.5] -> 1.5; 0.9 vs [0.1, 0.5] -> 2.0 => 3.5 / 4 = 0.875
        assert!((mann_whitney_auc(&[0.5, 0.9], &[0.1, 0.5]) - 0.875).abs() < 1e-12);
    }

    #[test]
    fn percent_contribution_splits_product_features_and_handles_zero_total() {
        let v0 = Arc::new(vec![0.0, 0.5, 1.0]);
        let v1 = Arc::new(vec![1.0, 0.5, 0.0]);

        let mut f_lin0 = Feature::new_linear(Arc::clone(&v0), "bio1_linear", 0.0, 1.0);
        f_lin0.set_var_index(Some(0));
        f_lin0.set_lambda(0.0);

        let mut f_prod =
            Feature::new_product(Arc::clone(&v0), Arc::clone(&v1), "bio1_x_bio12", 0.0, 1.0, 0.0, 1.0)
                .unwrap();
        f_prod.set_var_index(Some(0));
        f_prod.set_var_index2(Some(1));
        f_prod.set_lambda(0.0);

        let f0_arc = Arc::new(RwLock::new(f_lin0));
        let fp_arc = Arc::new(RwLock::new(f_prod));
        let fs = FeaturedSpace::new(
            3,
            vec![1, 2],
            vec![Arc::clone(&f0_arc), Arc::clone(&fp_arc)],
            None,
        )
        .unwrap();

        let names = vec!["bio1".to_string(), "bio12".to_string()];
        // Zero total lambdas -> all 0.0
        let zero_res = percent_contribution(&fs, &names).unwrap();
        assert_eq!(zero_res[0].value, 0.0);
        assert_eq!(zero_res[1].value, 0.0);

        // Set bio1_linear = 2.0, bio1_x_bio12 = -4.0 -> bio1 gets 2 + 2 = 4 (66.666%), bio12 gets 2 (33.333%)
        f0_arc.write().unwrap().set_lambda(2.0);
        fp_arc.write().unwrap().set_lambda(-4.0);
        let res = percent_contribution(&fs, &names).unwrap();
        assert!((res[0].value - (400.0 / 6.0)).abs() < 1e-12);
        assert!((res[1].value - (200.0 / 6.0)).abs() < 1e-12);
        assert!((res[0].value + res[1].value - 100.0).abs() < 1e-12);
    }

    #[test]
    fn permutation_importance_identifies_informative_variable_and_is_deterministic() {
        let dim = GridDim::new(8, 8, 0.0, 0.0, 1.0);
        let mut g0 = GridFloatCore::new(dim, "env0", -9999.0).unwrap();
        let mut g1 = GridFloatCore::new(dim, "env1", -9999.0).unwrap();
        let mut g2 = GridFloatCore::new(dim, "env2", -9999.0).unwrap();
        let mut g3 = GridFloatCore::new(dim, "flat", -9999.0).unwrap();

        let mut vals0 = Vec::with_capacity(64);
        let mut vals1 = Vec::with_capacity(64);
        let mut vals2 = Vec::with_capacity(64);
        let mut vals3 = Vec::with_capacity(64);
        let mut sample_idx = Vec::new();
        let mut pres_r = Vec::new();
        let mut pres_c = Vec::new();
        let mut abs_r = Vec::new();
        let mut abs_c = Vec::new();

        for r in 0..8 {
            for c in 0..8 {
                let v0 = (r as f64) / 7.0;
                let v1 = (c as f64) / 7.0;
                // Weakly-varying 3rd variable orthogonal to r & c
                let v2 = (((r * 3 + c * 5) % 8) as f64) / 7.0;
                g0.set_value(r, c, v0 as f32).unwrap();
                g1.set_value(r, c, v1 as f32).unwrap();
                g2.set_value(r, c, v2 as f32).unwrap();
                g3.set_value(r, c, 0.5).unwrap();
                let flat_idx = (r * 8 + c) as usize;
                vals0.push(v0);
                vals1.push(v1);
                vals2.push(v2);
                vals3.push(0.5);

                // Dominant gradient on env0, moderate on env1, tiny on env2, zero on flat
                if 3.0 * v0 + 1.5 * v1 + 0.3 * v2 >= 3.1 {
                    sample_idx.push(flat_idx);
                    pres_r.push(r);
                    pres_c.push(c);
                } else {
                    abs_r.push(r);
                    abs_c.push(c);
                }
            }
        }

        let cfg = FeatureConfig::from_type_names(["linear"], 0, 0);
        let feats = FeatureGenerator::generate_shared(
            &[
                ("env0".to_string(), Arc::new(vals0.clone())),
                ("env1".to_string(), Arc::new(vals1.clone())),
                ("env2".to_string(), Arc::new(vals2.clone())),
                ("flat".to_string(), Arc::new(vals3.clone())),
            ],
            &cfg,
            &[],
        )
        .into_iter()
        .map(|f| Arc::new(RwLock::new(f)))
        .collect();

        let mut fs = FeaturedSpace::new(64, sample_idx, feats, None).unwrap();
        {
            let mut opt = Sequential::new(
                &mut fs,
                SequentialParams {
                    max_iter: 200,
                    convergence_threshold: 1e-5,
                    beta_multiplier: 0.25,
                    ..SequentialParams::default()
                },
            )
            .unwrap();
            opt.fit().unwrap();
        }

        let names = vec![
            "env0".to_string(),
            "env1".to_string(),
            "env2".to_string(),
            "flat".to_string(),
        ];

        let imp1 = permutation_importance(
            &fs,
            &[&g0, &g1, &g2, &g3],
            &names,
            &pres_r,
            &pres_c,
            &abs_r,
            &abs_c,
            42,
        )
        .unwrap();
        let imp2 = permutation_importance(
            &fs,
            &[&g0, &g1, &g2, &g3],
            &names,
            &pres_r,
            &pres_c,
            &abs_r,
            &abs_c,
            42,
        )
        .unwrap();
        assert_eq!(imp1, imp2);
        let sum_imp: f64 = imp1.iter().map(|r| r.value).sum();
        assert!((sum_imp - 100.0).abs() < 1e-9);
        // Dominant env0 > minor env2, informative env0 + env1 dominate, and flat == 0
        assert!(imp1[0].value > imp1[2].value);
        assert!(imp1[1].value > imp1[2].value);
        assert!(imp1[3].value.abs() < 1e-12);

        #[cfg(feature = "terrio-fs")]
        {
            // RasterStack parity
            let stack = RasterStack::from_layers_row_major(
                8,
                8,
                0.0,
                0.0,
                1.0,
                1.0,
                -9999.0,
                "EPSG:4326",
                names.clone(),
                vec![vals0, vals1, vals2, vals3],
            )
            .unwrap();
            let imp_rast = permutation_importance_raster(
                &fs,
                &stack,
                &names,
                &pres_r,
                &pres_c,
                &abs_r,
                &abs_c,
                42,
            )
            .unwrap();
            for k in 0..4 {
                assert!((imp_rast[k].value - imp1[k].value).abs() < 1e-9);
            }
        }
    }
}
