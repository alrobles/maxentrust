//! Spatial projection of trained [`FeaturedSpace`] models onto [`GridFloatCore`] grids
//! and streaming pure-Rust `terrio` [`RasterStack`] stacks.
//!
//! Direct 1:1 port of `maxent::Projection` in `maxentcpp/src/cpp/include/maxent/projection.hpp`
//! (originally `density/Project.java` in Java Maxent 3.4.4), extended with:
//! - Automatic `feature_names` layer-order permutation mapping, and
//! - Out-of-core row-strip projection directly over [`RasterStack`] (`MaxentRaster`)
//!   with [`SpatialStripObserver`] telemetry and direct `.tif` / `.asc` output via `terrio`.

use crate::feature::{Feature, FeatureKind};
use crate::featured_space::FeaturedSpace;
use crate::grid::GridFloatCore;
#[cfg(feature = "terrio-fs")]
use crate::provider::DEFAULT_TERRIO_STRIP_ROWS;
#[cfg(feature = "terrio-fs")]
use crate::spatial::RasterStack;
#[cfg(feature = "terrio-fs")]
use crate::telemetry::{NoopObserver, SpatialStripObserver, SpatialStripTelemetry};

/// Output probability / suitability scale for Maxent spatial projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectionScale {
    /// Java Maxent 3.4.4 `"raw"` normalized probability:
    /// `min(1.0, exp(lp - lp_norm) / density_norm)`.
    Raw,
    /// Java Maxent 3.4.4 `"logistic"` probability:
    /// `(exp(H) * raw) / (1.0 + exp(H) * raw)`.
    Logistic,
    /// Java Maxent 3.4.4 `"cloglog"` complementary log-log suitability:
    /// `1.0 - exp(-exp(H) * raw)`.
    Cloglog,
}

impl ProjectionScale {
    /// Parse `"cloglog"`, `"logistic"`, or `"raw"` (case-insensitive).
    pub fn parse(scale: &str) -> Result<Self, String> {
        match scale.trim().to_ascii_lowercase().as_str() {
            "cloglog" => Ok(Self::Cloglog),
            "logistic" => Ok(Self::Logistic),
            "raw" => Ok(Self::Raw),
            other => Err(format!(
                "Invalid projection scale '{}': expected 'cloglog', 'logistic', or 'raw'",
                other
            )),
        }
    }

    /// Canonical lowercase layer / scale name (`"raw"`, `"logistic"`, `"cloglog"`).
    #[inline]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Raw => "raw",
            Self::Logistic => "logistic",
            Self::Cloglog => "cloglog",
        }
    }
}

fn strip_indexed_suffix<'a>(name: &'a str, marker: &str) -> Option<&'a str> {
    if let Some((prefix, suffix)) = name.rsplit_once(marker)
        && !prefix.is_empty()
        && !suffix.is_empty()
        && suffix.bytes().all(|b| b.is_ascii_digit())
    {
        return Some(prefix);
    }
    None
}

/// Infer the base environmental variable name(s) encoded in a [`Feature`]'s name.
fn infer_feature_base_var_names(f: &Feature) -> (Option<String>, Option<String>) {
    let nm = f.name();
    match &f.kind {
        FeatureKind::Linear => (
            Some(nm.strip_suffix("_linear").unwrap_or(nm).to_string()),
            None,
        ),
        FeatureKind::Quadratic => (
            Some(nm.strip_suffix("_quadratic").unwrap_or(nm).to_string()),
            None,
        ),
        FeatureKind::Threshold { .. } => (
            Some(
                strip_indexed_suffix(nm, "_threshold_")
                    .unwrap_or(nm)
                    .to_string(),
            ),
            None,
        ),
        FeatureKind::Hinge { reverse, .. } => {
            let marker = if *reverse {
                "_hinge_rev_"
            } else {
                "_hinge_fwd_"
            };
            (
                Some(strip_indexed_suffix(nm, marker).unwrap_or(nm).to_string()),
                None,
            )
        }
        FeatureKind::Binary { .. } => {
            if let Some(inner) = nm.strip_prefix('(').and_then(|s| s.strip_suffix(')'))
                && let Some((var, _cat)) = inner.rsplit_once('=')
                && !var.is_empty()
            {
                (Some(var.to_string()), None)
            } else {
                (Some(nm.to_string()), None)
            }
        }
        FeatureKind::Product { .. } => {
            if let Some((v1, v2)) = nm.split_once("_x_")
                && !v1.is_empty()
                && !v2.is_empty()
            {
                (Some(v1.to_string()), Some(v2.to_string()))
            } else {
                (None, None)
            }
        }
    }
}

