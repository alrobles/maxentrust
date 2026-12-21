//! R-callback background and raster stream providers for `savvy` FFI.

use savvy::{FunctionArgs, FunctionSexp, IntegerSexp, NotAvailableValue, RealSexp, Sexp};

use maxentrust::provider::{BackgroundProvider, TileMatrix};
use maxentrust::spatial_backend::SpatialBackend;

thread_local! {
    static PENDING_R_ABORT: std::cell::RefCell<Option<savvy::Error>> =
        const { std::cell::RefCell::new(None) };
}

pub(crate) fn stash_r_callback_error(label: &str, err: savvy::Error) -> String {
    match err {
        savvy::Error::Aborted(tok) => {
            PENDING_R_ABORT.with(|cell| {
                *cell.borrow_mut() = Some(savvy::Error::Aborted(tok));
            });
            "__R_UNWIND_ABORT__".to_string()
        }
        other => format!("RCallbackBackgroundProvider: {label} failed: {other}"),
    }
}

pub(crate) fn take_pending_r_abort() -> Option<savvy::Error> {
    PENDING_R_ABORT.with(|cell| cell.borrow_mut().take())
}

/// R-callback [`BackgroundProvider`] invoking R closures `next_tile_fn()` and `reset_fn()`.
pub struct RCallbackBackgroundProvider {
    num_points: usize,
    num_layers: usize,
    next_tile_fn: savvy::ffi::SEXP,
    reset_fn: savvy::ffi::SEXP,
    next_token: savvy::ffi::SEXP,
    reset_token: savvy::ffi::SEXP,
    preserved_token: Option<savvy::ffi::SEXP>,
}

impl RCallbackBackgroundProvider {
    /// Construct a callback-backed provider from validated R function `SEXP`s.
    pub fn new(
        num_points: usize,
        num_layers: usize,
        next_tile_fn: Sexp,
        reset_fn: Sexp,
        preserved_obj: Option<Sexp>,
    ) -> Result<Self, String> {
        if num_layers == 0 {
            return Err("RCallbackBackgroundProvider: num_layers must be positive".to_string());
        }
        next_tile_fn.assert_function().map_err(|e| {
            format!("RCallbackBackgroundProvider: next_tile_fn must be an R function: {e}")
        })?;
        reset_fn.assert_function().map_err(|e| {
            format!("RCallbackBackgroundProvider: reset_fn must be an R function: {e}")
        })?;

        let next_token = savvy::protect::insert_to_preserved_list(next_tile_fn.0);
        let reset_token = savvy::protect::insert_to_preserved_list(reset_fn.0);
        let preserved_token = preserved_obj.and_then(|obj| {
            if obj.is_null() {
                None
            } else {
                Some(savvy::protect::insert_to_preserved_list(obj.0))
            }
        });

        Ok(Self {
            num_points,
            num_layers,
            next_tile_fn: next_tile_fn.0,
            reset_fn: reset_fn.0,
            next_token,
            reset_token,
            preserved_token,
        })
    }
}

impl Drop for RCallbackBackgroundProvider {
    fn drop(&mut self) {
        savvy::protect::release_from_preserved_list(self.next_token);
        savvy::protect::release_from_preserved_list(self.reset_token);
        if let Some(tok) = self.preserved_token.take() {
            savvy::protect::release_from_preserved_list(tok);
        }
    }
}

impl BackgroundProvider for RCallbackBackgroundProvider {
    fn num_points(&self) -> usize {
        self.num_points
    }

    fn num_layers(&self) -> usize {
        self.num_layers
    }

