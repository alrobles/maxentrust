//! Marginal response-curve generation across environmental variable ranges.
//!
//! Direct 1:1 port of `maxent::ResponseCurve` in
//! `maxentcpp/src/cpp/include/maxent/response_curve.hpp` (originally
//! `density/ResponsePlot.java` in Java Maxent 3.4.4).

use crate::featured_space::FeaturedSpace;
use crate::grid::GridFloatCore;
#[cfg(feature = "terrio-fs")]
use crate::provider::DEFAULT_TERRIO_STRIP_ROWS;
#[cfg(feature = "terrio-fs")]
use crate::spatial::RasterStack;

/// Marginal response-curve evaluation series across `n_steps` increments of one variable.
#[derive(Debug, Clone, PartialEq)]
pub struct ResponseCurveSeries {
    /// Target variable values from `var_min` to `var_max` (`length == n_steps`).
    pub values: Vec<f64>,
    /// Model cloglog predictions at each target variable value (`length == n_steps`).
    pub predictions: Vec<f64>,
}

fn validate_grid_inputs(
    model: &FeaturedSpace,
    n_grids: usize,
    feature_names: &[String],
    var_index: usize,
    n_steps: usize,
) -> Result<(), String> {
    if n_grids == 0 {
        return Err("response_curve: env_grids must not be empty".to_string());
    }
    if n_grids != feature_names.len() {
        return Err("response_curve: env_grids and feature_names size mismatch".to_string());
    }
    let n_env = model.num_env_variables()?;
    if n_env > 0 && n_grids != n_env {
        return Err(format!(
            "response_curve: number of env_grids ({n_grids}) must equal number of environmental variables ({n_env})"
        ));
    }
    if var_index >= n_grids {
        return Err("response_curve: var_index out of range".to_string());
    }
    if n_steps < 2 {
        return Err("response_curve: n_steps must be >= 2".to_string());
    }
    Ok(())
}

fn validate_fixed_inputs(
    model: &FeaturedSpace,
    fixed_values: &[f64],
    feature_names: &[String],
    var_index: usize,
    var_min: f64,
    var_max: f64,
    n_steps: usize,
) -> Result<(), String> {
    let n_vars = feature_names.len();
    if fixed_values.len() != n_vars {
        return Err("response_curve: fixed_values size must equal number of variables".to_string());
    }
    if var_index >= n_vars {
        return Err("response_curve: var_index out of range".to_string());
    }
    if n_steps < 2 {
        return Err("response_curve: n_steps must be >= 2".to_string());
    }
    let n_env = model.num_env_variables()?;
    if n_env > 0 && n_vars != n_env {
        return Err(format!(
            "response_curve: number of variables ({n_vars}) must equal number of environmental variables ({n_env})"
        ));
    }
    if !var_min.is_finite() || !var_max.is_finite() {
        return Err("response_curve: var_min and var_max must be finite".to_string());
    }
    for (k, &v) in fixed_values.iter().enumerate() {
        if k != var_index && !v.is_finite() {
            return Err(format!(
                "response_curve: fixed_values[{k}] must be finite"
            ));
        }
    }
    Ok(())
}

/// Compute per-variable means over jointly-valid cells and `(min, max)` of `var_index`
/// across a slice of [`GridFloatCore`] grids.
fn compute_grid_stats(
    env_grids: &[&GridFloatCore],
    var_index: usize,
) -> Result<(Vec<f64>, f64, f64), String> {
    let n_vars = env_grids.len();
    let nrows = env_grids[0].nrows();
    let ncols = env_grids[0].ncols();
    for (k, g) in env_grids.iter().enumerate().skip(1) {
        if g.nrows() != nrows || g.ncols() != ncols {
            return Err(format!(
                "response_curve: grid {k} dimensions ({}x{}) do not match grid 0 ({}x{})",
                g.nrows(),
                g.ncols(),
                nrows,
                ncols
            ));
        }
    }

    let mut sums = vec![0.0f64; n_vars];
    let mut valid_count = 0usize;
    let mut var_min = f64::INFINITY;
    let mut var_max = f64::NEG_INFINITY;

    for r in 0..nrows {
        for c in 0..ncols {
            let mut all_valid = true;
            for g in env_grids {
                if !g.has_data(r, c) {
                    all_valid = false;
                    break;
                }
            }
            if !all_valid {
                continue;
            }

            for (k, g) in env_grids.iter().enumerate() {
                sums[k] += g.get_value(r, c)? as f64;
            }

            let v = env_grids[var_index].get_value(r, c)? as f64;
            if v < var_min {
                var_min = v;
            }
            if v > var_max {
                var_max = v;
            }
            valid_count += 1;
        }
    }

    let mut means = vec![0.0f64; n_vars];
    if valid_count > 0 {
        let denom = valid_count as f64;
        for k in 0..n_vars {
            means[k] = sums[k] / denom;
        }
    } else {
        var_min = 0.0;
        var_max = 0.0;
    }

    Ok((means, var_min, var_max))
}