/// Prepared, lock-free projection plan containing cloned [`Feature`] snapshots
/// and the `col_map` mapping each model environmental variable index `0..n_model_vars`
/// to its source column index in `input_names`.
struct ProjectionPlan {
    features: Vec<Feature>,
    /// `col_map[model_var_idx] = input_layer_idx`.
    col_map: Vec<usize>,
    lp_norm: f64,
    density_norm: f64,
    #[cfg(feature = "terrio-fs")]
    exp_h: f64,
}

impl ProjectionPlan {
    fn build(
        model: &FeaturedSpace,
        input_names: &[String],
        require_exact_layer_count: bool,
        allow_positional_fallback: bool,
    ) -> Result<Self, String> {
        let n_env = model.num_env_variables()?;
        if require_exact_layer_count && n_env > 0 && input_names.len() != n_env {
            return Err(format!(
                "project: number of env_grids ({}) must equal number of environmental variables ({})",
                input_names.len(),
                n_env
            ));
        }

        let mut features = Vec::with_capacity(model.num_features());
        for arc in model.features() {
            let f = arc
                .read()
                .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
            features.push(f.clone());
        }

        let col_map = if n_env > 0 {
            let mut inferred: Vec<Option<String>> = vec![None; n_env];
            // Pass 1: unambiguous unary / categorical features
            for f in &features {
                if matches!(f.kind, FeatureKind::Product { .. }) {
                    continue;
                }
                if let Some(vi) = f.var_index()
                    && vi < n_env
                    && inferred[vi].is_none()
                    && let (Some(v1), _) = infer_feature_base_var_names(f)
                {
                    inferred[vi] = Some(v1);
                }
            }
            // Pass 2: fill any remaining slots from Product features
            for f in &features {
                if !matches!(f.kind, FeatureKind::Product { .. }) {
                    continue;
                }
                let (v1_opt, v2_opt) = infer_feature_base_var_names(f);
                if let Some(vi1) = f.var_index()
                    && vi1 < n_env
                    && inferred[vi1].is_none()
                {
                    inferred[vi1] = v1_opt;
                }
                if let Some(vi2) = f.var_index2()
                    && vi2 < n_env
                    && inferred[vi2].is_none()
                {
                    inferred[vi2] = v2_opt;
                }
            }

            if inferred.iter().all(|x| x.is_some()) {
                let mut resolved = Vec::with_capacity(n_env);
                let mut missing: Option<String> = None;
                for slot in &inferred {
                    let target = slot.as_deref().unwrap_or("");
                    if let Some(pos) = input_names.iter().position(|nm| nm == target) {
                        resolved.push(pos);
                    } else {
                        missing = Some(target.to_string());
                        break;
                    }
                }

                if let Some(missing_name) = missing {
                    if allow_positional_fallback && input_names.len() == n_env {
                        (0..n_env).collect()
                    } else {
                        return Err(format!(
                            "project: required environmental variable '{}' not found in raster layers {:?}",
                            missing_name, input_names
                        ));
                    }
                } else {
                    resolved
                }
            } else if input_names.len() == n_env {
                (0..n_env).collect()
            } else {
                return Err(format!(
                    "project: raster has {} layers {:?}, but model expects {} environmental variables",
                    input_names.len(),
                    input_names,
                    n_env
                ));
            }
        } else {
            // Manually created features without var_index: resolve var_index from input_names
            let n_feats = features.len();
            for (j, f) in features.iter_mut().enumerate() {
                if f.var_index().is_none() {
                    let (v1_opt, v2_opt) = infer_feature_base_var_names(f);
                    if let Some(v1) = v1_opt
                        && let Some(pos) = input_names.iter().position(|nm| nm == &v1)
                    {
                        f.set_var_index(Some(pos));
                    } else if let Some(pos) = input_names.iter().position(|nm| nm == f.name()) {
                        f.set_var_index(Some(pos));
                    } else if n_feats == input_names.len() {
                        f.set_var_index(Some(j));
                    } else if input_names.len() == 1 {
                        f.set_var_index(Some(0));
                    }

                    if matches!(f.kind, FeatureKind::Product { .. })
                        && f.var_index2().is_none()
                        && let Some(v2) = v2_opt
                        && let Some(pos2) = input_names.iter().position(|nm| nm == &v2)
                    {
                        f.set_var_index2(Some(pos2));
                    }
                }
            }
            (0..input_names.len()).collect()
        };

        Ok(Self {
            features,
            col_map,
            lp_norm: model.get_linear_predictor_normalizer(),
            density_norm: model.get_density_normalizer(),
            #[cfg(feature = "terrio-fs")]
            exp_h: model.get_entropy().exp(),
        })
    }

