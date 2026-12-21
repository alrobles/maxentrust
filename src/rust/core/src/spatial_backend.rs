#![forbid(unsafe_code)]
//! Decoupled spatial raster backend seam (`SpatialBackend`).
//!
//! Abstracts multi-layer spatial raster metadata, row-strip streaming, and
//! coordinate extraction across:
//! - [`InMemorySpatialBackend`]: zero-dependency pure-Rust raster stack
//!   (always available, including `--no-default-features` WASM builds) with
//!   native ESRI ASCII (`.asc`) I/O, cropping, and overview resampling.
//! - External R/CLI streaming backends (e.g. `terrio` / `terra` via R
//!   closures or native Rust wrappers).

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use crate::grid::{GridDim, GridFloatCore};

/// Unified read/extract interface over an aligned multi-layer spatial raster stack.
pub trait SpatialBackend {
    /// Short static identifier for the active spatial backend (e.g., `"in-memory"`, `"terrio-fs"`).
    fn backend_name(&self) -> &'static str;

    /// Number of raster rows (`> 0`).
    fn nrows(&self) -> usize;

    /// Number of raster columns (`> 0`).
    fn ncols(&self) -> usize;

    /// Number of aligned raster layers / bands (`> 0`).
    fn nlyrs(&self) -> usize;

    /// Total number of grid cells per layer (`nrows * ncols`).
    fn ncells(&self) -> usize {
        self.nrows() * self.ncols()
    }

    /// Spatial bounding box as `[xmin, xmax, ymin, ymax]`.
    fn extent(&self) -> [f64; 4];

    /// Pixel resolution `(cell_size_x, cell_size_y)` in CRS units.
    fn resolution(&self) -> (f64, f64);

    /// Declared nodata sentinel value (default `-9999.0`).
    fn nodata(&self) -> f64 {
        -9999.0
    }

    /// Whether all layers reside in memory (`false` for lazy / streamed backends).
    fn is_in_memory(&self) -> bool {
        true
    }

    /// Coordinate Reference System string (WKT or authority code; empty if undefined).
    fn crs_wkt(&self) -> &str;

    /// Layer names in 0..`nlyrs` order.
    fn layer_names(&self) -> Vec<String>;