/// Compute per-variable means over jointly-valid cells and `(min, max)` of `var_index`
/// across a [`RasterStack`] by streaming bounded row strips.
#[cfg(feature = "terrio-fs")]
fn compute_raster_stats(
    stack: &RasterStack,
    var_index: usize,
) -> Result<(Vec<f64>, f64, f64), String> {
    let n_vars = stack.nlyr();
    let step = DEFAULT_TERRIO_STRIP_ROWS.max(1);

    let mut sums = vec![0.0f64; n_vars];
    let mut valid_count = 0usize;
    let mut var_min = f64::INFINITY;
    let mut var_max = f64::NEG_INFINITY;

    let mut row_off = 0usize;
    while row_off < stack.rows {
        let nrows = step.min(stack.rows - row_off);
        let raw = stack.read_row_strip_col_major(row_off, nrows)?;
        let strip_cells = nrows * stack.cols;

        for i in 0..strip_cells {
            let mut all_valid = true;
            for k in 0..n_vars {
                if !raw[k * strip_cells + i].is_finite() {
                    all_valid = false;
                    break;
                }
            }
            if !all_valid {
                continue;
            }

            for (k, sum_k) in sums.iter_mut().enumerate() {
                *sum_k += raw[k * strip_cells + i];
            }

            let v = raw[var_index * strip_cells + i];
            if v < var_min {
                var_min = v;
            }
            if v > var_max {
                var_max = v;
            }
            valid_count += 1;
        }

        row_off += nrows;
    }

    let mut means = vec![0.0f64; n_vars];
    if valid_count > 0 {
        let denom = valid_count as f64;
        for k in 0..n_vars {
            means[k] = sums[k] / denom;
        }
    } else {
        var_min = 0.0;
        var_max = 0.0;
    }

    Ok((means, var_min, var_max))
}

fn build_sweep_matrix_col_major(
    fixed_values: &[f64],
    var_index: usize,
    var_min: f64,
    var_max: f64,
    n_steps: usize,
) -> (Vec<f64>, Vec<f64>) {
    let n_vars = fixed_values.len();
    let step = if n_steps > 1 {
        (var_max - var_min) / ((n_steps - 1) as f64)
    } else {
        0.0
    };

    let mut values = Vec::with_capacity(n_steps);
    for s in 0..n_steps {
        values.push(var_min + (s as f64) * step);
    }

    let mut fm_col_major = vec![0.0f64; n_steps * n_vars];
    for k in 0..n_vars {
        let col = &mut fm_col_major[k * n_steps..(k + 1) * n_steps];
        if k == var_index {
            col.copy_from_slice(&values);
        } else {
            col.fill(fixed_values[k]);
        }
    }

    (values, fm_col_major)
}

fn predict_unnormalized_cloglog_col_major(
    model: &FeaturedSpace,
    fm_col_major: &[f64],
    n_rows: usize,
    n_cols: usize,
) -> Result<Vec<f64>, String> {
    let mut feat_snapshots = Vec::with_capacity(model.num_features());
    for arc in model.features() {
        let f = arc
            .read()
            .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
        feat_snapshots.push(f.clone());
    }

    let lpn = model.get_linear_predictor_normalizer();
    let mut env_row = vec![0.0f64; n_cols];
    let mut preds = Vec::with_capacity(n_rows);

    for i in 0..n_rows {
        for (c, dst) in env_row.iter_mut().enumerate() {
            *dst = fm_col_major[c * n_rows + i];
        }
        let mut lp = 0.0;
        for f in &feat_snapshots {
            lp += f.lambda() * f.eval_from_env(&env_row)?;
        }
        let unnorm = (lp - lpn).exp();
        preds.push(1.0 - (-unnorm).exp());
    }

    Ok(preds)
}

/// Generate a Java-compatible marginal response curve across `[min, max]` of `var_index`
/// while holding all other variables at their valid-cell grid means:
/// `cloglog_java = 1 - exp(-exp(H) * raw_java)`.
pub fn marginal(
    model: &FeaturedSpace,
    env_grids: &[&GridFloatCore],
    feature_names: &[String],
    var_index: usize,
    n_steps: usize,
) -> Result<ResponseCurveSeries, String> {
    validate_grid_inputs(model, env_grids.len(), feature_names, var_index, n_steps)?;
    let (means, var_min, var_max) = compute_grid_stats(env_grids, var_index)?;
    let (values, fm_col_major) =
        build_sweep_matrix_col_major(&means, var_index, var_min, var_max, n_steps);
    let predictions =
        model.predict_cloglog_java_env_matrix_col_major(&fm_col_major, n_steps, means.len())?;
    Ok(ResponseCurveSeries {
        values,
        predictions,
    })
}

