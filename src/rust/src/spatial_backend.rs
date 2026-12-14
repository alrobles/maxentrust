#![forbid(unsafe_code)]
//! Decoupled spatial raster backend seam (`SpatialBackend`).
//!
//! Abstracts multi-layer spatial raster metadata, row-strip streaming, and
//! coordinate extraction across:
//! - [`InMemorySpatialBackend`]: zero-dependency pure-Rust raster stack
//!   (always available, including `--no-default-features` WASM builds).
//! - `crate::spatial::RasterStack` (`#[cfg(feature = "terrio-fs")]`): pure-Rust
//!   GDAL/PROJ-free GeoTIFF/COG/ASCII/BIL/VRT engine backed by `terrio`.
//! - Future `#[cfg(feature = "rterrio-ffi")]` (`v1.0`): zero-vendor C-ABI bridge
//!   via `LinkingTo: rterrio` (`R_GetCCallable`).

/// Unified read/extract interface over an aligned multi-layer spatial raster stack.
pub trait SpatialBackend: Send + Sync {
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

    /// Coordinate Reference System string (WKT or authority code; empty if undefined).
    fn crs_wkt(&self) -> &str;

    /// Layer names in 0..`nlyrs` order.
    fn layer_names(&self) -> Vec<String>;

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

        Ok(Self {
            rows,
            cols,
            x_min,
            y_min,
            cell_size_x,
            cell_size_y,
            crs_wkt: crs_wkt.trim().to_string(),
            names: layer_names,
            layers,
        })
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

#[cfg(feature = "terrio-fs")]
impl SpatialBackend for crate::spatial::RasterStack {
    fn backend_name(&self) -> &'static str {
        "terrio-fs"
    }

    fn nrows(&self) -> usize {
        self.rows
    }

    fn ncols(&self) -> usize {
        self.cols
    }

    fn nlyrs(&self) -> usize {
        self.nlyr()
    }

    fn extent(&self) -> [f64; 4] {
        [self.x_min, self.x_max(), self.y_min, self.y_max()]
    }

    fn resolution(&self) -> (f64, f64) {
        (self.cell_size_x, self.cell_size_y)
    }

    fn crs_wkt(&self) -> &str {
        &self.crs_wkt
    }

    fn layer_names(&self) -> Vec<String> {
        self.names()
    }

    fn read_row_strip_col_major(&self, row_off: usize, nrows: usize) -> Result<Vec<f64>, String> {
        crate::spatial::RasterStack::read_row_strip_col_major(self, row_off, nrows)
    }

    fn extract_xy_col_major(
        &self,
        xs: &[f64],
        ys: &[f64],
        src_crs: Option<&str>,
    ) -> Result<Vec<f64>, String> {
        self.extract_xy_crs_col_major(xs, ys, src_crs)
    }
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

    #[cfg(feature = "terrio-fs")]
    #[test]
    fn raster_stack_spatial_backend_matches_in_memory_and_transforms_crs() {
        use crate::spatial::RasterStack;
        assert_send_sync::<RasterStack>();

        let l1 = vec![
            1.0,
            2.0,
            3.0,
            4.0,
            5.0,
            f64::NAN,
            7.0,
            8.0,
            9.0,
            10.0,
            11.0,
            12.0,
        ];
        let l2 = vec![
            101.0, 102.0, 103.0, 104.0, 105.0, 106.0, 107.0, 108.0, 109.0, 110.0, 111.0, 112.0,
        ];
        let stack = RasterStack::from_layers_row_major(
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

        assert!(!SpatialBackend::crs_wkt(&stack).is_empty());
        verify_backend_contract(&stack, "terrio-fs");

        // Verify polymorphic trait-object CRS-transforming extraction (Web Mercator -> EPSG:4326)
        // (-99.5 deg lon, 12.5 deg lat) in EPSG:3857 meters:
        let x_3857 = -99.5_f64 * 20_037_508.342_789_244 / 180.0;
        let lat_rad = 12.5_f64.to_radians();
        let y_3857 =
            ((std::f64::consts::FRAC_PI_4 + 0.5 * lat_rad).tan().ln()) * 6_378_137.0;
        let backend_ref: &dyn SpatialBackend = &stack;
        let ext_3857 = backend_ref
            .extract_xy_col_major(&[x_3857], &[y_3857], Some("EPSG:3857"))
            .unwrap();
        assert_eq!(ext_3857, vec![1.0, 101.0]);
    }
}