    /// Map `(x, y)` world coordinates to `Some((row, col))` (0-based, top-down).
    fn world_to_row_col(&self, x: f64, y: f64) -> Option<(usize, usize)> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let [x_min, x_max, y_min, y_max] = self.extent();
        let (dx, dy) = self.resolution();
        let rows = self.nrows();
        let cols = self.ncols();
        if rows == 0 || cols == 0 || dx <= 0.0 || dy <= 0.0 {
            return None;
        }
        if x < x_min || x > x_max || y < y_min || y > y_max {
            return None;
        }
        let mut col = ((x - x_min) / dx).floor() as isize;
        let mut row = ((y_max - y) / dy).floor() as isize;
        if col == cols as isize && (x - x_max).abs() <= 1e-12 {
            col -= 1;
        }
        if row == rows as isize && (y - y_min).abs() <= 1e-12 {
            row -= 1;
        }
        if row >= 0 && (row as usize) < rows && col >= 0 && (col as usize) < cols {
            Some((row as usize, col as usize))
        } else {
            None
        }
    }

    /// Read a contiguous horizontal strip `[row_off, row_off + nrows)` across all layers,
    /// returning a column-major `(nrows * ncols) x nlyrs` buffer where each layer column
    /// is laid out in row-major order and nodata cells are normalized to `f64::NAN`.
    fn read_row_strip_col_major(&self, row_off: usize, nrows: usize) -> Result<Vec<f64>, String>;

    /// Sample all layers at world coordinates `(xs, ys)` (optionally expressed in `src_crs`),
    /// returning a column-major `xs.len() x nlyrs` buffer with `f64::NAN` for out-of-bounds
    /// or nodata locations.
    fn extract_xy_col_major(
        &self,
        xs: &[f64],
        ys: &[f64],
        src_crs: Option<&str>,
    ) -> Result<Vec<f64>, String>;

    /// Return 1-based row-major cell indices for all cells with finite values across every layer.
    fn valid_cells_1based(&self, strip_rows: usize) -> Result<Vec<i32>, String> {
        let rows = self.nrows();
        let cols = self.ncols();
        let nlyr = self.nlyrs();
        if nlyr == 0 {
            return Err("Raster has 0 layers".to_string());
        }
        let step = strip_rows.max(1);
        let mut out = Vec::new();
        let mut row_off = 0usize;
        while row_off < rows {
            let cur = step.min(rows - row_off);
            let raw = self.read_row_strip_col_major(row_off, cur)?;
            let strip_cells = cur * cols;
            let base = row_off * cols;
            for i in 0..strip_cells {
                let mut ok = true;
                for j in 0..nlyr {
                    if !raw[j * strip_cells + i].is_finite() {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    out.push((base + i + 1) as i32);
                }
            }
            row_off += cur;
        }
        Ok(out)
    }

    /// Map `(xs, ys)` coordinates to 1-based row-major cell indices (`None` if out of bounds,
    /// or if `valid_only` is `true` and any layer at that location is non-finite).
    fn cells_from_xy_1based(
        &self,
        xs: &[f64],
        ys: &[f64],
        valid_only: bool,
    ) -> Result<Vec<Option<i32>>, String> {
        if xs.len() != ys.len() {
            return Err("x and y coordinate slices must have identical length".to_string());
        }
        let npts = xs.len();
        let cols = self.ncols();
        if npts == 0 {
            return Ok(Vec::new());
        }
        let ext = if valid_only {
            Some(self.extract_xy_col_major(xs, ys, None)?)
        } else {
            None
        };
        let nlyr = self.nlyrs();
        let mut out = Vec::with_capacity(npts);
        for (i, (&x, &y)) in xs.iter().zip(ys.iter()).enumerate() {
            let Some((r, c)) = self.world_to_row_col(x, y) else {
                out.push(None);
                continue;
            };
            if let Some(ref vals) = ext {
                let mut ok = true;
                for j in 0..nlyr {
                    if !vals[j * npts + i].is_finite() {
                        ok = false;
                        break;
                    }
                }
                if !ok {
                    out.push(None);
                    continue;
                }
            }
            out.push(Some((r * cols + c + 1) as i32));
        }
        Ok(out)
    }
}

impl<T: SpatialBackend + ?Sized> SpatialBackend for Arc<T> {
    fn backend_name(&self) -> &'static str {
        (**self).backend_name()
    }
    fn nrows(&self) -> usize {
        (**self).nrows()
    }
    fn ncols(&self) -> usize {
        (**self).ncols()
    }
    fn nlyrs(&self) -> usize {
        (**self).nlyrs()
    }
    fn extent(&self) -> [f64; 4] {
        (**self).extent()
    }
    fn resolution(&self) -> (f64, f64) {
        (**self).resolution()
    }
    fn nodata(&self) -> f64 {
        (**self).nodata()
    }
    fn is_in_memory(&self) -> bool {
        (**self).is_in_memory()
    }
    fn crs_wkt(&self) -> &str {
        (**self).crs_wkt()
    }
    fn layer_names(&self) -> Vec<String> {
        (**self).layer_names()
    }
    fn world_to_row_col(&self, x: f64, y: f64) -> Option<(usize, usize)> {
        (**self).world_to_row_col(x, y)
    }
    fn read_row_strip_col_major(&self, row_off: usize, nrows: usize) -> Result<Vec<f64>, String> {
        (**self).read_row_strip_col_major(row_off, nrows)
    }
    fn extract_xy_col_major(
        &self,
        xs: &[f64],
        ys: &[f64],
        src_crs: Option<&str>,
    ) -> Result<Vec<f64>, String> {
        (**self).extract_xy_col_major(xs, ys, src_crs)
    }
}