/// Deprecated unnormalized marginal response curve (`1 - exp(-exp(lp - lp_norm))`),
/// matching `ResponseCurve::marginal` / `compute_response_curve_deprecated` in `maxentcpp`.
pub fn marginal_deprecated(
    model: &FeaturedSpace,
    env_grids: &[&GridFloatCore],
    feature_names: &[String],
    var_index: usize,
    n_steps: usize,
) -> Result<ResponseCurveSeries, String> {
    validate_grid_inputs(model, env_grids.len(), feature_names, var_index, n_steps)?;
    let (means, var_min, var_max) = compute_grid_stats(env_grids, var_index)?;
    let (values, fm_col_major) =
        build_sweep_matrix_col_major(&means, var_index, var_min, var_max, n_steps);
    let predictions =
        predict_unnormalized_cloglog_col_major(model, &fm_col_major, n_steps, means.len())?;
    Ok(ResponseCurveSeries {
        values,
        predictions,
    })
}

/// Generate a Java-compatible marginal response curve directly from a [`RasterStack`] (`MaxentRaster`).
#[cfg(feature = "terrio-fs")]
pub fn marginal_raster(
    model: &FeaturedSpace,
    stack: &RasterStack,
    feature_names: &[String],
    var_index: usize,
    n_steps: usize,
) -> Result<ResponseCurveSeries, String> {
    validate_grid_inputs(model, stack.nlyr(), feature_names, var_index, n_steps)?;
    let (means, var_min, var_max) = compute_raster_stats(stack, var_index)?;
    let (values, fm_col_major) =
        build_sweep_matrix_col_major(&means, var_index, var_min, var_max, n_steps);
    let predictions =
        model.predict_cloglog_java_env_matrix_col_major(&fm_col_major, n_steps, means.len())?;
    Ok(ResponseCurveSeries {
        values,
        predictions,
    })
}

/// Deprecated unnormalized marginal response curve from a [`RasterStack`].
#[cfg(feature = "terrio-fs")]
pub fn marginal_raster_deprecated(
    model: &FeaturedSpace,
    stack: &RasterStack,
    feature_names: &[String],
    var_index: usize,
    n_steps: usize,
) -> Result<ResponseCurveSeries, String> {
    validate_grid_inputs(model, stack.nlyr(), feature_names, var_index, n_steps)?;
    let (means, var_min, var_max) = compute_raster_stats(stack, var_index)?;
    let (values, fm_col_major) =
        build_sweep_matrix_col_major(&means, var_index, var_min, var_max, n_steps);
    let predictions =
        predict_unnormalized_cloglog_col_major(model, &fm_col_major, n_steps, means.len())?;
    Ok(ResponseCurveSeries {
        values,
        predictions,
    })
}

/// Generate a Java-compatible marginal response curve across `[var_min, var_max]`
/// while holding non-target variables at user-supplied `fixed_values`.
pub fn marginal_fixed(
    model: &FeaturedSpace,
    fixed_values: &[f64],
    feature_names: &[String],
    var_index: usize,
    var_min: f64,
    var_max: f64,
    n_steps: usize,
) -> Result<ResponseCurveSeries, String> {
    validate_fixed_inputs(
        model,
        fixed_values,
        feature_names,
        var_index,
        var_min,
        var_max,
        n_steps,
    )?;
    let (values, fm_col_major) =
        build_sweep_matrix_col_major(fixed_values, var_index, var_min, var_max, n_steps);
    let predictions = model.predict_cloglog_java_env_matrix_col_major(
        &fm_col_major,
        n_steps,
        fixed_values.len(),
    )?;
    Ok(ResponseCurveSeries {
        values,
        predictions,
    })
}