    fn next_tile(&mut self) -> Result<Option<TileMatrix>, String> {
        let func = FunctionSexp(self.next_tile_fn);
        let eval_res = func
            .call(FunctionArgs::new())
            .map_err(|e| stash_r_callback_error("next_tile_fn", e))?;
        let res_sexp = Sexp(eval_res.inner());
        if res_sexp.is_null() {
            return Ok(None);
        }

        if res_sexp.is_real() {
            let real_sexp = RealSexp::try_from(res_sexp)
                .map_err(|e| format!("RCallbackBackgroundProvider: {e}"))?;
            if real_sexp.is_empty() {
                return Ok(None);
            }
            let dims = real_sexp.get_dim().ok_or_else(|| {
                "RCallbackBackgroundProvider: next_tile_fn must return a matrix (missing dim)"
                    .to_string()
            })?;
            if dims.len() != 2 {
                return Err(
                    "RCallbackBackgroundProvider: next_tile_fn must return a 2-D matrix"
                        .to_string(),
                );
            }
            let nrow = dims[0].max(0) as usize;
            let ncol = dims[1].max(0) as usize;
            if nrow == 0 {
                return Ok(None);
            }
            if ncol != self.num_layers {
                return Err(format!(
                    "RCallbackBackgroundProvider: next_tile_fn returned a matrix with {} columns, expected {}",
                    ncol, self.num_layers
                ));
            }
            let data: Vec<f64> = real_sexp
                .as_slice()
                .iter()
                .map(|&v| if v.is_na() || v.is_nan() { f64::NAN } else { v })
                .collect();
            TileMatrix::new(nrow, ncol, data).map(Some)
        } else if res_sexp.is_integer() {
            let int_sexp = IntegerSexp::try_from(res_sexp)
                .map_err(|e| format!("RCallbackBackgroundProvider: {e}"))?;
            if int_sexp.is_empty() {
                return Ok(None);
            }
            let dims = int_sexp.get_dim().ok_or_else(|| {
                "RCallbackBackgroundProvider: next_tile_fn must return a matrix (missing dim)"
                    .to_string()
            })?;
            if dims.len() != 2 {
                return Err(
                    "RCallbackBackgroundProvider: next_tile_fn must return a 2-D matrix"
                        .to_string(),
                );
            }
            let nrow = dims[0].max(0) as usize;
            let ncol = dims[1].max(0) as usize;
            if nrow == 0 {
                return Ok(None);
            }
            if ncol != self.num_layers {
                return Err(format!(
                    "RCallbackBackgroundProvider: next_tile_fn returned a matrix with {} columns, expected {}",
                    ncol, self.num_layers
                ));
            }
            let data: Vec<f64> = int_sexp
                .as_slice()
                .iter()
                .map(|&v| if v.is_na() { f64::NAN } else { v as f64 })
                .collect();
            TileMatrix::new(nrow, ncol, data).map(Some)
        } else {
            Err(format!(
                "RCallbackBackgroundProvider: next_tile_fn returned unsupported type '{}'",
                res_sexp.get_human_readable_type_name()
            ))
        }
    }

    fn reset(&mut self) -> Result<(), String> {
        let func = FunctionSexp(self.reset_fn);
        let _ = func
            .call(FunctionArgs::new())
            .map_err(|e| stash_r_callback_error("reset_fn", e))?;
        Ok(())
    }
}

/// R-callback [`SpatialBackend`] backed by a lazy R raster object (`terrio_rast` / `SpatRaster`).
///
/// Streams horizontal row strips via `read_strip_fn(row_off_0based, nrows)` on demand
/// without loading full-raster pixel arrays into memory.
pub struct RStreamRasterBackend {
    rows: usize,
    cols: usize,
    nlyrs: usize,
    x_min: f64,
    y_min: f64,
    cell_size_x: f64,
    cell_size_y: f64,
    nodata: f64,
    crs_wkt: String,
    names: Vec<String>,
    read_strip_fn: savvy::ffi::SEXP,
    read_strip_token: savvy::ffi::SEXP,
    source_obj: Option<savvy::ffi::SEXP>,
    source_token: Option<savvy::ffi::SEXP>,
}

impl RStreamRasterBackend {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        rows: usize,
        cols: usize,
        nlyrs: usize,
        x_min: f64,
        y_min: f64,
        cell_size_x: f64,
        cell_size_y: f64,
        nodata: f64,
        crs_wkt: String,
        names: Vec<String>,
        read_strip_fn: Sexp,
        source_obj: Sexp,
    ) -> Result<Self, String> {
        if rows == 0 || cols == 0 || nlyrs == 0 {
            return Err("RStreamRasterBackend: rows, cols, and nlyrs must be > 0".to_string());
        }
        if names.len() != nlyrs {
            return Err(format!(
                "RStreamRasterBackend: expected {} layer names, got {}",
                nlyrs,
                names.len()
            ));
        }
        read_strip_fn.assert_function().map_err(|e| {
            format!("RStreamRasterBackend: read_strip_fn must be an R function: {e}")
        })?;
        let read_strip_token = savvy::protect::insert_to_preserved_list(read_strip_fn.0);
        let (source_obj_raw, source_token) = if source_obj.is_null() {
            (None, None)
        } else {
            (
                Some(source_obj.0),
                Some(savvy::protect::insert_to_preserved_list(source_obj.0)),
            )
        };

        Ok(Self {
            rows,
            cols,
            nlyrs,
            x_min,
            y_min,
            cell_size_x,
            cell_size_y,
            nodata: if nodata.is_finite() { nodata } else { -9999.0 },
            crs_wkt: crs_wkt.trim().to_string(),
            names,
            read_strip_fn: read_strip_fn.0,
            read_strip_token,
            source_obj: source_obj_raw,
            source_token,
        })
    }

    pub fn source_sexp(&self) -> Option<Sexp> {
        self.source_obj.map(Sexp)
    }

    pub fn clone_with_names(&self, names: Vec<String>) -> Result<Self, String> {
        if names.len() != self.nlyrs {
            return Err(format!(
                "Expected {} layer names, got {}",
                self.nlyrs,
                names.len()
            ));
        }
        let fn_sexp = Sexp(self.read_strip_fn);
        let src_sexp = self.source_obj.map(Sexp).unwrap_or_else(|| {
            // SAFETY: R_NilValue is represented via NullSexp
            Sexp(savvy::NullSexp.into())
        });
        Self::new(
            self.rows,
            self.cols,
            self.nlyrs,
            self.x_min,
            self.y_min,
            self.cell_size_x,
            self.cell_size_y,
            self.nodata,
            self.crs_wkt.clone(),
            names,
            fn_sexp,
            src_sexp,
        )
    }
}