impl<T: SpatialBackend + ?Sized> SpatialBackend for Rc<T> {
    fn backend_name(&self) -> &'static str {
        (**self).backend_name()
    }
    fn nrows(&self) -> usize {
        (**self).nrows()
    }
    fn ncols(&self) -> usize {
        (**self).ncols()
    }
    fn nlyrs(&self) -> usize {
        (**self).nlyrs()
    }
    fn extent(&self) -> [f64; 4] {
        (**self).extent()
    }
    fn resolution(&self) -> (f64, f64) {
        (**self).resolution()
    }
    fn nodata(&self) -> f64 {
        (**self).nodata()
    }
    fn is_in_memory(&self) -> bool {
        (**self).is_in_memory()
    }
    fn crs_wkt(&self) -> &str {
        (**self).crs_wkt()
    }
    fn layer_names(&self) -> Vec<String> {
        (**self).layer_names()
    }
    fn world_to_row_col(&self, x: f64, y: f64) -> Option<(usize, usize)> {
        (**self).world_to_row_col(x, y)
    }
    fn read_row_strip_col_major(&self, row_off: usize, nrows: usize) -> Result<Vec<f64>, String> {
        (**self).read_row_strip_col_major(row_off, nrows)
    }
    fn extract_xy_col_major(
        &self,
        xs: &[f64],
        ys: &[f64],
        src_crs: Option<&str>,
    ) -> Result<Vec<f64>, String> {
        (**self).extract_xy_col_major(xs, ys, src_crs)
    }
}

/// Pure-Rust, zero-dependency in-memory implementation of [`SpatialBackend`].
///
/// Available in every build configuration (including `--no-default-features` WASM targets).
#[derive(Debug, Clone)]
pub struct InMemorySpatialBackend {
    rows: usize,
    cols: usize,
    x_min: f64,
    y_min: f64,
    cell_size_x: f64,
    cell_size_y: f64,
    nodata: f64,
    crs_wkt: String,
    names: Vec<String>,
    /// Per-layer row-major buffers (`rows * cols` each), with nodata normalized to `f64::NAN`.
    layers: Vec<Vec<f64>>,
}

impl InMemorySpatialBackend {
    /// Construct an [`InMemorySpatialBackend`] from per-layer row-major cell buffers.
    ///
    /// Any cell equal to `nodata` (when `nodata` is finite) or non-finite (`NaN` / `±Inf`)
    /// is normalized to `f64::NAN`.
    #[allow(clippy::too_many_arguments)]
    pub fn from_layers_row_major(
        rows: usize,
        cols: usize,
        x_min: f64,
        y_min: f64,
        cell_size_x: f64,
        cell_size_y: f64,
        nodata: f64,
        crs_wkt: &str,
        layer_names: Vec<String>,
        layer_buffers: Vec<Vec<f64>>,
    ) -> Result<Self, String> {
        if rows == 0 || cols == 0 {
            return Err("Raster rows and cols must be > 0".to_string());
        }
        if !x_min.is_finite() || !y_min.is_finite() {
            return Err("Raster x_min and y_min must be finite".to_string());
        }
        if !cell_size_x.is_finite()
            || !cell_size_y.is_finite()
            || cell_size_x <= 0.0
            || cell_size_y <= 0.0
        {
            return Err("Raster cell_size_x and cell_size_y must be finite and > 0".to_string());
        }
        if layer_buffers.is_empty() || layer_buffers.len() != layer_names.len() {
            return Err(
                "layer_names and layer_buffers must be non-empty and match in length".to_string(),
            );
        }

        let expected = rows
            .checked_mul(cols)
            .ok_or_else(|| "Raster dimensions overflow usize".to_string())?;
        let check_nodata = nodata.is_finite();
        let mut layers = Vec::with_capacity(layer_buffers.len());
        for (name, mut buf) in layer_names.iter().zip(layer_buffers.into_iter()) {
            if buf.len() != expected {
                return Err(format!(
                    "Layer '{}' has {} cells, expected {}",
                    name,
                    buf.len(),
                    expected
                ));
            }
            for v in &mut buf {
                if !v.is_finite() || (check_nodata && (*v - nodata).abs() <= 1e-12) {
                    *v = f64::NAN;
                }
            }
            layers.push(buf);
        }

        let out_nodata = if nodata.is_finite() { nodata } else { -9999.0 };
        Ok(Self {
            rows,
            cols,
            x_min,
            y_min,
            cell_size_x,
            cell_size_y,
            nodata: out_nodata,
            crs_wkt: crs_wkt.trim().to_string(),
            names: layer_names,
            layers,
        })
    }