    #[inline]
    fn eval_unnormalized(&self, env_values: &[f64]) -> Result<f64, String> {
        let mut lp = 0.0_f64;
        for f in &self.features {
            let v = f.eval_from_env(env_values)?;
            lp += f.lambda() * v;
        }
        Ok((lp - self.lp_norm).exp())
    }

    #[inline]
    fn eval_raw_java(&self, env_values: &[f64]) -> Result<f64, String> {
        let mut s = self.eval_unnormalized(env_values)?;
        if self.density_norm > 0.0 {
            s /= self.density_norm;
            if s > 1.0 {
                s = 1.0;
            }
        }
        Ok(s)
    }

    #[cfg(feature = "terrio-fs")]
    #[inline]
    fn eval_scale_java(&self, env_values: &[f64], scale: ProjectionScale) -> Result<f64, String> {
        let raw = self.eval_raw_java(env_values)?;
        Ok(match scale {
            ProjectionScale::Raw => raw,
            ProjectionScale::Cloglog => 1.0 - (-self.exp_h * raw).exp(),
            ProjectionScale::Logistic => {
                let scaled = self.exp_h * raw;
                scaled / (1.0 + scaled)
            }
        })
    }
}

/// Spatial projection engine over [`GridFloatCore`] layers and `terrio` [`RasterStack`]s.
pub struct Projection;

impl Projection {
    // =========================================================================
    // Java-compatible GridFloatCore projections (default maxentcpp / dismo API)
    // =========================================================================

    /// Project model onto grids, producing Java Maxent `"raw"` scores:
    /// `min(1.0, exp(lp - lp_norm) / density_norm)`.
    pub fn project_raw_java(
        model: &FeaturedSpace,
        env_grids: &[&GridFloatCore],
        feature_names: &[String],
    ) -> Result<GridFloatCore, String> {
        Self::validate_grid_inputs(env_grids, feature_names)?;
        let plan = ProjectionPlan::build(model, feature_names, true, true)?;

        let dim = env_grids[0].dimension;
        let nrows = dim.nrows;
        let ncols = dim.ncols;
        let mut output = GridFloatCore::new(dim, "raw_java_prediction", -9999.0)?;
        let mut env_values = vec![0.0_f64; plan.col_map.len()];

        for r in 0..nrows {
            for c in 0..ncols {
                let idx = (r * ncols + c) as usize;
                let mut has_nodata = false;
                for &g_idx in &plan.col_map {
                    if !env_grids[g_idx].has_data(r, c) {
                        has_nodata = true;
                        break;
                    }
                }
                if has_nodata {
                    output.data[idx] = output.nodata_value;
                    continue;
                }
                for (var_idx, &g_idx) in plan.col_map.iter().enumerate() {
                    env_values[var_idx] = env_grids[g_idx].data[idx] as f64;
                }
                output.data[idx] = plan.eval_raw_java(&env_values)? as f32;
            }
        }

        Ok(output)
    }