impl Drop for RStreamRasterBackend {
    fn drop(&mut self) {
        savvy::protect::release_from_preserved_list(self.read_strip_token);
        if let Some(tok) = self.source_token.take() {
            savvy::protect::release_from_preserved_list(tok);
        }
    }
}

impl SpatialBackend for RStreamRasterBackend {
    fn backend_name(&self) -> &'static str {
        "r-stream"
    }

    fn nrows(&self) -> usize {
        self.rows
    }

    fn ncols(&self) -> usize {
        self.cols
    }

    fn nlyrs(&self) -> usize {
        self.nlyrs
    }

    fn extent(&self) -> [f64; 4] {
        [
            self.x_min,
            self.x_min + (self.cols as f64) * self.cell_size_x,
            self.y_min,
            self.y_min + (self.rows as f64) * self.cell_size_y,
        ]
    }

    fn resolution(&self) -> (f64, f64) {
        (self.cell_size_x, self.cell_size_y)
    }

    fn nodata(&self) -> f64 {
        self.nodata
    }

    fn is_in_memory(&self) -> bool {
        false
    }

    fn crs_wkt(&self) -> &str {
        &self.crs_wkt
    }

    fn layer_names(&self) -> Vec<String> {
        self.names.clone()
    }

    fn read_row_strip_col_major(&self, row_off: usize, nrows: usize) -> Result<Vec<f64>, String> {
        if row_off >= self.rows || nrows == 0 || row_off + nrows > self.rows {
            return Err(format!(
                "Invalid row strip [{}..{}) for raster with {} rows",
                row_off,
                row_off + nrows,
                self.rows
            ));
        }
        let mut args = FunctionArgs::new();
        args.add("row_off", savvy::OwnedIntegerSexp::try_from_scalar(row_off as i32).map_err(|e| format!("{e}"))?)
            .map_err(|e| format!("{e}"))?;
        args.add("nrows", savvy::OwnedIntegerSexp::try_from_scalar(nrows as i32).map_err(|e| format!("{e}"))?)
            .map_err(|e| format!("{e}"))?;

        let func = FunctionSexp(self.read_strip_fn);
        let eval_res = func
            .call(args)
            .map_err(|e| stash_r_callback_error("read_strip_fn", e))?;
        let res_sexp = Sexp(eval_res.inner());
        let expected = nrows * self.cols * self.nlyrs;
        let real_sexp = RealSexp::try_from(res_sexp)
            .map_err(|e| format!("RStreamRasterBackend: read_strip_fn must return double matrix: {e}"))?;
        let slice = real_sexp.as_slice();
        if slice.len() != expected {
            return Err(format!(
                "RStreamRasterBackend: read_strip_fn returned {} values, expected {}",
                slice.len(),
                expected
            ));
        }
        let check_nd = self.nodata.is_finite();
        let out: Vec<f64> = slice
            .iter()
            .map(|&v| {
                if v.is_na() || !v.is_finite() || (check_nd && (v - self.nodata).abs() <= 1e-12) {
                    f64::NAN
                } else {
                    v
                }
            })
            .collect();
        Ok(out)
    }

    fn extract_xy_col_major(
        &self,
        xs: &[f64],
        ys: &[f64],
        src_crs: Option<&str>,
    ) -> Result<Vec<f64>, String> {
        if xs.len() != ys.len() {
            return Err("x and y coordinate slices must have identical length".to_string());
        }
        if let Some(s) = src_crs.map(str::trim)
            && !s.is_empty()
            && !self.crs_wkt.is_empty()
            && !s.eq_ignore_ascii_case(&self.crs_wkt)
        {
            return Err(format!(
                "RStreamRasterBackend cannot reproject coordinates ('{}' -> '{}') in Rust directly",
                s, self.crs_wkt
            ));
        }
        let npts = xs.len();
        let nlyr = self.nlyrs;
        if npts == 0 {
            return Ok(Vec::new());
        }
        let mut out = vec![f64::NAN; npts * nlyr];
        let mut row_groups: std::collections::BTreeMap<usize, Vec<(usize, usize)>> =
            std::collections::BTreeMap::new();
        for (i, (&x, &y)) in xs.iter().zip(ys.iter()).enumerate() {
            if let Some((r, c)) = self.world_to_row_col(x, y) {
                row_groups.entry(r).or_default().push((i, c));
            }
        }
        for (r, pts) in row_groups {
            let strip = self.read_row_strip_col_major(r, 1)?;
            for (i, c) in pts {
                for j in 0..nlyr {
                    out[j * npts + i] = strip[j * self.cols + c];
                }
            }
        }
        Ok(out)
    }
}
