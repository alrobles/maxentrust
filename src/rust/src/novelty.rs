//! Multivariate Environmental Similarity Surface (`MESS`) and Most Dissimilar Variable (`MoD`).
//!
//! Direct 1:1 port of `maxent::Novelty` and `maxent::MessResult` in
//! `maxentcpp/src/cpp/include/maxent/novelty.hpp` (originally `density/tools/Novel.java`
//! in Java Maxent 3.4.4; Elith, Kearney & Phillips, 2010), plus a typed [`MessSummary`]
//! aggregate diagnostic for downstream programmatic and agentic workflows.

use crate::grid::GridFloatCore;

/// Output grids produced by MESS / MoD environmental novelty analysis.
#[derive(Debug, Clone)]
pub struct MessResult {
    /// Per-cell MESS similarity score (negative values indicate novel / extrapolative environments).
    pub mess_grid: GridFloatCore,
    /// Per-cell 1-based index of the Most Dissimilar Variable (`MoD`).
    pub mod_grid: GridFloatCore,
}

/// Typed summary statistics of a [`MessResult`] surface for programmatic / agentic inspection.
#[derive(Debug, Clone, PartialEq)]
pub struct MessSummary {
    /// Total cells in the raster (`nrows * ncols`).
    pub total_cells: usize,
    /// Number of valid (non-NODATA) evaluated cells.
    pub valid_cells: usize,
    /// Number of valid cells with `MESS < 0` (novel / non-analog extrapolation).
    pub novel_cells: usize,
    /// Fraction of valid cells that are novel (`novel_cells / valid_cells`, or `0.0` if empty).
    pub novel_fraction: f64,
    /// Minimum MESS score across valid cells (`NaN` if `valid_cells == 0`).
    pub min_mess: f64,
    /// Mean MESS score across valid cells (`NaN` if `valid_cells == 0`).
    pub mean_mess: f64,
    /// Maximum MESS score across valid cells (`NaN` if `valid_cells == 0`).
    pub max_mess: f64,
    /// Per-variable count of valid cells where variable `k` (`0`-based) is the Most Dissimilar Variable.
    pub mod_counts: Vec<usize>,
    /// Per-variable count of novel cells (`MESS < 0`) where variable `k` (`0`-based) is the `MoD`.
    pub novel_mod_counts: Vec<usize>,
}

impl MessResult {
    /// Summarize MESS distribution and Most Dissimilar Variable (`MoD`) frequencies across `n_vars`.
    pub fn summarize(&self, n_vars: usize) -> MessSummary {
        Novelty::summarize(self, n_vars)
    }
}

/// Multivariate Environmental Similarity Surface (`MESS`) and `MoD` calculator.
pub struct Novelty;

impl Novelty {
    /// Compute full-distribution MESS and 1-based MoD grids from environmental grids
    /// and reference (training) site observations using $O(\log N)$ sorted empirical CDF lookup.
    pub fn mess(
        env_grids: &[&GridFloatCore],
        reference_values: &[Vec<f64>],
        feature_names: &[String],
    ) -> Result<MessResult, String> {
        Self::validate_inputs(env_grids, reference_values, feature_names)?;

        let n_vars = env_grids.len();
        let dim = env_grids[0].dimension;
        let nrows = dim.nrows;
        let ncols = dim.ncols;

        let mut sorted_refs: Vec<Vec<f64>> = Vec::with_capacity(n_vars);
        for rv in reference_values {
            let mut clean: Vec<f64> = rv.iter().copied().filter(|v| !v.is_nan()).collect();
            clean.sort_by(f64::total_cmp);
            sorted_refs.push(clean);
        }

        let mut mess_grid = GridFloatCore::new(dim, "mess", -9999.0)?;
        let mut mod_grid = GridFloatCore::new(dim, "mod", -9999.0)?;

        for r in 0..nrows {
            for c in 0..ncols {
                let idx = (r * ncols + c) as usize;
                let mut has_nodata = false;
                for g in env_grids {
                    if !g.has_data(r, c) {
                        has_nodata = true;
                        break;
                    }
                }
                if has_nodata {
                    mess_grid.data[idx] = mess_grid.nodata_value;
                    mod_grid.data[idx] = mod_grid.nodata_value;
                    continue;
                }

                let mut min_sim = f64::INFINITY;
                let mut mod_var: i32 = 0;

                for k in 0..n_vars {
                    let val = env_grids[k].data[idx] as f64;
                    let sim = Self::compute_similarity(val, &sorted_refs[k]);
                    if sim < min_sim {
                        min_sim = sim;
                        mod_var = (k + 1) as i32; // 1-based variable index
                    }
                }

                mess_grid.data[idx] = min_sim as f32;
                mod_grid.data[idx] = mod_var as f32;
            }
        }

        Ok(MessResult {
            mess_grid,
            mod_grid,
        })
    }