/// Deprecated unnormalized response curve with user-supplied `fixed_values`,
/// matching `ResponseCurve::marginal_fixed` / `compute_response_curve_fixed_deprecated` in `maxentcpp`.
pub fn marginal_fixed_deprecated(
    model: &FeaturedSpace,
    fixed_values: &[f64],
    feature_names: &[String],
    var_index: usize,
    var_min: f64,
    var_max: f64,
    n_steps: usize,
) -> Result<ResponseCurveSeries, String> {
    validate_fixed_inputs(
        model,
        fixed_values,
        feature_names,
        var_index,
        var_min,
        var_max,
        n_steps,
    )?;
    let (values, fm_col_major) =
        build_sweep_matrix_col_major(fixed_values, var_index, var_min, var_max, n_steps);
    let predictions = predict_unnormalized_cloglog_col_major(
        model,
        &fm_col_major,
        n_steps,
        fixed_values.len(),
    )?;
    Ok(ResponseCurveSeries {
        values,
        predictions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, RwLock};

    use crate::feature::{FeatureConfig, FeatureGenerator};
    use crate::grid::GridDim;
    use crate::sequential::{Sequential, SequentialParams};

    #[test]
    fn marginal_and_fixed_response_curves_match_java_cloglog_and_raster() {
        let dim = GridDim::new(3, 3, 0.0, 0.0, 1.0);
        let mut g0 = GridFloatCore::new(dim, "env0", -9999.0).unwrap();
        let mut g1 = GridFloatCore::new(dim, "env1", -9999.0).unwrap();

        let mut vals0 = Vec::with_capacity(9);
        let mut vals1 = Vec::with_capacity(9);
        let mut idx = 0usize;
        for r in 0..3 {
            for c in 0..3 {
                let v0 = (idx as f64) / 8.0;
                let v1 = 1.0 - v0;
                g0.set_value(r, c, v0 as f32).unwrap();
                g1.set_value(r, c, v1 as f32).unwrap();
                vals0.push(v0);
                vals1.push(v1);
                idx += 1;
            }
        }

        let cfg = FeatureConfig::from_type_names(["linear", "quadratic", "hinge"], 0, 2);
        let feats = FeatureGenerator::generate_shared(
            &[
                ("env0".to_string(), Arc::new(vals0.clone())),
                ("env1".to_string(), Arc::new(vals1.clone())),
            ],
            &cfg,
            &[],
        )
        .into_iter()
        .map(|f| Arc::new(RwLock::new(f)))
        .collect();

        let mut fs = FeaturedSpace::new(9, vec![6, 7, 8], feats, None).unwrap();
        {
            let mut opt = Sequential::new(
                &mut fs,
                SequentialParams {
                    max_iter: 100,
                    convergence_threshold: 1e-4,
                    beta_multiplier: 1.0,
                    ..SequentialParams::default()
                },
            )
            .unwrap();
            opt.fit().unwrap();
        }

        let names = vec!["env0".to_string(), "env1".to_string()];
        let curve = marginal(&fs, &[&g0, &g1], &names, 0, 20).unwrap();
        assert_eq!(curve.values.len(), 20);
        assert_eq!(curve.predictions.len(), 20);
        assert!((curve.values[0] - 0.0).abs() < 1e-12);
        assert!((curve.values[19] - 1.0).abs() < 1e-12);
        assert!(curve.predictions.iter().all(|&p| (0.0..=1.0).contains(&p)));
        // Positive gradient toward higher env0 where presences [6,7,8] lie
        assert!(curve.predictions[19] > curve.predictions[0]);

        // Mean of env1 is 0.5 -> marginal_fixed with fixed_values = [0.5, 0.5] and [0, 1] must match marginal 1:1
        let fixed = marginal_fixed(&fs, &[0.5, 0.5], &names, 0, 0.0, 1.0, 20).unwrap();
        for i in 0..20 {
            assert!((curve.values[i] - fixed.values[i]).abs() < 1e-15);
            assert!((curve.predictions[i] - fixed.predictions[i]).abs() < 1e-15);
        }

        #[cfg(feature = "terrio-fs")]
        {
            // RasterStack parity
            let stack = RasterStack::from_layers_row_major(
                3,
                3,
                0.0,
                0.0,
                1.0,
                1.0,
                -9999.0,
                "EPSG:4326",
                names.clone(),
                vec![vals0, vals1],
            )
            .unwrap();
            let curve_rast = marginal_raster(&fs, &stack, &names, 0, 20).unwrap();
            for i in 0..20 {
                assert!((curve.values[i] - curve_rast.values[i]).abs() < 1e-15);
                assert!((curve.predictions[i] - curve_rast.predictions[i]).abs() < 1e-15);
            }
        }

        // Deprecated variants produce [0, 1] predictions
        let dep = marginal_deprecated(&fs, &[&g0, &g1], &names, 0, 10).unwrap();
        let dep_fixed = marginal_fixed_deprecated(&fs, &[0.5, 0.5], &names, 0, 0.0, 1.0, 10).unwrap();
        assert_eq!(dep.predictions.len(), 10);
        for i in 0..10 {
            assert!((dep.predictions[i] - dep_fixed.predictions[i]).abs() < 1e-15);
            assert!((0.0..=1.0).contains(&dep.predictions[i]));
        }
    }
}