    /// Replace layer names in-place.
    pub fn set_names(&mut self, names: Vec<String>) -> Result<(), String> {
        if names.len() != self.layers.len() {
            return Err(format!(
                "Expected {} layer names, got {}",
                self.layers.len(),
                names.len()
            ));
        }
        self.names = names;
        Ok(())
    }

    /// Set the CRS WKT / authority string in-place.
    pub fn set_crs(&mut self, crs_wkt: &str) {
        self.crs_wkt = crs_wkt.trim().to_string();
    }

    /// Open one or more aligned ESRI ASCII Grid (`.asc`) files into an [`InMemorySpatialBackend`].
    pub fn open_asc_files(paths: &[String]) -> Result<Self, String> {
        let bands = vec![1usize; paths.len()];
        let names: Vec<String> = paths
            .iter()
            .map(|p| {
                Path::new(p)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("layer")
                    .to_string()
            })
            .collect();
        Self::open_asc_bands(paths, &bands, &names)
    }

    /// Open specific 1-based bands (`1` for `.asc`) from aligned ESRI ASCII Grid files.
    pub fn open_asc_bands(
        paths: &[String],
        bands_1based: &[usize],
        names: &[String],
    ) -> Result<Self, String> {
        if paths.is_empty() {
            return Err("At least one raster file path is required".to_string());
        }
        if paths.len() != bands_1based.len() || paths.len() != names.len() {
            return Err(
                "paths, bands_1based, and names must have identical length".to_string(),
            );
        }
        let mut ref_dim: Option<GridDim> = None;
        let mut nodata = -9999.0_f64;
        let mut layers = Vec::with_capacity(paths.len());
        for (idx, (path, &band)) in paths.iter().zip(bands_1based.iter()).enumerate() {
            if band != 1 {
                return Err(format!(
                    "ESRI ASCII grid '{}' only has 1 band (requested band {})",
                    path, band
                ));
            }
            let gf = GridFloatCore::read_asc(path)?;
            if idx == 0 {
                ref_dim = Some(gf.dimension);
                nodata = gf.nodata_value as f64;
            } else if let Some(d0) = ref_dim {
                let d = gf.dimension;
                let tol = 1e-6 * d0.cellsize.max(1.0);
                if d.nrows != d0.nrows
                    || d.ncols != d0.ncols
                    || (d.xll - d0.xll).abs() > tol
                    || (d.yll - d0.yll).abs() > tol
                    || (d.cellsize - d0.cellsize).abs() > tol
                {
                    return Err(format!(
                        "Grid '{}' does not match reference grid dimensions/extent",
                        path
                    ));
                }
            }
            let nd = gf.nodata_value;
            let buf: Vec<f64> = gf
                .data
                .into_iter()
                .map(|v| {
                    if !v.is_finite() || (v - nd).abs() <= 1e-6 {
                        f64::NAN
                    } else {
                        v as f64
                    }
                })
                .collect();
            layers.push(buf);
        }
        let d0 = ref_dim.unwrap();
        Self::from_layers_row_major(
            d0.nrows as usize,
            d0.ncols as usize,
            d0.xll,
            d0.yll,
            d0.cellsize,
            d0.cellsize,
            nodata,
            "",
            names.to_vec(),
            layers,
        )
    }

    /// Write a single-layer [`InMemorySpatialBackend`] to an ESRI ASCII Grid (`.asc`) file.
    pub fn write_asc_file(&self, path: &str) -> Result<(), String> {
        if self.layers.len() != 1 {
            return Err(format!(
                "ESRI ASCII Grid (.asc) supports only single-layer rasters, got {} layers",
                self.layers.len()
            ));
        }
        let max_cs = self.cell_size_x.max(self.cell_size_y);
        if (self.cell_size_x - self.cell_size_y).abs() > 1e-6 * max_cs {
            return Err(format!(
                "ESRI ASCII Grid requires square cells (got res = ({}, {}))",
                self.cell_size_x, self.cell_size_y
            ));
        }
        let nd_f32 = if self.nodata.is_finite() {
            self.nodata as f32
        } else {
            -9999.0_f32
        };
        let dim = GridDim::new(
            self.rows as i32,
            self.cols as i32,
            self.x_min,
            self.y_min,
            self.cell_size_x,
        );
        let data: Vec<f32> = self.layers[0]
            .iter()
            .map(|&v| if v.is_finite() { v as f32 } else { nd_f32 })
            .collect();
        let gf = GridFloatCore {
            data,
            dimension: dim,
            nodata_value: nd_f32,
            name: self.names[0].clone(),
            interpolate_samples: false,
        };
        gf.write_asc(path, true)
    }