    /// Compute simplified range-based MESS and 1-based MoD grids using only `[var_mins, var_maxs]`.
    pub fn mess_range(
        env_grids: &[&GridFloatCore],
        var_mins: &[f64],
        var_maxs: &[f64],
    ) -> Result<MessResult, String> {
        if var_mins.len() != env_grids.len() || var_maxs.len() != env_grids.len() {
            return Err("mess_range: var_mins/var_maxs size mismatch".to_string());
        }
        if env_grids.is_empty() {
            return Err("mess_range: env_grids must not be empty".to_string());
        }

        let n_vars = env_grids.len();
        let dim = env_grids[0].dimension;
        for g in env_grids.iter().skip(1) {
            if g.dimension.nrows != dim.nrows || g.dimension.ncols != dim.ncols {
                return Err("mess_range: all env_grids must have the same dimensions".to_string());
            }
        }

        let nrows = dim.nrows;
        let ncols = dim.ncols;
        let mut mess_grid = GridFloatCore::new(dim, "mess", -9999.0)?;
        let mut mod_grid = GridFloatCore::new(dim, "mod", -9999.0)?;

        for r in 0..nrows {
            for c in 0..ncols {
                let idx = (r * ncols + c) as usize;
                let mut has_nodata = false;
                for g in env_grids {
                    if !g.has_data(r, c) {
                        has_nodata = true;
                        break;
                    }
                }
                if has_nodata {
                    mess_grid.data[idx] = mess_grid.nodata_value;
                    mod_grid.data[idx] = mod_grid.nodata_value;
                    continue;
                }

                let mut min_sim = f64::INFINITY;
                let mut mod_var: i32 = 0;

                for k in 0..n_vars {
                    let val = env_grids[k].data[idx] as f64;
                    let range = var_maxs[k] - var_mins[k];
                    let sim = if range <= 0.0 {
                        if val == var_mins[k] { 100.0 } else { -100.0 }
                    } else if val < var_mins[k] {
                        100.0 * (val - var_mins[k]) / range
                    } else if val > var_maxs[k] {
                        100.0 * (var_maxs[k] - val) / range
                    } else {
                        let f = (val - var_mins[k]) / range;
                        100.0 * f.min(1.0 - f) * 2.0
                    };

                    if sim < min_sim {
                        min_sim = sim;
                        mod_var = (k + 1) as i32;
                    }
                }

                mess_grid.data[idx] = min_sim as f32;
                mod_grid.data[idx] = mod_var as f32;
            }
        }

        Ok(MessResult {
            mess_grid,
            mod_grid,
        })
    }

    /// Compute a typed [`MessSummary`] over a [`MessResult`].
    pub fn summarize(result: &MessResult, n_vars: usize) -> MessSummary {
        let total_cells = result.mess_grid.size();
        let nrows = result.mess_grid.nrows();
        let ncols = result.mess_grid.ncols();

        let mut valid_cells = 0usize;
        let mut novel_cells = 0usize;
        let mut min_mess = f64::INFINITY;
        let mut max_mess = f64::NEG_INFINITY;
        let mut sum_mess = 0.0_f64;
        let mut mod_counts = vec![0usize; n_vars];
        let mut novel_mod_counts = vec![0usize; n_vars];

        for r in 0..nrows {
            for c in 0..ncols {
                if !result.mess_grid.has_data(r, c) {
                    continue;
                }
                let idx = (r * ncols + c) as usize;
                let m = result.mess_grid.data[idx] as f64;
                let mod_1based = result.mod_grid.data[idx].round() as isize;

                valid_cells += 1;
                sum_mess += m;
                if m < min_mess {
                    min_mess = m;
                }
                if m > max_mess {
                    max_mess = m;
                }
                let is_novel = m < 0.0;
                if is_novel {
                    novel_cells += 1;
                }
                if mod_1based >= 1 && (mod_1based as usize) <= n_vars {
                    let k = (mod_1based as usize) - 1;
                    mod_counts[k] += 1;
                    if is_novel {
                        novel_mod_counts[k] += 1;
                    }
                }
            }
        }

        if valid_cells == 0 {
            MessSummary {
                total_cells,
                valid_cells: 0,
                novel_cells: 0,
                novel_fraction: 0.0,
                min_mess: f64::NAN,
                mean_mess: f64::NAN,
                max_mess: f64::NAN,
                mod_counts,
                novel_mod_counts,
            }
        } else {
            MessSummary {
                total_cells,
                valid_cells,
                novel_cells,
                novel_fraction: (novel_cells as f64) / (valid_cells as f64),
                min_mess,
                mean_mess: sum_mess / (valid_cells as f64),
                max_mess,
                mod_counts,
                novel_mod_counts,
            }
        }
    }

