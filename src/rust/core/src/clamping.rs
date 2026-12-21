//! Environmental variable clamping (`Clamping` and `ClampResult`).
//!
//! Direct 1:1 port of `maxent::Clamping` in `maxentcpp/src/cpp/include/maxent/clamping.hpp`
//! (originally `density/Project.java` clamping logic in Java Maxent 3.4.4).

use crate::grid::GridFloatCore;

/// Result of clamping environmental variable grids to training `[min, max]` ranges.
#[derive(Debug, Clone)]
pub struct ClampResult {
    /// Clamped environmental variable grids (one per input grid).
    pub clamped_grids: Vec<GridFloatCore>,
    /// Per-cell total absolute clamping magnitude across all variables.
    pub clamp_grid: GridFloatCore,
}

/// Restrict environmental variable grids to observed training ranges and compute clamping deltas.
pub struct Clamping;

impl Clamping {
    /// Clamp environmental grids to specified `[var_mins[k], var_maxs[k]]` bounds.
    ///
    /// For each cell and each variable `k`, values below `var_mins[k]` are clamped to
    /// `var_mins[k]` and values above `var_maxs[k]` are clamped to `var_maxs[k]`.
    /// `clamp_grid` records the sum of absolute clamping deltas across all variables
    /// at each cell (or NODATA if any input grid has NODATA at that cell).
    pub fn clamp(
        env_grids: &[&GridFloatCore],
        var_mins: &[f64],
        var_maxs: &[f64],
    ) -> Result<ClampResult, String> {
        Self::validate_inputs(env_grids, var_mins, var_maxs)?;

        let n_vars = env_grids.len();
        let dim = env_grids[0].dimension;
        let nrows = dim.nrows;
        let ncols = dim.ncols;

        let mut clamped_grids = Vec::with_capacity(n_vars);
        for g in env_grids {
            clamped_grids.push(GridFloatCore::new(dim, g.name.clone(), -9999.0)?);
        }
        let mut clamp_grid = GridFloatCore::new(dim, "clamping", -9999.0)?;

        for r in 0..nrows {
            for c in 0..ncols {
                let idx = (r * ncols + c) as usize;
                let mut total_clamp = 0.0_f64;
                let mut any_nodata = false;

                for k in 0..n_vars {
                    if !env_grids[k].has_data(r, c) {
                        any_nodata = true;
                        clamped_grids[k].data[idx] = clamped_grids[k].nodata_value;
                        continue;
                    }

                    let val = env_grids[k].data[idx] as f64;
                    let clamped_val = if val < var_mins[k] {
                        total_clamp += var_mins[k] - val;
                        var_mins[k]
                    } else if val > var_maxs[k] {
                        total_clamp += val - var_maxs[k];
                        var_maxs[k]
                    } else {
                        val
                    };

                    clamped_grids[k].data[idx] = clamped_val as f32;
                }

                if any_nodata {
                    clamp_grid.data[idx] = clamp_grid.nodata_value;
                } else {
                    clamp_grid.data[idx] = total_clamp as f32;
                }
            }
        }

        Ok(ClampResult {
            clamped_grids,
            clamp_grid,
        })
    }

    /// Scan all valid cells across `env_grids` to determine observed `(var_mins, var_maxs)`.
    pub fn compute_ranges(
        env_grids: &[&GridFloatCore],
    ) -> Result<(Vec<f64>, Vec<f64>), String> {
        let n_vars = env_grids.len();
        let mut var_mins = vec![f64::INFINITY; n_vars];
        let mut var_maxs = vec![f64::NEG_INFINITY; n_vars];

        if env_grids.is_empty() {
            return Ok((var_mins, var_maxs));
        }

        let ref_dim = env_grids[0].dimension;
        for g in env_grids.iter().skip(1) {
            if g.dimension.nrows != ref_dim.nrows || g.dimension.ncols != ref_dim.ncols {
                return Err("compute_ranges: all env_grids must have the same dimensions".to_string());
            }
        }

        for r in 0..ref_dim.nrows {
            for c in 0..ref_dim.ncols {
                let idx = (r * ref_dim.ncols + c) as usize;
                for k in 0..n_vars {
                    if !env_grids[k].has_data(r, c) {
                        continue;
                    }
                    let v = env_grids[k].data[idx] as f64;
                    if v < var_mins[k] {
                        var_mins[k] = v;
                    }
                    if v > var_maxs[k] {
                        var_maxs[k] = v;
                    }
                }
            }
        }

        Ok((var_mins, var_maxs))
    }

    fn validate_inputs(
        env_grids: &[&GridFloatCore],
        var_mins: &[f64],
        var_maxs: &[f64],
    ) -> Result<(), String> {
        if env_grids.is_empty() {
            return Err("clamp: env_grids must not be empty".to_string());
        }
        if var_mins.len() != env_grids.len() {
            return Err("clamp: var_mins size mismatch".to_string());
        }
        if var_maxs.len() != env_grids.len() {
            return Err("clamp: var_maxs size mismatch".to_string());
        }
        let ref_dim = env_grids[0].dimension;
        for g in env_grids.iter().skip(1) {
            if g.dimension.nrows != ref_dim.nrows || g.dimension.ncols != ref_dim.ncols {
                return Err("clamp: all env_grids must have the same dimensions".to_string());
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
    fn clamp_and_compute_ranges_handle_bounds_and_nodata() {
        let dim = GridDim::new(2, 2, 0.0, 0.0, 1.0);
        let mut g0 = GridFloatCore::new(dim, "temp", -9999.0).unwrap();
        let mut g1 = GridFloatCore::new(dim, "precip", -9999.0).unwrap();

        // (0,0): in range -> clamp = 0
        g0.set_value(0, 0, 15.0).unwrap();
        g1.set_value(0, 0, 100.0).unwrap();
        // (0,1): temp below min by 5, precip above max by 30 -> clamp = 35
        g0.set_value(0, 1, -5.0).unwrap();
        g1.set_value(0, 1, 230.0).unwrap();
        // (1,0): temp above max by 10, precip in range -> clamp = 10
        g0.set_value(1, 0, 40.0).unwrap();
        g1.set_value(1, 0, 150.0).unwrap();
        // (1,1): g0 valid (-2 -> clamped to 0), g1 NODATA -> clamp_grid is NODATA
        g0.set_value(1, 1, -2.0).unwrap();

        let (mins, maxs) = Clamping::compute_ranges(&[&g0, &g1]).unwrap();
        assert_eq!(mins, vec![-5.0, 100.0]);
        assert_eq!(maxs, vec![40.0, 230.0]);

        let res = Clamping::clamp(&[&g0, &g1], &[0.0, 50.0], &[30.0, 200.0]).unwrap();
        assert_eq!(res.clamped_grids[0].get_value(0, 0).unwrap(), 15.0);
        assert_eq!(res.clamped_grids[0].get_value(0, 1).unwrap(), 0.0);
        assert_eq!(res.clamped_grids[1].get_value(0, 1).unwrap(), 200.0);
        assert_eq!(res.clamped_grids[0].get_value(1, 0).unwrap(), 30.0);
        assert_eq!(res.clamped_grids[0].get_value(1, 1).unwrap(), 0.0);
        assert!(!res.clamped_grids[1].has_data(1, 1));

        assert_eq!(res.clamp_grid.get_value(0, 0).unwrap(), 0.0);
        assert_eq!(res.clamp_grid.get_value(0, 1).unwrap(), 35.0);
        assert_eq!(res.clamp_grid.get_value(1, 0).unwrap(), 10.0);
        assert!(!res.clamp_grid.has_data(1, 1));
    }
}