    /// Crop this [`InMemorySpatialBackend`] to `[xmin, xmax] x [ymin, ymax]`.
    pub fn crop(&self, xmin: f64, xmax: f64, ymin: f64, ymax: f64) -> Result<Self, String> {
        crop_spatial_backend(self, xmin, xmax, ymin, ymax)
    }

    /// Map `(x, y)` world coordinates to `Some((row, col))` (0-based, top-down).
    pub fn world_to_row_col(&self, x: f64, y: f64) -> Option<(usize, usize)> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let x_max = self.x_min + (self.cols as f64) * self.cell_size_x;
        let y_max = self.y_min + (self.rows as f64) * self.cell_size_y;
        if x < self.x_min || x > x_max || y < self.y_min || y > y_max {
            return None;
        }
        let mut col = ((x - self.x_min) / self.cell_size_x).floor() as isize;
        let mut row = ((y_max - y) / self.cell_size_y).floor() as isize;
        if col == self.cols as isize && (x - x_max).abs() <= 1e-12 {
            col -= 1;
        }
        if row == self.rows as isize && (y - self.y_min).abs() <= 1e-12 {
            row -= 1;
        }
        if row >= 0 && (row as usize) < self.rows && col >= 0 && (col as usize) < self.cols {
            Some((row as usize, col as usize))
        } else {
            None
        }
    }
}

impl SpatialBackend for InMemorySpatialBackend {
    fn backend_name(&self) -> &'static str {
        "in-memory"
    }

    fn nrows(&self) -> usize {
        self.rows
    }

    fn ncols(&self) -> usize {
        self.cols
    }

    fn nlyrs(&self) -> usize {
        self.layers.len()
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
        let strip_cells = nrows * self.cols;
        let start = row_off * self.cols;
        let end = start + strip_cells;
        let nlyr = self.layers.len();
        let mut out = vec![f64::NAN; strip_cells * nlyr];
        for (j, layer) in self.layers.iter().enumerate() {
            out[j * strip_cells..(j + 1) * strip_cells].copy_from_slice(&layer[start..end]);
        }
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
                "InMemorySpatialBackend does not reproject coordinates ('{}' -> '{}'); supply coordinates in raster CRS or enable 'terrio-fs'",
                s, self.crs_wkt
            ));
        }
        let npts = xs.len();
        let nlyr = self.layers.len();
        if npts == 0 {
            return Ok(Vec::new());
        }
        let mut out = vec![f64::NAN; npts * nlyr];
        for (i, (&x, &y)) in xs.iter().zip(ys.iter()).enumerate() {
            if let Some((r, c)) = self.world_to_row_col(x, y) {
                let cell = r * self.cols + c;
                for (j, layer) in self.layers.iter().enumerate() {
                    out[j * npts + i] = layer[cell];
                }
            }
        }
        Ok(out)
    }
}