    /// Project model onto grids using Java Maxent `"cloglog"` transform:
    /// `1 - exp(-exp(H) * raw_java)`.
    pub fn project_cloglog_java(
        model: &FeaturedSpace,
        env_grids: &[&GridFloatCore],
        feature_names: &[String],
    ) -> Result<GridFloatCore, String> {
        let raw = Self::project_raw_java(model, env_grids, feature_names)?;
        let dim = raw.dimension;
        let exp_h = model.get_entropy().exp();
        let mut output = GridFloatCore::new(dim, "cloglog_java_prediction", -9999.0)?;

        for r in 0..dim.nrows {
            for c in 0..dim.ncols {
                let idx = (r * dim.ncols + c) as usize;
                if !raw.has_data(r, c) {
                    output.data[idx] = output.nodata_value;
                    continue;
                }
                let raw_val = raw.data[idx] as f64;
                output.data[idx] = (1.0 - (-exp_h * raw_val).exp()) as f32;
            }
        }
        Ok(output)
    }

    /// Project model onto grids using Java Maxent `"logistic"` transform:
    /// `(exp(H) * raw_java) / (1 + exp(H) * raw_java)`.
    pub fn project_logistic_java(
        model: &FeaturedSpace,
        env_grids: &[&GridFloatCore],
        feature_names: &[String],
    ) -> Result<GridFloatCore, String> {
        let raw = Self::project_raw_java(model, env_grids, feature_names)?;
        let dim = raw.dimension;
        let exp_h = model.get_entropy().exp();
        let mut output = GridFloatCore::new(dim, "logistic_java_prediction", -9999.0)?;

        for r in 0..dim.nrows {
            for c in 0..dim.ncols {
                let idx = (r * dim.ncols + c) as usize;
                if !raw.has_data(r, c) {
                    output.data[idx] = output.nodata_value;
                    continue;
                }
                let raw_val = raw.data[idx] as f64;
                let scaled = exp_h * raw_val;
                output.data[idx] = (scaled / (1.0 + scaled)) as f32;
            }
        }
        Ok(output)
    }

    /// Extract Java Maxent `"raw"` scores at 0-based `(rows, cols)` cell locations
    /// (`NaN` for out-of-bounds or NODATA cells).
    pub fn extract_predictions_raw_java(
        model: &FeaturedSpace,
        env_grids: &[&GridFloatCore],
        feature_names: &[String],
        rows: &[i32],
        cols: &[i32],
    ) -> Result<Vec<f64>, String> {
        if rows.len() != cols.len() {
            return Err(
                "extract_predictions_raw_java: rows and cols must have the same length".to_string(),
            );
        }
        Self::validate_grid_inputs(env_grids, feature_names)?;
        let plan = ProjectionPlan::build(model, feature_names, true, true)?;

        let ncols = env_grids[0].ncols();
        let mut results = vec![f64::NAN; rows.len()];
        let mut env_values = vec![0.0_f64; plan.col_map.len()];

        for (i, (&r, &c)) in rows.iter().zip(cols.iter()).enumerate() {
            let mut has_nodata = false;
            for &g_idx in &plan.col_map {
                if !env_grids[g_idx].has_data(r, c) {
                    has_nodata = true;
                    break;
                }
            }
            if has_nodata {
                continue;
            }
            let idx = (r * ncols + c) as usize;
            for (var_idx, &g_idx) in plan.col_map.iter().enumerate() {
                env_values[var_idx] = env_grids[g_idx].data[idx] as f64;
            }
            results[i] = plan.eval_raw_java(&env_values)?;
        }

        Ok(results)
    }

    // =========================================================================
    // Unnormalized deprecated GridFloatCore projections (100% symbol parity)
    // =========================================================================

    /// Project unnormalized raw Gibbs scores `exp(lp - lp_norm)` (`project_raw_deprecated`).
    pub fn project_raw_deprecated(
        model: &FeaturedSpace,
        env_grids: &[&GridFloatCore],
        feature_names: &[String],
    ) -> Result<GridFloatCore, String> {
        Self::validate_grid_inputs(env_grids, feature_names)?;
        let plan = ProjectionPlan::build(model, feature_names, true, true)?;

        let dim = env_grids[0].dimension;
        let nrows = dim.nrows;
        let ncols = dim.ncols;
        let mut output = GridFloatCore::new(dim, "raw_prediction", -9999.0)?;
        let mut env_values = vec![0.0_f64; plan.col_map.len()];

        for r in 0..nrows {
            for c in 0..ncols {
                let idx = (r * ncols + c) as usize;
                let mut has_nodata = false;
                for &g_idx in &plan.col_map {
                    if !env_grids[g_idx].has_data(r, c) {
                        has_nodata = true;
                        break;
                    }
                }
                if has_nodata {
                    output.data[idx] = output.nodata_value;
                    continue;
                }
                for (var_idx, &g_idx) in plan.col_map.iter().enumerate() {
                    env_values[var_idx] = env_grids[g_idx].data[idx] as f64;
                }
                output.data[idx] = plan.eval_unnormalized(&env_values)? as f32;
            }
        }

        Ok(output)
    }