    /// Compute univariate MESS similarity at `val` given ascending `sorted_ref` values.
    #[inline]
    pub fn compute_similarity(val: f64, sorted_ref: &[f64]) -> f64 {
        let n = sorted_ref.len();
        if n == 0 {
            return 0.0;
        }

        let ref_min = sorted_ref[0];
        let ref_max = sorted_ref[n - 1];
        let range = ref_max - ref_min;

        if range <= 0.0 {
            return if val == ref_min { 100.0 } else { -100.0 };
        }
        if val < ref_min {
            return 100.0 * (val - ref_min) / range;
        }
        if val > ref_max {
            return 100.0 * (ref_max - val) / range;
        }

        // Exact `std::upper_bound`: count of reference values <= val in O(log n)
        let count_le = sorted_ref.partition_point(|&x| x <= val);
        let f = 100.0 * (count_le as f64) / (n as f64);
        f.min(100.0 - f) * 2.0
    }

    fn validate_inputs(
        env_grids: &[&GridFloatCore],
        reference_values: &[Vec<f64>],
        feature_names: &[String],
    ) -> Result<(), String> {
        if env_grids.is_empty() {
            return Err("mess: env_grids must not be empty".to_string());
        }
        if reference_values.len() != env_grids.len() {
            return Err("mess: reference_values must have same size as env_grids".to_string());
        }
        if feature_names.len() != env_grids.len() {
            return Err("mess: feature_names must have same size as env_grids".to_string());
        }
        let ref_dim = env_grids[0].dimension;
        for g in env_grids.iter().skip(1) {
            if g.dimension.nrows != ref_dim.nrows || g.dimension.ncols != ref_dim.ncols {
                return Err("mess: all env_grids must have the same dimensions".to_string());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::GridDim;

    #[test]
    fn mess_empirical_cdf_mod_and_summary() {
        let dim = GridDim::new(2, 2, 0.0, 0.0, 1.0);
        let mut g0 = GridFloatCore::new(dim, "bio1", -9999.0).unwrap();
        let mut g1 = GridFloatCore::new(dim, "bio12", -9999.0).unwrap();

        // Reference values: bio1 in [0, 10], bio12 in [100, 200]
        let refs = vec![
            vec![0.0, 2.5, 5.0, 7.5, 10.0],
            vec![100.0, 125.0, 150.0, 175.0, 200.0],
        ];
        let names = vec!["bio1".to_string(), "bio12".to_string()];

        // (0,0): interior median (5.0, 150.0) -> count_le = 3/5 -> f = 60 -> sim = 80
        g0.set_value(0, 0, 5.0).unwrap();
        g1.set_value(0, 0, 150.0).unwrap();
        // (0,1): bio1 extrapolated below (-5.0 -> -50), bio12 interior -> MoD = 1
        g0.set_value(0, 1, -5.0).unwrap();
        g1.set_value(0, 1, 150.0).unwrap();
        // (1,0): bio1 interior, bio12 extrapolated above (300.0 -> -100) -> MoD = 2
        g0.set_value(1, 0, 5.0).unwrap();
        g1.set_value(1, 0, 300.0).unwrap();
        // (1,1): NODATA on g1

        g0.set_value(1, 1, 5.0).unwrap();

        let res = Novelty::mess(&[&g0, &g1], &refs, &names).unwrap();
        assert!((res.mess_grid.get_value(0, 0).unwrap() - 80.0).abs() < 1e-5);
        assert_eq!(res.mod_grid.get_value(0, 0).unwrap(), 1.0);

        assert!((res.mess_grid.get_value(0, 1).unwrap() - (-50.0)).abs() < 1e-5);
        assert_eq!(res.mod_grid.get_value(0, 1).unwrap(), 1.0);

        assert!((res.mess_grid.get_value(1, 0).unwrap() - (-100.0)).abs() < 1e-5);
        assert_eq!(res.mod_grid.get_value(1, 0).unwrap(), 2.0);

        assert!(!res.mess_grid.has_data(1, 1));
        assert!(!res.mod_grid.has_data(1, 1));

        let summary = res.summarize(2);
        assert_eq!(summary.total_cells, 4);
        assert_eq!(summary.valid_cells, 3);
        assert_eq!(summary.novel_cells, 2);
        assert!((summary.novel_fraction - (2.0 / 3.0)).abs() < 1e-12);
        assert!((summary.min_mess - (-100.0)).abs() < 1e-5);
        assert!((summary.max_mess - 80.0).abs() < 1e-5);
        assert_eq!(summary.mod_counts, vec![2, 1]);
        assert_eq!(summary.novel_mod_counts, vec![1, 1]);
    }
}