/// Crop any [`SpatialBackend`] to `[xmin, xmax] x [ymin, ymax]`, reading only the
/// overlapping row strip from the underlying backend.
pub fn crop_spatial_backend(
    backend: &dyn SpatialBackend,
    xmin: f64,
    xmax: f64,
    ymin: f64,
    ymax: f64,
) -> Result<InMemorySpatialBackend, String> {
    if !xmin.is_finite() || !xmax.is_finite() || !ymin.is_finite() || !ymax.is_finite() {
        return Err("Crop bounds must be finite".to_string());
    }
    if xmin >= xmax || ymin >= ymax {
        return Err("Crop extent must have xmin < xmax and ymin < ymax".to_string());
    }
    let [bx_min, bx_max, by_min, by_max] = backend.extent();
    let (dx, dy) = backend.resolution();
    let rows = backend.nrows();
    let cols = backend.ncols();
    let nlyr = backend.nlyrs();

    let clamp_xmin = xmin.max(bx_min);
    let clamp_xmax = xmax.min(bx_max);
    let clamp_ymin = ymin.max(by_min);
    let clamp_ymax = ymax.min(by_max);
    if clamp_xmin >= clamp_xmax || clamp_ymin >= clamp_ymax {
        return Err("Crop extent does not overlap raster extent".to_string());
    }

    let eps = 1e-9;
    let col_start = (((clamp_xmin - bx_min) / dx) + eps).floor().max(0.0) as usize;
    let col_end = ((((clamp_xmax - bx_min) / dx) - eps).ceil() as usize).min(cols);
    let row_start = (((by_max - clamp_ymax) / dy) + eps).floor().max(0.0) as usize;
    let row_end = ((((by_max - clamp_ymin) / dy) - eps).ceil() as usize).min(rows);

    if col_start >= col_end || row_start >= row_end {
        return Err("Crop extent does not overlap any raster cells".to_string());
    }

    let out_rows = row_end - row_start;
    let out_cols = col_end - col_start;
    let strip = backend.read_row_strip_col_major(row_start, out_rows)?;
    let strip_cells = out_rows * cols;
    let out_cells = out_rows * out_cols;

    let mut layers = Vec::with_capacity(nlyr);
    for j in 0..nlyr {
        let src_col = &strip[j * strip_cells..(j + 1) * strip_cells];
        let mut buf = Vec::with_capacity(out_cells);
        for r in 0..out_rows {
            let row_slice = &src_col[r * cols + col_start..r * cols + col_end];
            buf.extend_from_slice(row_slice);
        }
        layers.push(buf);
    }

    let out_xmin = bx_min + (col_start as f64) * dx;
    let out_ymin = by_max - (row_end as f64) * dy;

    InMemorySpatialBackend::from_layers_row_major(
        out_rows,
        out_cols,
        out_xmin,
        out_ymin,
        dx,
        dy,
        backend.nodata(),
        backend.crs_wkt(),
        backend.layer_names(),
        layers,
    )
}