    /// Project unnormalized cloglog `1 - exp(-raw_unnorm)` (`project_cloglog_deprecated`).
    pub fn project_cloglog_deprecated(
        model: &FeaturedSpace,
        env_grids: &[&GridFloatCore],
        feature_names: &[String],
    ) -> Result<GridFloatCore, String> {
        let raw = Self::project_raw_deprecated(model, env_grids, feature_names)?;
        let dim = raw.dimension;
        let mut output = GridFloatCore::new(dim, "cloglog_prediction", -9999.0)?;

        for r in 0..dim.nrows {
            for c in 0..dim.ncols {
                let idx = (r * dim.ncols + c) as usize;
                if !raw.has_data(r, c) {
                    output.data[idx] = output.nodata_value;
                    continue;
                }
                let raw_val = raw.data[idx] as f64;
                output.data[idx] = (1.0 - (-raw_val).exp()) as f32;
            }
        }
        Ok(output)
    }

    /// Project unnormalized logistic `raw_unnorm / (1 + raw_unnorm)` (`project_logistic_deprecated`).
    pub fn project_logistic_deprecated(
        model: &FeaturedSpace,
        env_grids: &[&GridFloatCore],
        feature_names: &[String],
    ) -> Result<GridFloatCore, String> {
        let raw = Self::project_raw_deprecated(model, env_grids, feature_names)?;
        let dim = raw.dimension;
        let mut output = GridFloatCore::new(dim, "logistic_prediction", -9999.0)?;

        for r in 0..dim.nrows {
            for c in 0..dim.ncols {
                let idx = (r * dim.ncols + c) as usize;
                if !raw.has_data(r, c) {
                    output.data[idx] = output.nodata_value;
                    continue;
                }
                let raw_val = raw.data[idx] as f64;
                output.data[idx] = (raw_val / (1.0 + raw_val)) as f32;
            }
        }
        Ok(output)
    }

    /// Extract unnormalized Gibbs scores at 0-based `(rows, cols)` (`extract_predictions_deprecated`).
    pub fn extract_predictions_deprecated(
        model: &FeaturedSpace,
        env_grids: &[&GridFloatCore],
        feature_names: &[String],
        rows: &[i32],
        cols: &[i32],
    ) -> Result<Vec<f64>, String> {
        if rows.len() != cols.len() {
            return Err(
                "extract_predictions: rows and cols must have the same length".to_string(),
            );
        }
        Self::validate_grid_inputs(env_grids, feature_names)?;
        let plan = ProjectionPlan::build(model, feature_names, true, true)?;

        let ncols = env_grids[0].ncols();
        let mut results = vec![f64::NAN; rows.len()];
        let mut env_values = vec![0.0_f64; plan.col_map.len()];

        for (i, (&r, &c)) in rows.iter().zip(cols.iter()).enumerate() {
            let mut has_nodata = false;
            for &g_idx in &plan.col_map {
                if !env_grids[g_idx].has_data(r, c) {
                    has_nodata = true;
                    break;
                }
            }
            if has_nodata {
                continue;
            }
            let idx = (r * ncols + c) as usize;
            for (var_idx, &g_idx) in plan.col_map.iter().enumerate() {
                env_values[var_idx] = env_grids[g_idx].data[idx] as f64;
            }
            results[i] = plan.eval_unnormalized(&env_values)?;
        }

        Ok(results)
    }

    // =========================================================================
    // Pure-Rust `terrio` Streaming Row-Strip Projection (`MaxentRaster`)
    // =========================================================================