/// Generate a downsampled preview [`InMemorySpatialBackend`] whose longest axis
/// is at most `max_dim` pixels, preserving the exact spatial extent and CRS.
pub fn preview_spatial_backend(
    backend: &dyn SpatialBackend,
    max_dim: usize,
    method: &str,
) -> Result<InMemorySpatialBackend, String> {
    if max_dim < 1 {
        return Err("max_dim must be >= 1".to_string());
    }
    let method_lc = method.trim().to_ascii_lowercase();
    let use_nearest = match method_lc.as_str() {
        "nearest" | "near" => true,
        "bilinear" | "" | "cubic" | "cubicspline" | "lanczos" | "average" | "rms" | "mode" => {
            false
        }
        other => {
            return Err(format!("Unsupported preview resampling method '{other}'"));
        }
    };

    let rows = backend.nrows();
    let cols = backend.ncols();
    let nlyr = backend.nlyrs();
    let [x_min, x_max, y_min, y_max] = backend.extent();
    let (dx, dy) = backend.resolution();
    let raw = backend.read_row_strip_col_major(0, rows)?;
    let ncells = rows * cols;

    if rows <= max_dim && cols <= max_dim {
        let mut layers = Vec::with_capacity(nlyr);
        for j in 0..nlyr {
            layers.push(raw[j * ncells..(j + 1) * ncells].to_vec());
        }
        return InMemorySpatialBackend::from_layers_row_major(
            rows,
            cols,
            x_min,
            y_min,
            dx,
            dy,
            backend.nodata(),
            backend.crs_wkt(),
            backend.layer_names(),
            layers,
        );
    }

    let (out_rows, out_cols) = if cols >= rows {
        let oc = max_dim;
        let or = (((rows as f64) * (max_dim as f64) / (cols as f64)).round() as usize).max(1);
        (or, oc)
    } else {
        let or = max_dim;
        let oc = (((cols as f64) * (max_dim as f64) / (rows as f64)).round() as usize).max(1);
        (or, oc)
    };

    let out_dx = (x_max - x_min) / (out_cols as f64);
    let out_dy = (y_max - y_min) / (out_rows as f64);
    let out_cells = out_rows * out_cols;
    let mut layers = Vec::with_capacity(nlyr);

    for j in 0..nlyr {
        let src = &raw[j * ncells..(j + 1) * ncells];
        let mut dst = vec![f64::NAN; out_cells];
        for or_idx in 0..out_rows {
            let fy = ((or_idx as f64 + 0.5) * (rows as f64) / (out_rows as f64)) - 0.5;
            for oc_idx in 0..out_cols {
                let fx = ((oc_idx as f64 + 0.5) * (cols as f64) / (out_cols as f64)) - 0.5;
                if use_nearest {
                    let sr = (fy.round() as isize).clamp(0, (rows - 1) as isize) as usize;
                    let sc = (fx.round() as isize).clamp(0, (cols - 1) as isize) as usize;
                    dst[or_idx * out_cols + oc_idx] = src[sr * cols + sc];
                } else {
                    let r0 = (fy.floor() as isize).clamp(0, (rows - 1) as isize) as usize;
                    let c0 = (fx.floor() as isize).clamp(0, (cols - 1) as isize) as usize;
                    let r1 = (r0 + 1).min(rows - 1);
                    let c1 = (c0 + 1).min(cols - 1);
                    let wy = (fy - (r0 as f64)).clamp(0.0, 1.0);
                    let wx = (fx - (c0 as f64)).clamp(0.0, 1.0);
                    let samples = [
                        (src[r0 * cols + c0], (1.0 - wy) * (1.0 - wx)),
                        (src[r0 * cols + c1], (1.0 - wy) * wx),
                        (src[r1 * cols + c0], wy * (1.0 - wx)),
                        (src[r1 * cols + c1], wy * wx),
                    ];
                    let mut wsum = 0.0;
                    let mut vsum = 0.0;
                    for &(val, w) in &samples {
                        if val.is_finite() && w > 0.0 {
                            wsum += w;
                            vsum += val * w;
                        }
                    }
                    if wsum > 0.0 {
                        dst[or_idx * out_cols + oc_idx] = vsum / wsum;
                    } else {
                        let sr = (fy.round() as isize).clamp(0, (rows - 1) as isize) as usize;
                        let sc = (fx.round() as isize).clamp(0, (cols - 1) as isize) as usize;
                        dst[or_idx * out_cols + oc_idx] = src[sr * cols + sc];
                    }
                }
            }
        }
        layers.push(dst);
    }

    InMemorySpatialBackend::from_layers_row_major(
        out_rows,
        out_cols,
        x_min,
        y_min,
        out_dx,
        out_dy,
        backend.nodata(),
        backend.crs_wkt(),
        backend.layer_names(),
        layers,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send_sync<T: Send + Sync>() {}

    fn verify_backend_contract(backend: &dyn SpatialBackend, expected_name: &'static str) {
        assert_eq!(backend.backend_name(), expected_name);
        assert_eq!(backend.nrows(), 3);
        assert_eq!(backend.ncols(), 4);
        assert_eq!(backend.nlyrs(), 2);
        assert_eq!(backend.ncells(), 12);
        assert_eq!(backend.extent(), [-100.0, -96.0, 10.0, 13.0]);
        assert_eq!(backend.resolution(), (1.0, 1.0));
        assert_eq!(
            backend.layer_names(),
            vec!["bio1".to_string(), "bio12".to_string()]
        );

        // Strip [1..3): rows 1 and 2 -> 8 cells x 2 layers in column-major order
        let strip = backend.read_row_strip_col_major(1, 2).unwrap();
        assert_eq!(strip.len(), 16);
        // Row 1 layer 0: [5.0, NaN (nodata), 7.0, 8.0], Row 2 layer 0: [9.0, 10.0, 11.0, 12.0]
        assert_eq!(strip[0], 5.0);
        assert!(strip[1].is_nan());
        assert_eq!(strip[2], 7.0);
        assert_eq!(strip[7], 12.0);
        // Row 1 layer 1: [105.0, 106.0, 107.0, 108.0]
        assert_eq!(strip[8], 105.0);
        assert_eq!(strip[9], 106.0);
        assert_eq!(strip[15], 112.0);

        // Invalid strip bounds rejected
        assert!(backend.read_row_strip_col_major(3, 1).is_err());
        assert!(backend.read_row_strip_col_major(2, 2).is_err());
        assert!(backend.read_row_strip_col_major(0, 0).is_err());

        // Point extraction:
        // pt 0: (-99.5, 12.5) -> row 0, col 0 -> (1.0, 101.0)
        // pt 1: (-98.5, 11.5) -> row 1, col 1 -> (NaN, 106.0)
        // pt 2: (-96.0, 10.0) -> outer SE boundary -> clamps to row 2, col 3 -> (12.0, 112.0)
        // pt 3: (-105.0, 50.0) -> out of bounds -> (NaN, NaN)
        let xs = [-99.5, -98.5, -96.0, -105.0];
        let ys = [12.5, 11.5, 10.0, 50.0];
        let ext = backend.extract_xy_col_major(&xs, &ys, None).unwrap();
        assert_eq!(ext.len(), 8);
        assert_eq!(ext[0], 1.0);
        assert!(ext[1].is_nan());
        assert_eq!(ext[2], 12.0);
        assert!(ext[3].is_nan());
        assert_eq!(ext[4], 101.0);
        assert_eq!(ext[5], 106.0);
        assert_eq!(ext[6], 112.0);
        assert!(ext[7].is_nan());
    }

    #[test]
    fn in_memory_spatial_backend_satisfies_contract() {
        assert_send_sync::<InMemorySpatialBackend>();
        let l1 = vec![
            1.0, 2.0, 3.0, 4.0, // row 0
            5.0, -9999.0, 7.0, 8.0, // row 1 (col 1 is nodata)
            9.0, 10.0, 11.0, 12.0, // row 2
        ];
        let l2 = vec![
            101.0, 102.0, 103.0, 104.0, // row 0
            105.0, 106.0, 107.0, 108.0, // row 1
            109.0, 110.0, 111.0, 112.0, // row 2
        ];
        let mem = InMemorySpatialBackend::from_layers_row_major(
            3,
            4,
            -100.0,
            10.0,
            1.0,
            1.0,
            -9999.0,
            "EPSG:4326",
            vec!["bio1".to_string(), "bio12".to_string()],
            vec![l1, l2],
        )
        .unwrap();

        assert_eq!(mem.crs_wkt(), "EPSG:4326");
        verify_backend_contract(&mem, "in-memory");

        // Matching CRS succeeds, mismatched CRS errors cleanly without panicking
        let ok_same = mem
            .extract_xy_col_major(&[-99.5], &[12.5], Some("epsg:4326"))
            .unwrap();
        assert_eq!(ok_same, vec![1.0, 101.0]);
        assert!(
            mem.extract_xy_col_major(&[-99.5], &[12.5], Some("EPSG:3857"))
                .is_err()
        );
    }

    #[test]
    fn crop_and_preview_work_pure_rust() {
        let l1: Vec<f64> = (1..=16).map(|v| v as f64).collect();
        let mem = InMemorySpatialBackend::from_layers_row_major(
            4,
            4,
            0.0,
            0.0,
            1.0,
            1.0,
            -9999.0,
            "EPSG:4326",
            vec!["bio1".to_string()],
            vec![l1],
        )
        .unwrap();

        let cropped = mem.crop(1.0, 3.0, 1.0, 3.0).unwrap();
        assert_eq!(cropped.nrows(), 2);
        assert_eq!(cropped.ncols(), 2);
        assert_eq!(cropped.extent(), [1.0, 3.0, 1.0, 3.0]);
        assert_eq!(
            cropped.read_row_strip_col_major(0, 2).unwrap(),
            vec![6.0, 7.0, 10.0, 11.0]
        );
        assert!(mem.crop(10.0, 12.0, 10.0, 12.0).is_err());

        let prev = preview_spatial_backend(&mem, 2, "bilinear").unwrap();
        assert_eq!(prev.nrows(), 2);
        assert_eq!(prev.ncols(), 2);
        assert_eq!(prev.extent(), [0.0, 4.0, 0.0, 4.0]);
    }
}