    /// Stream-project a trained [`FeaturedSpace`] across a `terrio` [`RasterStack`]
    /// one row strip at a time in `"cloglog"`, `"logistic"`, or `"raw"` Java scale,
    /// optionally writing the output directly to `.tif` or `.asc` via `terrio`.
    #[cfg(feature = "terrio-fs")]
    pub fn project_raster_stack(
        model: &FeaturedSpace,
        stack: &RasterStack,
        scale: ProjectionScale,
        filename: Option<&str>,
    ) -> Result<RasterStack, String> {
        let mut noop = NoopObserver;
        Self::project_raster_stack_with_observer(
            model,
            stack,
            scale,
            filename,
            DEFAULT_TERRIO_STRIP_ROWS,
            &mut noop,
        )
    }

    /// Stream-project a trained [`FeaturedSpace`] across a [`RasterStack`] with custom
    /// `strip_rows` window height and a zero-cost [`SpatialStripObserver`] progress hook.
    #[cfg(feature = "terrio-fs")]
    pub fn project_raster_stack_with_observer<O: SpatialStripObserver>(
        model: &FeaturedSpace,
        stack: &RasterStack,
        scale: ProjectionScale,
        filename: Option<&str>,
        strip_rows: usize,
        observer: &mut O,
    ) -> Result<RasterStack, String> {
        if stack.nlyr() == 0 {
            return Err("project_raster_stack: input raster stack has 0 layers".to_string());
        }
        let layer_names = stack.names();
        let plan = ProjectionPlan::build(model, &layer_names, false, false)?;

        let total_rows = stack.rows;
        let cols = stack.cols;
        let chunk_rows = strip_rows.max(1);
        let scale_name = scale.as_str().to_string();

        let is_tiff_stream = filename.is_some_and(|p| {
            let lower = p.trim().to_ascii_lowercase();
            lower.ends_with(".tif") || lower.ends_with(".tiff")
        });

        if is_tiff_stream {
            let path = filename.unwrap().trim();
            let nodata_f32: f32 = -9999.0_f32;
            let header = stack.build_empty_header_f32(1, nodata_f32);
            let write_opts = terrio::RasterWriteOptions {
                driver: Some(terrio::formats::RasterDriver::GTiff),
                compression: Some("DEFLATE".to_string()),
                ..terrio::RasterWriteOptions::default()
            };
            let mut writer = terrio::GeoTiffWriter::create(path, &header, &write_opts)
                .map_err(|e| format!("Failed creating GeoTIFF writer '{}': {}", path, e))?;

            let mut env_values = vec![0.0_f64; plan.col_map.len()];
            let mut strip_buf = vec![nodata_f32; chunk_rows.min(total_rows) * cols];
            let mut row_off = 0usize;
            let mut strip_idx = 0usize;

            while row_off < total_rows {
                let cur_rows = (total_rows - row_off).min(chunk_rows);
                let strip_cells = cur_rows * cols;
                let strip_col_major = match stack.read_row_strip_col_major(row_off, cur_rows) {
                    Ok(s) => s,
                    Err(e) => {
                        drop(writer);
                        let _ = std::fs::remove_file(path);
                        return Err(e);
                    }
                };
                strip_buf.resize(strip_cells, nodata_f32);
                strip_buf.fill(nodata_f32);

                let mut valid_cells = 0usize;
                let mut nodata_cells = 0usize;

                for cell in 0..strip_cells {
                    let mut has_nan = false;
                    for (var_idx, &lyr_idx) in plan.col_map.iter().enumerate() {
                        let v = strip_col_major[lyr_idx * strip_cells + cell];
                        if !v.is_finite() {
                            has_nan = true;
                            break;
                        }
                        env_values[var_idx] = v;
                    }
                    if has_nan {
                        nodata_cells += 1;
                        continue;
                    }
                    match plan.eval_scale_java(&env_values, scale) {
                        Ok(val) => {
                            strip_buf[cell] = val as f32;
                            valid_cells += 1;
                        }
                        Err(e) => {
                            drop(writer);
                            let _ = std::fs::remove_file(path);
                            return Err(e);
                        }
                    }
                }

                let data = terrio::raster::RasterData::F32(std::mem::take(&mut strip_buf));
                let write_res = writer.write_rows(&data, cur_rows, None);
                if let terrio::raster::RasterData::F32(reused) = data {
                    strip_buf = reused;
                }
                if let Err(e) = write_res {
                    drop(writer);
                    let _ = std::fs::remove_file(path);
                    return Err(format!("Failed writing GeoTIFF strip to '{}': {}", path, e));
                }

                if observer.is_strip_enabled() {
                    observer.on_strip(&SpatialStripTelemetry {
                        strip_idx,
                        row_off,
                        nrows: cur_rows,
                        total_rows,
                        valid_cells,
                        nodata_cells,
                    });
                    if observer.should_cancel_strip() {
                        drop(writer);
                        let _ = std::fs::remove_file(path);
                        return Err(
                            "project_raster_stack: cancelled by SpatialStripObserver".to_string(),
                        );
                    }
                }

                row_off += cur_rows;
                strip_idx += 1;
            }

            writer
                .finish()
                .map_err(|e| format!("Failed finalizing GeoTIFF '{}': {}", path, e))?;

            let mut disk_stack = RasterStack::open_files(&[path.to_string()])?;
            let _ = disk_stack.set_names(vec![scale_name]);
            return Ok(disk_stack);
        }

        let mut out_buf = vec![f64::NAN; total_rows * cols];
        let mut env_values = vec![0.0_f64; plan.col_map.len()];

        let mut row_off = 0usize;
        let mut strip_idx = 0usize;
        while row_off < total_rows {
            let cur_rows = (total_rows - row_off).min(chunk_rows);
            let strip_cells = cur_rows * cols;
            let strip_col_major = stack.read_row_strip_col_major(row_off, cur_rows)?;
            let out_slice = &mut out_buf[row_off * cols..(row_off + cur_rows) * cols];

            let mut valid_cells = 0usize;
            let mut nodata_cells = 0usize;

            for cell in 0..strip_cells {
                let mut has_nan = false;
                for (var_idx, &lyr_idx) in plan.col_map.iter().enumerate() {
                    let v = strip_col_major[lyr_idx * strip_cells + cell];
                    if !v.is_finite() {
                        has_nan = true;
                        break;
                    }
                    env_values[var_idx] = v;
                }
                if has_nan {
                    nodata_cells += 1;
                    continue;
                }
                out_slice[cell] = (plan.eval_scale_java(&env_values, scale)? as f32) as f64;
                valid_cells += 1;
            }

            if observer.is_strip_enabled() {
                observer.on_strip(&SpatialStripTelemetry {
                    strip_idx,
                    row_off,
                    nrows: cur_rows,
                    total_rows,
                    valid_cells,
                    nodata_cells,
                });
                if observer.should_cancel_strip() {
                    return Err(
                        "project_raster_stack: cancelled by SpatialStripObserver".to_string()
                    );
                }
            }

            row_off += cur_rows;
            strip_idx += 1;
        }

        let out_nodata = if stack.nodata.is_finite() {
            stack.nodata
        } else {
            -9999.0
        };
        let mem_stack = RasterStack::from_layers_row_major(
            total_rows,
            cols,
            stack.x_min,
            stack.y_min,
            stack.cell_size_x,
            stack.cell_size_y,
            out_nodata,
            &stack.crs_wkt,
            vec![scale_name.clone()],
            vec![out_buf],
        )?;

        if let Some(path) = filename
            && !path.is_empty()
        {
            mem_stack.write_to_file(path)?;
            let mut disk_stack = RasterStack::open_files(&[path.to_string()])?;
            let _ = disk_stack.set_names(vec![scale_name]);
            return Ok(disk_stack);
        }

        Ok(mem_stack)
    }

    fn validate_grid_inputs(
        env_grids: &[&GridFloatCore],
        feature_names: &[String],
    ) -> Result<(), String> {
        if env_grids.is_empty() {
            return Err("project: env_grids must not be empty".to_string());
        }
        if env_grids.len() != feature_names.len() {
            return Err("project: env_grids and feature_names must have the same length".to_string());
        }
        let ref_dim = env_grids[0].dimension;
        for g in env_grids.iter().skip(1) {
            if g.dimension.nrows != ref_dim.nrows || g.dimension.ncols != ref_dim.ncols {
                return Err("project: all env_grids must have the same dimensions".to_string());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feature::{FeatureConfig, FeatureGenerator};
    use crate::grid::GridDim;
    use crate::sequential::{Sequential, SequentialParams};
    #[cfg(feature = "terrio-fs")]
    use crate::telemetry::RecordingStripObserver;
    use std::sync::{Arc, RwLock};
    #[cfg(feature = "terrio-fs")]
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_trained_space() -> (FeaturedSpace, GridFloatCore, GridFloatCore) {
        let dim = GridDim::new(3, 3, 0.0, 0.0, 1.0);
        let mut g0 = GridFloatCore::new(dim, "bio1", -9999.0).unwrap();
        let mut g1 = GridFloatCore::new(dim, "bio12", -9999.0).unwrap();

        let mut v0 = Vec::with_capacity(9);
        let mut v1 = Vec::with_capacity(9);
        for i in 0..9_i32 {
            let r = i / 3;
            let c = i % 3;
            let x0 = (i as f64) / 8.0;
            let x1 = 1.0 - x0 * 0.5;
            g0.set_value(r, c, x0 as f32).unwrap();
            g1.set_value(r, c, x1 as f32).unwrap();
            v0.push(x0);
            v1.push(x1);
        }

        let cfg = FeatureConfig::from_type_names(["linear", "quadratic"], 0, 0);
        let feats = FeatureGenerator::generate(
            &[("bio1".to_string(), v0), ("bio12".to_string(), v1)],
            &cfg,
            &[],
        )
        .into_iter()
        .map(|f| Arc::new(RwLock::new(f)))
        .collect();

        let mut fs = FeaturedSpace::new(9, vec![6, 7, 8], feats, None).unwrap();
        let mut opt = Sequential::new(&mut fs, SequentialParams::default()).unwrap();
        opt.fit().unwrap();
        (fs, g0, g1)
    }

    #[test]
    fn reordered_feature_names_and_raster_stack_streaming_match() {
        let (fs, g0, g1) = make_trained_space();
        let names_orig = vec!["bio1".to_string(), "bio12".to_string()];
        let names_swapped = vec!["bio12".to_string(), "bio1".to_string()];

        let clog_orig = Projection::project_cloglog_java(&fs, &[&g0, &g1], &names_orig).unwrap();
        let clog_swap = Projection::project_cloglog_java(&fs, &[&g1, &g0], &names_swapped).unwrap();
        assert_eq!(clog_orig.data, clog_swap.data);

        #[cfg(feature = "terrio-fs")]
        {
            // Build RasterStack with reversed layers + extra unused layer + 1 NaN cell
            let mut b12: Vec<f64> = g1.data.iter().map(|&v| v as f64).collect();
            let b1: Vec<f64> = g0.data.iter().map(|&v| v as f64).collect();
            let extra = vec![42.0; 9];
            b12[4] = f64::NAN;

            let stack = RasterStack::from_layers_row_major(
                3,
                3,
                0.0,
                0.0,
                1.0,
                1.0,
                -9999.0,
                "EPSG:4326",
                vec!["extra".to_string(), "bio12".to_string(), "bio1".to_string()],
                vec![extra, b12, b1],
            )
            .unwrap();

            let mut obs = RecordingStripObserver::new();
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let tif_path = std::env::temp_dir()
                .join(format!("maxentrust_proj_{}.tif", nanos))
                .to_string_lossy()
                .into_owned();

            let out_stack = Projection::project_raster_stack_with_observer(
                &fs,
                &stack,
                ProjectionScale::Cloglog,
                Some(&tif_path),
                1,
                &mut obs,
            )
            .unwrap();

            assert_eq!(obs.frames.len(), 3);
            assert_eq!(obs.frames[0].valid_cells, 3);
            assert_eq!(obs.frames[1].valid_cells, 2);
            assert_eq!(obs.frames[1].nodata_cells, 1);

            let vals = out_stack.read_row_strip_col_major(0, 3).unwrap();
            assert!(vals[4].is_nan());
            for idx in 0..9 {
                if idx == 4 {
                    continue;
                }
                assert!((vals[idx] - (clog_orig.data[idx] as f64)).abs() < 1e-6);
            }

            let _ = std::fs::remove_file(&tif_path);
        }
    }
}
