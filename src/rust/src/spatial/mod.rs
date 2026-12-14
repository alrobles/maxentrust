//! Pure-Rust GDAL-free spatial raster engine backed by `terrio`.
//!
//! Provides [`RasterStack`], a multi-layer lazy or in-memory raster stack
//! analogous to `terra::SpatRaster` and `maxentcpp`'s `Grid<float>` +
//! `GridDimension`, without linking `libgdal` or `libproj`.

use std::path::Path;
use std::sync::{Arc, Mutex};
use terrio::{
    DataType, FloatReadOptions, LazyRaster, Raster, RasterDataset, RasterWriteOptions,
    ResampledReadOptions, VectorOpenOptions, Window,
    formats::RasterDriver,
    ops::{overview::OverviewSelection, translate::OpenedRaster},
    raster::{CrsInfo, RasterData},
};

#[derive(Clone)]
pub enum LayerBacking {
    Lazy {
        path: String,
        reader: Arc<Mutex<LazyRaster>>,
        band_1based: usize,
        name: String,
    },
    Memory {
        dataset: RasterDataset,
        band_1based: usize,
        name: String,
    },
}

#[derive(Clone)]
pub struct RasterStack {
    pub rows: usize,
    pub cols: usize,
    pub x_min: f64,
    pub y_min: f64,
    pub cell_size_x: f64,
    pub cell_size_y: f64,
    pub nodata: f64,
    pub crs_wkt: String,
    pub layers: Vec<LayerBacking>,
}

impl RasterStack {
    fn band_desc_or_default(
        meta: &[terrio::BandMetadata],
        band_1based: usize,
        nbands: usize,
        stem: &str,
    ) -> String {
        if let Some(desc) = meta
            .get(band_1based.saturating_sub(1))
            .and_then(|m| m.description.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return desc.to_string();
        }
        if nbands == 1 {
            stem.to_string()
        } else {
            format!("{}_{}", stem, band_1based)
        }
    }

    /// Open one or more raster files (GeoTIFF, COG, ESRI ASCII `.asc`, BIL, VRT, etc.)
    /// into an aligned multi-layer [`RasterStack`].
    pub fn open_files(paths: &[String]) -> Result<Self, String> {
        if paths.is_empty() {
            return Err("At least one raster file path is required".to_string());
        }

        let mut rows = 0usize;
        let mut cols = 0usize;
        let mut x_min = 0.0f64;
        let mut y_min = 0.0f64;
        let mut cell_size_x = 0.0f64;
        let mut cell_size_y = 0.0f64;
        let mut nodata = -9999.0f64;
        let mut crs_wkt = String::new();
        let mut layers = Vec::new();

        for (idx, path) in paths.iter().enumerate() {
            let stem = Path::new(path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("layer")
                .to_string();

            let opened = terrio::open_raster_lazy_or_whole(path)
                .map_err(|e| format!("Failed to open raster '{}': {}", path, e))?;

            match opened {
                OpenedRaster::Lazy(lazy) => {
                    let (r, c, xm, ym, csx, csy, nd, wkt, nbands) = Self::inspect_lazy(&lazy);
                    if idx == 0 {
                        rows = r;
                        cols = c;
                        x_min = xm;
                        y_min = ym;
                        cell_size_x = csx;
                        cell_size_y = csy;
                        nodata = nd;
                        crs_wkt = wkt;
                    } else {
                        Self::check_alignment(
                            path,
                            rows,
                            cols,
                            x_min,
                            y_min,
                            cell_size_x,
                            cell_size_y,
                            &crs_wkt,
                            r,
                            c,
                            xm,
                            ym,
                            csx,
                            csy,
                            &wkt,
                        )?;
                        if crs_wkt.trim().is_empty() && !wkt.trim().is_empty() {
                            crs_wkt = wkt;
                        }
                    }
                    let band_names: Vec<String> = (1..=nbands)
                        .map(|b| Self::band_desc_or_default(lazy.band_metadata(), b, nbands, &stem))
                        .collect();
                    let shared_reader = Arc::new(Mutex::new(lazy));
                    for (b, lname) in (1..=nbands).zip(band_names) {
                        layers.push(LayerBacking::Lazy {
                            path: path.clone(),
                            reader: Arc::clone(&shared_reader),
                            band_1based: b,
                            name: lname,
                        });
                    }
                }
                OpenedRaster::Whole(boxed_ds) => {
                    let ds = *boxed_ds;
                    let r = ds.raster.rows;
                    let c = ds.raster.cols;
                    let xm = ds.raster.x_min;
                    let ym = ds.raster.y_min;
                    let csx = ds.raster.cell_size_x;
                    let csy = ds.raster.cell_size_y;
                    let nd = ds.nodata().unwrap_or(ds.raster.nodata);
                    let wkt = ds.crs().to_wkt().unwrap_or_default();
                    let nbands = ds.band_count().max(1);

                    if idx == 0 {
                        rows = r;
                        cols = c;
                        x_min = xm;
                        y_min = ym;
                        cell_size_x = csx;
                        cell_size_y = csy;
                        nodata = nd;
                        crs_wkt = wkt;
                    } else {
                        Self::check_alignment(
                            path,
                            rows,
                            cols,
                            x_min,
                            y_min,
                            cell_size_x,
                            cell_size_y,
                            &crs_wkt,
                            r,
                            c,
                            xm,
                            ym,
                            csx,
                            csy,
                            &wkt,
                        )?;
                        if crs_wkt.trim().is_empty() && !wkt.trim().is_empty() {
                            crs_wkt = wkt;
                        }
                    }

                    if nbands == 1 {
                        let lname = Self::band_desc_or_default(&ds.band_metadata, 1, 1, &stem);
                        layers.push(LayerBacking::Memory {
                            dataset: ds,
                            band_1based: 1,
                            name: lname,
                        });
                    } else {
                        // Extract single-band in-memory datasets per band
                        for b in 1..=nbands {
                            let lname =
                                Self::band_desc_or_default(&ds.band_metadata, b, nbands, &stem);
                            let win = Window::new(0, 0, c, r);
                            let opts = FloatReadOptions {
                                bands: vec![b],
                                overview: None,
                                unscale: true,
                            };
                            let vals = ds
                                .read_window_f64(win, &opts)
                                .map_err(|e| format!("Band read failed on '{}': {}", path, e))?;
                            let single_ds = Self::build_memory_dataset(
                                r,
                                c,
                                xm,
                                ym,
                                csx,
                                csy,
                                nd,
                                &ds.raster.crs,
                                vals,
                            );
                            layers.push(LayerBacking::Memory {
                                dataset: single_ds,
                                band_1based: 1,
                                name: lname,
                            });
                        }
                    }
                }
            }
        }

        Ok(Self {
            rows,
            cols,
            x_min,
            y_min,
            cell_size_x,
            cell_size_y,
            nodata,
            crs_wkt,
            layers,
        })
    }

    /// Open specific 1-based bands from one or more aligned raster files in the exact
    /// requested order, sharing `LazyRaster` handles across bands from the same file
    /// and assigning explicit `layer_names` (when non-empty).
    pub fn open_bands(
        paths: &[String],
        bands_1based: &[usize],
        layer_names: &[String],
    ) -> Result<Self, String> {
        if paths.is_empty() {
            return Err("At least one raster file path is required".to_string());
        }
        if paths.len() != bands_1based.len() {
            return Err(format!(
                "paths length ({}) must match bands_1based length ({})",
                paths.len(),
                bands_1based.len()
            ));
        }
        if !layer_names.is_empty() && layer_names.len() != paths.len() {
            return Err(format!(
                "layer_names length ({}) must match paths length ({})",
                layer_names.len(),
                paths.len()
            ));
        }

        enum CachedSource {
            Lazy {
                reader: Arc<Mutex<LazyRaster>>,
                nbands: usize,
                band_descs: Vec<String>,
            },
            Whole {
                ds: Arc<RasterDataset>,
                rows: usize,
                cols: usize,
                x_min: f64,
                y_min: f64,
                csx: f64,
                csy: f64,
                nodata: f64,
                nbands: usize,
                band_descs: Vec<String>,
            },
        }

        let mut cache: std::collections::HashMap<String, CachedSource> =
            std::collections::HashMap::new();
        let mut rows = 0usize;
        let mut cols = 0usize;
        let mut x_min = 0.0f64;
        let mut y_min = 0.0f64;
        let mut cell_size_x = 0.0f64;
        let mut cell_size_y = 0.0f64;
        let mut nodata = -9999.0f64;
        let mut crs_wkt = String::new();
        let mut initialized = false;
        let mut layers = Vec::with_capacity(paths.len());

        for i in 0..paths.len() {
            let path = &paths[i];
            let band = bands_1based[i];
            if band == 0 {
                return Err(format!(
                    "Band index must be >= 1 (1-based), got 0 for '{}'",
                    path
                ));
            }

            if !cache.contains_key(path) {
                let stem = Path::new(path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("layer")
                    .to_string();
                let opened = terrio::open_raster_lazy_or_whole(path)
                    .map_err(|e| format!("Failed to open raster '{}': {}", path, e))?;
                match opened {
                    OpenedRaster::Lazy(lazy) => {
                        let (r, c, xm, ym, csx, csy, nd, wkt, nbands) = Self::inspect_lazy(&lazy);
                        if !initialized {
                            rows = r;
                            cols = c;
                            x_min = xm;
                            y_min = ym;
                            cell_size_x = csx;
                            cell_size_y = csy;
                            nodata = nd;
                            crs_wkt = wkt;
                            initialized = true;
                        } else {
                            Self::check_alignment(
                                path,
                                rows,
                                cols,
                                x_min,
                                y_min,
                                cell_size_x,
                                cell_size_y,
                                &crs_wkt,
                                r,
                                c,
                                xm,
                                ym,
                                csx,
                                csy,
                                &wkt,
                            )?;
                            if crs_wkt.trim().is_empty() && !wkt.trim().is_empty() {
                                crs_wkt = wkt;
                            }
                        }
                        let band_descs: Vec<String> = (1..=nbands)
                            .map(|b| {
                                Self::band_desc_or_default(lazy.band_metadata(), b, nbands, &stem)
                            })
                            .collect();
                        cache.insert(
                            path.clone(),
                            CachedSource::Lazy {
                                reader: Arc::new(Mutex::new(lazy)),
                                nbands,
                                band_descs,
                            },
                        );
                    }
                    OpenedRaster::Whole(boxed_ds) => {
                        let ds = *boxed_ds;
                        let r = ds.raster.rows;
                        let c = ds.raster.cols;
                        let xm = ds.raster.x_min;
                        let ym = ds.raster.y_min;
                        let csx = ds.raster.cell_size_x;
                        let csy = ds.raster.cell_size_y;
                        let nd = ds.nodata().unwrap_or(ds.raster.nodata);
                        let wkt = ds.crs().to_wkt().unwrap_or_default();
                        let nbands = ds.band_count().max(1);
                        if !initialized {
                            rows = r;
                            cols = c;
                            x_min = xm;
                            y_min = ym;
                            cell_size_x = csx;
                            cell_size_y = csy;
                            nodata = nd;
                            crs_wkt = wkt;
                            initialized = true;
                        } else {
                            Self::check_alignment(
                                path,
                                rows,
                                cols,
                                x_min,
                                y_min,
                                cell_size_x,
                                cell_size_y,
                                &crs_wkt,
                                r,
                                c,
                                xm,
                                ym,
                                csx,
                                csy,
                                &wkt,
                            )?;
                            if crs_wkt.trim().is_empty() && !wkt.trim().is_empty() {
                                crs_wkt = wkt;
                            }
                        }
                        let band_descs: Vec<String> = (1..=nbands)
                            .map(|b| {
                                Self::band_desc_or_default(&ds.band_metadata, b, nbands, &stem)
                            })
                            .collect();
                        cache.insert(
                            path.clone(),
                            CachedSource::Whole {
                                ds: Arc::new(ds),
                                rows: r,
                                cols: c,
                                x_min: xm,
                                y_min: ym,
                                csx,
                                csy,
                                nodata: nd,
                                nbands,
                                band_descs,
                            },
                        );
                    }
                }
            }

            let src = cache.get(path).expect("inserted into cache");
            match src {
                CachedSource::Lazy {
                    reader,
                    nbands,
                    band_descs,
                } => {
                    if band > *nbands {
                        return Err(format!(
                            "Requested band {} exceeds band count {} on '{}'",
                            band, nbands, path
                        ));
                    }
                    let lname = layer_names
                        .get(i)
                        .filter(|s| !s.is_empty())
                        .cloned()
                        .unwrap_or_else(|| band_descs[band - 1].clone());
                    layers.push(LayerBacking::Lazy {
                        path: path.clone(),
                        reader: Arc::clone(reader),
                        band_1based: band,
                        name: lname,
                    });
                }
                CachedSource::Whole {
                    ds,
                    rows: r,
                    cols: c,
                    x_min: xm,
                    y_min: ym,
                    csx,
                    csy,
                    nodata: nd,
                    nbands,
                    band_descs,
                } => {
                    if band > *nbands {
                        return Err(format!(
                            "Requested band {} exceeds band count {} on '{}'",
                            band, nbands, path
                        ));
                    }
                    let lname = layer_names
                        .get(i)
                        .filter(|s| !s.is_empty())
                        .cloned()
                        .unwrap_or_else(|| band_descs[band - 1].clone());
                    if *nbands == 1 && band == 1 {
                        layers.push(LayerBacking::Memory {
                            dataset: (**ds).clone(),
                            band_1based: 1,
                            name: lname,
                        });
                    } else {
                        let win = Window::new(0, 0, *c, *r);
                        let opts = FloatReadOptions {
                            bands: vec![band],
                            overview: None,
                            unscale: true,
                        };
                        let vals = ds
                            .read_window_f64(win, &opts)
                            .map_err(|e| format!("Band read failed on '{}': {}", path, e))?;
                        let single_ds = Self::build_memory_dataset(
                            *r,
                            *c,
                            *xm,
                            *ym,
                            *csx,
                            *csy,
                            *nd,
                            &ds.raster.crs,
                            vals,
                        );
                        layers.push(LayerBacking::Memory {
                            dataset: single_ds,
                            band_1based: 1,
                            name: lname,
                        });
                    }
                }
            }
        }

        Ok(Self {
            rows,
            cols,
            x_min,
            y_min,
            cell_size_x,
            cell_size_y,
            nodata,
            crs_wkt,
            layers,
        })
    }

    /// Create an in-memory multi-layer [`RasterStack`] from row-major cell buffers
    /// (length `rows * cols` per layer, where `NaN` indicates missing / nodata).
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
        if cell_size_x <= 0.0 || cell_size_y <= 0.0 {
            return Err("Raster cell_size_x and cell_size_y must be > 0".to_string());
        }
        if layer_buffers.is_empty() || layer_buffers.len() != layer_names.len() {
            return Err("layer_names and layer_buffers must be non-empty and match in length".to_string());
        }

        let (crs, normalized_wkt) = Self::parse_crs_info(crs_wkt);

        let expected = rows * cols;
        let mut layers = Vec::with_capacity(layer_buffers.len());
        for (name, mut buf) in layer_names.into_iter().zip(layer_buffers.into_iter()) {
            if buf.len() != expected {
                return Err(format!(
                    "Layer '{}' has {} cells, expected {}",
                    name,
                    buf.len(),
                    expected
                ));
            }
            for v in &mut buf {
                if v.is_nan() {
                    *v = nodata;
                }
            }
            let ds = Self::build_memory_dataset(
                rows,
                cols,
                x_min,
                y_min,
                cell_size_x,
                cell_size_y,
                nodata,
                &crs,
                buf,
            );
            layers.push(LayerBacking::Memory {
                dataset: ds,
                band_1based: 1,
                name,
            });
        }

        Ok(Self {
            rows,
            cols,
            x_min,
            y_min,
            cell_size_x,
            cell_size_y,
            nodata,
            crs_wkt: normalized_wkt,
            layers,
        })
    }

    pub fn nlyr(&self) -> usize {
        self.layers.len()
    }

    pub fn ncell(&self) -> usize {
        self.rows * self.cols
    }

    pub fn x_max(&self) -> f64 {
        self.x_min + (self.cols as f64) * self.cell_size_x
    }

    pub fn y_max(&self) -> f64 {
        self.y_min + (self.rows as f64) * self.cell_size_y
    }

    pub fn names(&self) -> Vec<String> {
        self.layers
            .iter()
            .map(|l| match l {
                LayerBacking::Lazy { name, .. } | LayerBacking::Memory { name, .. } => name.clone(),
            })
            .collect()
    }

    pub fn set_names(&mut self, new_names: Vec<String>) -> Result<(), String> {
        if new_names.len() != self.layers.len() {
            return Err(format!(
                "Expected {} layer names, got {}",
                self.layers.len(),
                new_names.len()
            ));
        }
        for (layer, nm) in self.layers.iter_mut().zip(new_names) {
            match layer {
                LayerBacking::Lazy { name, .. } | LayerBacking::Memory { name, .. } => *name = nm,
            }
        }
        Ok(())
    }

    pub fn is_in_memory(&self) -> bool {
        self.layers
            .iter()
            .all(|l| matches!(l, LayerBacking::Memory { .. }))
    }

    /// Map `(x, y)` world coordinates to `Some((row, col))` (0-based, top-down).
    pub fn world_to_row_col(&self, x: f64, y: f64) -> Option<(usize, usize)> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let y_max = self.y_max();
        let x_max = self.x_max();
        if x < self.x_min || x > x_max || y < self.y_min || y > y_max {
            return None;
        }
        let mut col = ((x - self.x_min) / self.cell_size_x).floor() as isize;
        let mut row = ((y_max - y) / self.cell_size_y).floor() as isize;
        // Points falling exactly on the eastern or southern outer boundary clamp to the last cell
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

    /// Read a row strip `[row_off, row_off + nrows)` across all layers,
    /// returning a column-major matrix buffer `(n_strip_cells x n_layers)`
    /// with nodata cells normalized to `f64::NAN`.
    pub fn read_row_strip_col_major(
        &self,
        row_off: usize,
        nrows: usize,
    ) -> Result<Vec<f64>, String> {
        if row_off >= self.rows || nrows == 0 || row_off + nrows > self.rows {
            return Err(format!(
                "Invalid row strip [{}..{}) for raster with {} rows",
                row_off,
                row_off + nrows,
                self.rows
            ));
        }
        let strip_cells = nrows * self.cols;
        let nlyr = self.nlyr();
        let mut out = vec![f64::NAN; strip_cells * nlyr];
        let win = Window::new(0, row_off, self.cols, nrows);

        for (j, layer) in self.layers.iter().enumerate() {
            let vals = match layer {
                LayerBacking::Lazy {
                    path,
                    reader,
                    band_1based,
                    ..
                } => {
                    let mut lazy = reader
                        .lock()
                        .map_err(|_| format!("LazyRaster lock poisoned on '{}'", path))?;
                    let opts = FloatReadOptions {
                        bands: vec![*band_1based],
                        overview: None,
                        unscale: true,
                    };
                    lazy.read_window_f64(win, &opts)
                        .map_err(|e| format!("Window read failed on '{}': {}", path, e))?
                }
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
                    dataset
                        .read_window_f64(win, &opts)
                        .map_err(|e| format!("Memory window read failed on '{}': {}", name, e))?
                }
            };
            let dst = &mut out[j * strip_cells..(j + 1) * strip_cells];
            dst.copy_from_slice(&vals);
        }

        Ok(out)
    }

    /// Extract covariate values at `(xs, ys)` coordinates across all layers,
    /// returning a column-major `(n_points x n_layers)` buffer with `NaN` for
    /// out-of-bounds or nodata points.
    pub fn extract_xy_col_major(&self, xs: &[f64], ys: &[f64]) -> Result<Vec<f64>, String> {
        self.extract_xy_crs_col_major(xs, ys, None)
    }

    /// Extract covariate values at `(xs, ys)` coordinates (optionally given in `src_crs`
    /// and reprojected on-the-fly into `self.crs_wkt`) across all layers, sorting valid
    /// pixel lookups by `(row / 64, col / 64, row, col)` to maximize tile-cache locality.
    pub fn extract_xy_crs_col_major(
        &self,
        xs: &[f64],
        ys: &[f64],
        src_crs: Option<&str>,
    ) -> Result<Vec<f64>, String> {
        if xs.len() != ys.len() {
            return Err("x and y coordinate slices must have identical length".to_string());
        }
        let npts = xs.len();
        let nlyr = self.nlyr();
        if let Some(s) = src_crs.map(str::trim)
            && !s.is_empty()
            && self.crs_wkt.trim().is_empty()
        {
            return Err(format!(
                "Target raster has no CRS defined; cannot reproject coordinates from '{}'",
                s
            ));
        }
        if npts == 0 {
            return Ok(Vec::new());
        }

        let transformed_xy: Option<Vec<(f64, f64)>> = match src_crs.map(str::trim) {
            Some(s) if !s.is_empty() && !self.crs_wkt.trim().is_empty() => {
                let src_srs = Self::parse_spatial_ref(s, "source")?;
                let dst_srs = Self::parse_spatial_ref(self.crs_wkt.trim(), "raster")?;
                if !src_srs.same_as(&dst_srs) {
                    let transformer = terrio::crs::Transformer::new(&src_srs, &dst_srs).map_err(
                        |e| {
                            format!(
                                "Failed creating CRS transformer ('{}' -> '{}'): {}",
                                s,
                                self.crs_wkt.trim(),
                                e
                            )
                        },
                    )?;
                    let mut pts = Vec::with_capacity(npts);
                    for (&x, &y) in xs.iter().zip(ys.iter()) {
                        if x.is_finite() && y.is_finite() {
                            pts.push(transformer.transform(x, y).unwrap_or((f64::NAN, f64::NAN)));
                        } else {
                            pts.push((f64::NAN, f64::NAN));
                        }
                    }
                    Some(pts)
                } else {
                    None
                }
            }
            _ => None,
        };

        let mut valid_pts: Vec<(usize, usize, usize)> = Vec::with_capacity(npts);
        if let Some(ref pts) = transformed_xy {
            for (i, &(x, y)) in pts.iter().enumerate() {
                if let Some((r, c)) = self.world_to_row_col(x, y) {
                    valid_pts.push((r, c, i));
                }
            }
        } else {
            for (i, (&x, &y)) in xs.iter().zip(ys.iter()).enumerate() {
                if let Some((r, c)) = self.world_to_row_col(x, y) {
                    valid_pts.push((r, c, i));
                }
            }
        }

        // Tile-locality sort so nearby occurrences hit terrio's decoded block cache sequentially
        valid_pts.sort_unstable_by_key(|&(r, c, _)| (r / 64, c / 64, r, c));

        let mut out = vec![f64::NAN; npts * nlyr];
        if valid_pts.is_empty() {
            return Ok(out);
        }

        for (j, layer) in self.layers.iter().enumerate() {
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
                    let mut cached_cell: Option<((usize, usize), f64)> = None;
                    for &(r, c, orig_idx) in &valid_pts {
                        let v = if let Some((prev_rc, prev_val)) = cached_cell
                            && prev_rc == (r, c)
                        {
                            prev_val
                        } else {
                            let win = Window::new(c, r, 1, 1);
                            let px = dataset
                                .read_window_f64(win, &opts)
                                .map_err(|e| format!("Memory pixel read failed on '{}': {}", name, e))?;
                            let val = px.first().copied().unwrap_or(f64::NAN);
                            cached_cell = Some(((r, c), val));
                            val
                        };
                        out[j * npts + orig_idx] = v;
                    }
                }
                LayerBacking::Lazy {
                    path,
                    reader,
                    band_1based,
                    ..
                } => {
                    let mut lazy = reader
                        .lock()
                        .map_err(|_| format!("LazyRaster lock poisoned on '{}'", path))?;
                    let opts = FloatReadOptions {
                        bands: vec![*band_1based],
                        overview: None,
                        unscale: true,
                    };
                    let mut cached_cell: Option<((usize, usize), f64)> = None;
                    for &(r, c, orig_idx) in &valid_pts {
                        let v = if let Some((prev_rc, prev_val)) = cached_cell
                            && prev_rc == (r, c)
                        {
                            prev_val
                        } else {
                            let win = Window::new(c, r, 1, 1);
                            let px = lazy
                                .read_window_f64(win, &opts)
                                .map_err(|e| format!("Pixel read failed on '{}': {}", path, e))?;
                            let val = px.first().copied().unwrap_or(f64::NAN);
                            cached_cell = Some(((r, c), val));
                            val
                        };
                        out[j * npts + orig_idx] = v;
                    }
                }
            }
        }

        Ok(out)
    }

    /// Write single-band or multi-band stack to GeoTIFF (`.tif`) or single-band
    /// ESRI ASCII Grid (`.asc`) via pure-Rust `terrio`.
    pub fn write_to_file(&self, path: &str) -> Result<(), String> {
        let lower = path.to_ascii_lowercase();
        let is_asc = lower.ends_with(".asc");
        if is_asc && self.nlyr() != 1 {
            return Err("ESRI ASCII (.asc) only supports single-layer rasters".to_string());
        }

        let ncells = self.ncell();
        let nlyr = self.nlyr();
        let col_major = self.read_row_strip_col_major(0, self.rows)?;
        // Band-major, row-major buffer matches column-major `(ncells x nlyr)`!
        let mut band_major = col_major;
        for v in &mut band_major {
            if v.is_nan() {
                *v = self.nodata;
            }
        }

        let (crs, _) = Self::parse_crs_info(&self.crs_wkt);

        let raster = Raster {
            cols: self.cols,
            rows: self.rows,
            bands: nlyr,
            x_min: self.x_min,
            y_min: self.y_min,
            cell_size_x: self.cell_size_x,
            cell_size_y: self.cell_size_y,
            nodata: self.nodata,
            data_type: DataType::F64,
            crs,
            metadata: Vec::new(),
            data: RasterData::F64(band_major),
        };

        let driver = if is_asc {
            RasterDriver::AAIGrid
        } else {
            RasterDriver::GTiff
        };

        let mut ds = RasterDataset::with_driver(raster, driver, true);
        ds.band_nodata = vec![Some(self.nodata); nlyr];
        if !is_asc {
            ds.band_metadata = self
                .names()
                .into_iter()
                .map(|nm| terrio::BandMetadata {
                    description: Some(nm),
                    ..terrio::BandMetadata::default()
                })
                .collect();
        }
        debug_assert_eq!(ncells * nlyr, ds.raster.cols * ds.raster.rows * ds.raster.bands);

        let write_opts = RasterWriteOptions {
            driver: Some(driver),
            compression: if is_asc {
                None
            } else {
                Some("DEFLATE".to_string())
            },
            ..RasterWriteOptions::default()
        };

        terrio::write_raster_dataset(&ds, path, &write_opts)
            .map_err(|e| format!("Failed writing raster '{}': {}", path, e))
    }

    fn inspect_lazy(
        lazy: &LazyRaster,
    ) -> (usize, usize, f64, f64, f64, f64, f64, String, usize) {
        let rows = lazy.height();
        let cols = lazy.width();
        let nbands = lazy.band_count().max(1);
        let gt = lazy.geo_transform();
        let x_min = gt[0];
        let cell_size_x = gt[1].abs();
        let y_max = gt[3];
        let cell_size_y = gt[5].abs();
        let y_min = y_max - (rows as f64) * cell_size_y;
        let nodata = lazy.nodata().unwrap_or(-9999.0);
        let wkt = lazy.crs().to_wkt().unwrap_or_default();
        (
            rows,
            cols,
            x_min,
            y_min,
            cell_size_x,
            cell_size_y,
            nodata,
            wkt,
            nbands,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn check_alignment(
        path: &str,
        rows: usize,
        cols: usize,
        x_min: f64,
        y_min: f64,
        csx: f64,
        csy: f64,
        crs_wkt: &str,
        r2: usize,
        c2: usize,
        xm2: f64,
        ym2: f64,
        csx2: f64,
        csy2: f64,
        wkt2: &str,
    ) -> Result<(), String> {
        let tol = 1e-7 * csx.max(csy).max(1.0);
        if rows != r2
            || cols != c2
            || (x_min - xm2).abs() > tol
            || (y_min - ym2).abs() > tol
            || (csx - csx2).abs() > tol
            || (csy - csy2).abs() > tol
        {
            return Err(format!(
                "Raster '{}' geometry ({}x{}, origin=({}, {}), res=({}, {})) does not match stack ({}x{}, origin=({}, {}), res=({}, {}))",
                path, r2, c2, xm2, ym2, csx2, csy2, rows, cols, x_min, y_min, csx, csy
            ));
        }
        let c1 = crs_wkt.trim();
        let c2_str = wkt2.trim();
        if !c1.is_empty() && !c2_str.is_empty() && c1 != c2_str {
            let srs1 = Self::parse_spatial_ref(c1, "stack")?;
            let srs2 = Self::parse_spatial_ref(c2_str, path)?;
            if !srs1.same_as(&srs2) {
                return Err(format!(
                    "Raster '{}' CRS does not match stack CRS",
                    path
                ));
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn build_memory_dataset(
        rows: usize,
        cols: usize,
        x_min: f64,
        y_min: f64,
        cell_size_x: f64,
        cell_size_y: f64,
        nodata: f64,
        crs: &CrsInfo,
        buf: Vec<f64>,
    ) -> RasterDataset {
        let raster = Raster {
            cols,
            rows,
            bands: 1,
            x_min,
            y_min,
            cell_size_x,
            cell_size_y,
            nodata,
            data_type: DataType::F64,
            crs: crs.clone(),
            metadata: Vec::new(),
            data: RasterData::F64(buf),
        };

        let mut ds = RasterDataset::with_driver(raster, RasterDriver::GTiff, true);
        ds.band_nodata = vec![Some(nodata)];
        ds
    }

    pub(crate) fn build_empty_header_f32(&self, bands: usize, nodata_f32: f32) -> RasterDataset {
        let (crs, _) = Self::parse_crs_info(&self.crs_wkt);
        let nodata_f64 = nodata_f32 as f64;
        let raster = Raster {
            cols: self.cols,
            rows: self.rows,
            bands,
            x_min: self.x_min,
            y_min: self.y_min,
            cell_size_x: self.cell_size_x,
            cell_size_y: self.cell_size_y,
            nodata: nodata_f64,
            data_type: DataType::F32,
            crs,
            metadata: Vec::new(),
            data: RasterData::F32(Vec::new()),
        };
        let mut ds = RasterDataset::with_driver(raster, RasterDriver::GTiff, true);
        ds.band_nodata = vec![Some(nodata_f64); bands];
        ds
    }

    fn parse_spatial_ref(crs_str: &str, label: &str) -> Result<terrio::crs::SpatialRef, String> {
        let trimmed = crs_str.trim();
        terrio::crs::SpatialRef::parse_literal(trimmed)
            .or_else(|_| terrio::crs::SpatialRef::parse(trimmed))
            .map_err(|e| format!("Invalid {} CRS '{}': {}", label, trimmed, e))
    }

    fn parse_crs_info(crs_str: &str) -> (CrsInfo, String) {
        let trimmed = crs_str.trim();
        if trimmed.is_empty() {
            return (CrsInfo::default(), String::new());
        }
        if let Ok(srs) = terrio::crs::SpatialRef::parse_literal(trimmed)
            .or_else(|_| terrio::crs::SpatialRef::parse(trimmed))
        {
            let info = srs.to_crs_info();
            let wkt = info
                .wkt
                .clone()
                .or_else(|| srs.to_wkt())
                .unwrap_or_else(|| trimmed.to_string());
            (info, wkt)
        } else {
            (
                CrsInfo {
                    wkt: Some(trimmed.to_string()),
                    ..CrsInfo::default()
                },
                trimmed.to_string(),
            )
        }
    }

    /// Crop this [`RasterStack`] to an axis-aligned bounding box `[xmin, xmax] x [ymin, ymax]`
    /// via pure-Rust `terrio` window reads (`snap = "near"` semantics matching `terra::crop`).
    pub fn crop(&self, xmin: f64, xmax: f64, ymin: f64, ymax: f64) -> Result<Self, String> {
        if !xmin.is_finite() || !xmax.is_finite() || !ymin.is_finite() || !ymax.is_finite() {
            return Err("Crop extent coordinates must be finite".to_string());
        }
        if xmin >= xmax || ymin >= ymax {
            return Err(format!(
                "Invalid crop extent: require xmin < xmax and ymin < ymax, got [{}, {}, {}, {}]",
                xmin, xmax, ymin, ymax
            ));
        }

        let x_max = self.x_max();
        let y_max = self.y_max();
        let ixmin = xmin.max(self.x_min);
        let ixmax = xmax.min(x_max);
        let iymin = ymin.max(self.y_min);
        let iymax = ymax.min(y_max);

        if ixmin >= ixmax || iymin >= iymax {
            return Err("Crop extent does not overlap raster extent".to_string());
        }

        let csx = self.cell_size_x;
        let csy = self.cell_size_y;

        let mut col_start = ((ixmin - self.x_min) / csx).round().max(0.0) as usize;
        if col_start >= self.cols {
            col_start = self.cols - 1;
        }
        let mut col_end = ((ixmax - self.x_min) / csx).round().max(0.0) as usize;
        if col_end > self.cols {
            col_end = self.cols;
        }
        if col_end <= col_start {
            col_end = (col_start + 1).min(self.cols);
        }

        let mut row_start = ((y_max - iymax) / csy).round().max(0.0) as usize;
        if row_start >= self.rows {
            row_start = self.rows - 1;
        }
        let mut row_end = ((y_max - iymin) / csy).round().max(0.0) as usize;
        if row_end > self.rows {
            row_end = self.rows;
        }
        if row_end <= row_start {
            row_end = (row_start + 1).min(self.rows);
        }

        let new_cols = col_end - col_start;
        let new_rows = row_end - row_start;
        let new_x_min = self.x_min + (col_start as f64) * csx;
        let new_y_max = y_max - (row_start as f64) * csy;
        let new_y_min = new_y_max - (new_rows as f64) * csy;

        let win = Window::new(col_start, row_start, new_cols, new_rows);
        let mut buffers = Vec::with_capacity(self.layers.len());

        for layer in &self.layers {
            let vals = match layer {
                LayerBacking::Lazy {
                    path,
                    reader,
                    band_1based,
                    ..
                } => {
                    let mut lazy = reader
                        .lock()
                        .map_err(|_| format!("LazyRaster lock poisoned on '{}'", path))?;
                    let opts = FloatReadOptions {
                        bands: vec![*band_1based],
                        overview: None,
                        unscale: true,
                    };
                    lazy.read_window_f64(win, &opts)
                        .map_err(|e| format!("Crop window read failed on '{}': {}", path, e))?
                }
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
                    dataset
                        .read_window_f64(win, &opts)
                        .map_err(|e| format!("Crop window read failed on '{}': {}", name, e))?
                }
            };
            buffers.push(vals);
        }

        Self::from_layers_row_major(
            new_rows,
            new_cols,
            new_x_min,
            new_y_min,
            csx,
            csy,
            self.nodata,
            &self.crs_wkt,
            self.names(),
            buffers,
        )
    }

    /// Reproject / resample this [`RasterStack`] to `target_crs` via pure-Rust
    /// `terrio::ops::warp::warp` + `terrio::crs::SpatialRef::parse`.
    pub fn warp(
        &self,
        target_crs: &str,
        res: Option<(f64, f64)>,
        method: &str,
    ) -> Result<Self, String> {
        if self.crs_wkt.trim().is_empty() {
            return Err("Cannot warp raster without a defined source CRS".to_string());
        }
        if target_crs.trim().is_empty() {
            return Err("Target CRS string must not be empty".to_string());
        }
        if let Some((rx, ry)) = res {
            if !rx.is_finite() || !ry.is_finite() || rx <= 0.0 || ry <= 0.0 {
                return Err("Target resolution (dx, dy) must be positive and finite".to_string());
            }
        }

        let src_srs = terrio::crs::SpatialRef::parse_literal(self.crs_wkt.trim())
            .or_else(|_| terrio::crs::SpatialRef::parse(self.crs_wkt.trim()))
            .map_err(|e| format!("Invalid source CRS '{}': {}", self.crs_wkt, e))?;

        let dst_srs = terrio::crs::SpatialRef::parse_literal(target_crs.trim())
            .or_else(|_| terrio::crs::SpatialRef::parse(target_crs.trim()))
            .map_err(|e| format!("Invalid target CRS '{}': {}", target_crs, e))?;

        let resampling = terrio::ops::Resampling::parse(method)
            .map_err(|e| format!("Unsupported resampling method '{}': {}", method, e))?;

        let nlyr = self.nlyr();
        let mut band_major = self.read_row_strip_col_major(0, self.rows)?;
        for v in &mut band_major {
            if v.is_nan() {
                *v = self.nodata;
            }
        }

        let src_raster = Raster {
            cols: self.cols,
            rows: self.rows,
            bands: nlyr,
            x_min: self.x_min,
            y_min: self.y_min,
            cell_size_x: self.cell_size_x,
            cell_size_y: self.cell_size_y,
            nodata: self.nodata,
            data_type: DataType::F64,
            crs: src_srs.to_crs_info(),
            metadata: Vec::new(),
            data: RasterData::F64(band_major),
        };
        let mut src_ds = RasterDataset::with_driver(src_raster, RasterDriver::GTiff, true);
        src_ds.band_nodata = vec![Some(self.nodata); nlyr];

        let opts = terrio::ops::warp::WarpOptions {
            src_srs: Some(src_srs),
            dst_srs: Some(dst_srs.clone()),
            resolution: res,
            resampling,
            src_nodata: terrio::ops::warp::Nodata::Values(vec![self.nodata]),
            dst_nodata: terrio::ops::warp::Nodata::Values(vec![self.nodata]),
            output_type: Some(DataType::F64),
            ..terrio::ops::warp::WarpOptions::default()
        };

        let warped_ds = terrio::ops::warp::warp(&[&src_ds], &opts)
            .map_err(|e| format!("Raster warp failed: {}", e))?;

        let w_rows = warped_ds.raster.rows;
        let w_cols = warped_ds.raster.cols;
        let w_xmin = warped_ds.raster.x_min;
        let w_ymin = warped_ds.raster.y_min;
        let w_csx = warped_ds.raster.cell_size_x;
        let w_csy = warped_ds.raster.cell_size_y;
        let dst_wkt = dst_srs
            .to_wkt()
            .unwrap_or_else(|| target_crs.trim().to_string());

        let win = Window::new(0, 0, w_cols, w_rows);
        let mut buffers = Vec::with_capacity(nlyr);
        for b in 1..=nlyr {
            let read_opts = FloatReadOptions {
                bands: vec![b],
                overview: None,
                unscale: true,
            };
            let vals = warped_ds
                .read_window_f64(win, &read_opts)
                .map_err(|e| format!("Failed reading warped band {}: {}", b, e))?;
            buffers.push(vals);
        }

        Self::from_layers_row_major(
            w_rows,
            w_cols,
            w_xmin,
            w_ymin,
            w_csx,
            w_csy,
            self.nodata,
            &dst_wkt,
            self.names(),
            buffers,
        )
    }

    /// Return 1-based row-major cell indices of all cells that have finite (non-NaN / non-nodata)
    /// values across every layer in the stack (streaming in 256-row strips).
    pub fn valid_cells_1based(&self) -> Result<Vec<i32>, String> {
        let chunk_rows = 256usize;
        let nlyr = self.nlyr();
        let mut valid = Vec::new();
        let mut row_off = 0usize;

        while row_off < self.rows {
            let nr = (self.rows - row_off).min(chunk_rows);
            let strip = self.read_row_strip_col_major(row_off, nr)?;
            let strip_cells = nr * self.cols;
            let base_cell = row_off * self.cols;

            for i in 0..strip_cells {
                let mut ok = true;
                for j in 0..nlyr {
                    if !strip[j * strip_cells + i].is_finite() {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    valid.push((base_cell + i + 1) as i32);
                }
            }

            row_off += nr;
        }

        Ok(valid)
    }

    /// Map `(xs, ys)` coordinates to 1-based row-major cell indices (`None` for out-of-bounds,
    /// and if `valid_only == true`, `None` when any layer is non-finite at that cell).
    pub fn cells_from_xy_1based(
        &self,
        xs: &[f64],
        ys: &[f64],
        valid_only: bool,
    ) -> Result<Vec<Option<i32>>, String> {
        if xs.len() != ys.len() {
            return Err("x and y coordinate slices must have identical length".to_string());
        }
        let npts = xs.len();
        if npts == 0 {
            return Ok(Vec::new());
        }

        let mut cells: Vec<Option<i32>> = xs
            .iter()
            .zip(ys.iter())
            .map(|(&x, &y)| {
                self.world_to_row_col(x, y)
                    .map(|(r, c)| (r * self.cols + c + 1) as i32)
            })
            .collect();

        if valid_only {
            let nlyr = self.nlyr();
            let vals = self.extract_xy_col_major(xs, ys)?;
            for (i, slot) in cells.iter_mut().enumerate() {
                if slot.is_some() {
                    for j in 0..nlyr {
                        if !vals[j * npts + i].is_finite() {
                            *slot = None;
                            break;
                        }
                    }
                }
            }
        }

        Ok(cells)
    }

    /// Mask (and optionally crop) this [`RasterStack`] to an accessible-area (`M`) polygon
    /// or vector dataset (`geom_input` as a vector file path or inline WKT / GeoJSON string).
    ///
    /// - Optionally assigns `geom_crs` and reprojects polygon vertices into `self.crs_wkt`.
    /// - Optionally crops to the polygon's bounding box (`crop_to_bbox = true`) via window reads.
    /// - Rasterizes the polygon (`1.0` inside `M`, `0.0` outside `M`, `all_touched = touches`)
    ///   and masks cells outside `M` to `NaN` / `nodata`.
    pub fn mask_by_geometry(
        &self,
        geom_input: &str,
        geom_crs: Option<&str>,
        crop_to_bbox: bool,
        touches: bool,
    ) -> Result<Self, String> {
        let trimmed = geom_input.trim();
        if trimmed.is_empty() {
            return Err("Mask geometry input must not be empty".to_string());
        }

        let vec_ds =
            terrio::memory::open_vector_or_geometries(trimmed, &VectorOpenOptions::default())
                .map_err(|e| format!("Failed reading mask geometry: {}", e))?;
        let mut layers = vec_ds.layers;
        if layers.is_empty() {
            return Err("Mask geometry dataset contains no layers".to_string());
        }

        if let Some(crs_str) = geom_crs
            && !crs_str.trim().is_empty()
        {
            if self.crs_wkt.trim().is_empty() {
                return Err(format!(
                    "Target raster has no CRS defined; cannot reproject geometry from '{}'",
                    crs_str.trim()
                ));
            }
            let override_srs = Self::parse_spatial_ref(crs_str, "geometry")?;
            for layer in &mut layers {
                override_srs.apply_to_layer(layer);
            }
        }

        let grid_crs = if !self.crs_wkt.trim().is_empty() {
            let dst_srs = Self::parse_spatial_ref(&self.crs_wkt, "raster")?;
            for layer in &mut layers {
                let src_srs = terrio::crs::SpatialRef::from_layer(layer);
                if !src_srs.is_unknown() && !dst_srs.is_unknown() && !src_srs.same_as(&dst_srs) {
                    *layer = terrio::vector::reproject_layer(layer, &dst_srs).map_err(|e| {
                        format!("Failed reprojecting mask geometry to raster CRS: {}", e)
                    })?;
                }
            }
            dst_srs
        } else {
            terrio::crs::SpatialRef::default()
        };

        let (min_x, min_y, max_x, max_y) = layers
            .iter()
            .filter_map(terrio::vector::layer_extent)
            .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
            .ok_or_else(|| "Mask geometry contains no valid features".to_string())?;

        let x_max = self.x_max();
        let y_max = self.y_max();
        if max_x < self.x_min
            || min_x > x_max
            || max_y < self.y_min
            || min_y > y_max
            || (!touches
                && (max_x <= self.x_min || min_x >= x_max || max_y <= self.y_min || min_y >= y_max))
        {
            return Err("Mask geometry bounding box does not overlap raster extent".to_string());
        }

        let csx = self.cell_size_x;
        let csy = self.cell_size_y;
        let (col_start, col_end, row_start, row_end) = if crop_to_bbox {
            let ixmin = min_x.max(self.x_min);
            let ixmax = max_x.min(x_max);
            let iymin = min_y.max(self.y_min);
            let iymax = max_y.min(y_max);
            let eps_x = 1e-9 * csx;
            let eps_y = 1e-9 * csy;

            let cs = (((ixmin - self.x_min + eps_x) / csx).floor().max(0.0) as usize)
                .min(self.cols - 1);
            let mut ce =
                (((ixmax - self.x_min - eps_x) / csx).ceil().max(0.0) as usize).min(self.cols);
            if ce <= cs {
                ce = (cs + 1).min(self.cols);
            }

            let rs =
                (((y_max - iymax + eps_y) / csy).floor().max(0.0) as usize).min(self.rows - 1);
            let mut re =
                (((y_max - iymin - eps_y) / csy).ceil().max(0.0) as usize).min(self.rows);
            if re <= rs {
                re = (rs + 1).min(self.rows);
            }
            (cs, ce, rs, re)
        } else {
            (0, self.cols, 0, self.rows)
        };

        let new_cols = col_end - col_start;
        let new_rows = row_end - row_start;
        let new_x_min = self.x_min + (col_start as f64) * csx;
        let new_y_max = y_max - (row_start as f64) * csy;
        let new_y_min = new_y_max - (new_rows as f64) * csy;

        let grid = terrio::ops::rasterize::Grid {
            geo_transform: [new_x_min, csx, 0.0, new_y_max, 0.0, -csy],
            cols: new_cols,
            rows: new_rows,
            crs: grid_crs.clone(),
        };
        let rast_opts = terrio::ops::rasterize::RasterizeOptions {
            burn_values: vec![1.0],
            grid: Some(grid),
            data_type: Some(DataType::F64),
            init: vec![0.0],
            nodata: None,
            all_touched: touches,
            assign_srs: Some(grid_crs),
            ..terrio::ops::rasterize::RasterizeOptions::default()
        };
        let mask_ds = terrio::ops::rasterize::rasterize(&layers, &rast_opts)
            .map_err(|e| format!("Failed rasterizing polygon mask: {}", e))?;
        let mask_vals = match &mask_ds.raster.data {
            RasterData::F64(v) => v,
            _ => return Err("Unexpected rasterized mask data type".to_string()),
        };

        let win = Window::new(col_start, row_start, new_cols, new_rows);
        let mut buffers = Vec::with_capacity(self.layers.len());
        for layer in &self.layers {
            let mut vals = match layer {
                LayerBacking::Lazy {
                    path,
                    reader,
                    band_1based,
                    ..
                } => {
                    let mut lazy = reader
                        .lock()
                        .map_err(|_| format!("LazyRaster lock poisoned on '{}'", path))?;
                    let opts = FloatReadOptions {
                        bands: vec![*band_1based],
                        overview: None,
                        unscale: true,
                    };
                    lazy.read_window_f64(win, &opts)
                        .map_err(|e| format!("Mask window read failed on '{}': {}", path, e))?
                }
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
                    dataset
                        .read_window_f64(win, &opts)
                        .map_err(|e| format!("Mask window read failed on '{}': {}", name, e))?
                }
            };
            for (v, &m) in vals.iter_mut().zip(mask_vals.iter()) {
                if !(m > 0.0) {
                    *v = f64::NAN;
                }
            }
            buffers.push(vals);
        }

        Self::from_layers_row_major(
            new_rows,
            new_cols,
            new_x_min,
            new_y_min,
            csx,
            csy,
            self.nodata,
            &self.crs_wkt,
            self.names(),
            buffers,
        )
    }

    /// Generate a downsampled overview / thumbnail [`RasterStack`] bounded by `max_dim`
    /// along its longest axis using `LazyRaster::read_resampled` (automatically reading
    /// COG internal overviews when available).
    pub fn preview(&self, max_dim: usize, method: &str) -> Result<Self, String> {
        if max_dim == 0 {
            return Err("preview: max_dim must be >= 1".to_string());
        }
        let resampling = terrio::ops::Resampling::parse(method)
            .map_err(|e| format!("Unsupported preview resampling method '{}': {}", method, e))?;

        let (out_cols, out_rows) = if self.cols <= max_dim && self.rows <= max_dim {
            (self.cols, self.rows)
        } else if self.cols >= self.rows {
            let w = max_dim;
            let h = (((self.rows as f64) * (max_dim as f64) / (self.cols as f64)).round() as usize)
                .max(1);
            (w, h)
        } else {
            let h = max_dim;
            let w = (((self.cols as f64) * (max_dim as f64) / (self.rows as f64)).round() as usize)
                .max(1);
            (w, h)
        };

        let mut p_rows = out_rows;
        let mut p_cols = out_cols;
        let mut p_xmin = self.x_min;
        let mut p_ymin = self.y_min;
        let mut p_csx = (self.x_max() - self.x_min) / (out_cols as f64);
        let mut p_csy = (self.y_max() - self.y_min) / (out_rows as f64);

        let mut buffers = Vec::with_capacity(self.layers.len());
        for (idx, layer) in self.layers.iter().enumerate() {
            let ds = match layer {
                LayerBacking::Lazy {
                    path,
                    reader,
                    band_1based,
                    ..
                } => {
                    let mut lazy = reader
                        .lock()
                        .map_err(|_| format!("LazyRaster lock poisoned on '{}'", path))?;
                    let opts = ResampledReadOptions {
                        bands: vec![*band_1based],
                        window: None,
                        size: (out_cols, out_rows),
                        resampling,
                        overview: OverviewSelection::Auto,
                    };
                    lazy.read_resampled(&opts)
                        .map_err(|e| format!("Preview resampled read failed on '{}': {}", path, e))?
                }
                LayerBacking::Memory {
                    dataset,
                    band_1based,
                    name,
                } => {
                    let mut lazy = LazyRaster::from(dataset.clone());
                    let opts = ResampledReadOptions {
                        bands: vec![*band_1based],
                        window: None,
                        size: (out_cols, out_rows),
                        resampling,
                        overview: OverviewSelection::Auto,
                    };
                    lazy.read_resampled(&opts)
                        .map_err(|e| format!("Preview resampled read failed on '{}': {}", name, e))?
                }
            };

            if idx == 0 {
                p_rows = ds.raster.rows;
                p_cols = ds.raster.cols;
                p_xmin = ds.raster.x_min;
                p_ymin = ds.raster.y_min;
                p_csx = ds.raster.cell_size_x;
                p_csy = ds.raster.cell_size_y;
            }

            let win = Window::new(0, 0, ds.raster.cols, ds.raster.rows);
            let read_opts = FloatReadOptions {
                bands: vec![1],
                overview: None,
                unscale: true,
            };
            let vals = ds
                .read_window_f64(win, &read_opts)
                .map_err(|e| format!("Failed reading preview buffer: {}", e))?;
            buffers.push(vals);
        }

        Self::from_layers_row_major(
            p_rows,
            p_cols,
            p_xmin,
            p_ymin,
            p_csx,
            p_csy,
            self.nodata,
            &self.crs_wkt,
            self.names(),
            buffers,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_stack_roundtrip_and_extract() {
        let stack = RasterStack::from_layers_row_major(
            2,
            3,
            -100.0,
            20.0,
            0.5,
            0.5,
            -9999.0,
            "EPSG:4326",
            vec!["bio1".to_string(), "bio12".to_string()],
            vec![
                vec![10.0, 20.0, f64::NAN, 30.0, 40.0, 50.0],
                vec![100.0, 200.0, f64::NAN, 300.0, 400.0, 500.0],
            ],
        )
        .expect("build stack");

        assert_eq!(stack.rows, 2);
        assert_eq!(stack.cols, 3);
        assert_eq!(stack.nlyr(), 2);
        assert_eq!(stack.world_to_row_col(-99.75, 20.75), Some((0, 0)));
        assert_eq!(stack.world_to_row_col(-98.75, 20.25), Some((1, 2)));

        let vals = stack
            .extract_xy_col_major(&[-99.75, -98.75, -98.75], &[20.75, 20.75, 20.25])
            .expect("extract");
        assert_eq!(vals[0], 10.0);
        assert!(vals[1].is_nan());
        assert_eq!(vals[2], 50.0);
        assert_eq!(vals[3], 100.0);
        assert!(vals[4].is_nan());
        assert_eq!(vals[5], 500.0);

        // 1-based valid cell indices (cell 3 is NaN)
        let valid_cells = stack.valid_cells_1based().expect("valid cells");
        assert_eq!(valid_cells, vec![1, 2, 4, 5, 6]);

        let xy_cells = stack
            .cells_from_xy_1based(
                &[-99.75, -98.75, -98.75, -200.0],
                &[20.75, 20.75, 20.25, 0.0],
                false,
            )
            .expect("xy cells");
        assert_eq!(xy_cells, vec![Some(1), Some(3), Some(6), None]);

        let xy_valid = stack
            .cells_from_xy_1based(
                &[-99.75, -98.75, -98.75, -200.0],
                &[20.75, 20.75, 20.25, 0.0],
                true,
            )
            .expect("xy valid cells");
        assert_eq!(xy_valid, vec![Some(1), None, Some(6), None]);

        // Crop to eastern two columns (-99.5..=-98.5, 20.0..=21.0)
        let cropped = stack.crop(-99.5, -98.5, 20.0, 21.0).expect("crop");
        assert_eq!(cropped.rows, 2);
        assert_eq!(cropped.cols, 2);
        assert!((cropped.x_min - (-99.5)).abs() < 1e-9);

        // Pure-Rust warp EPSG:4326 -> EPSG:3857
        let warped = stack
            .warp("EPSG:3857", None, "bilinear")
            .expect("warp to web mercator");
        assert!(warped.rows > 0 && warped.cols > 0);
        assert_eq!(warped.nlyr(), 2);
    }

    #[test]
    fn lazy_handle_cache_crs_extract_mmask_and_preview() {
        let rows = 16usize;
        let cols = 20usize;
        let n = rows * cols;
        let b1: Vec<f64> = (0..n).map(|i| (i + 1) as f64).collect();
        let b2: Vec<f64> = (0..n).map(|i| ((i + 1) * 10) as f64).collect();

        let mem = RasterStack::from_layers_row_major(
            rows,
            cols,
            -100.0,
            10.0,
            0.5,
            0.5,
            -9999.0,
            "EPSG:4326",
            vec!["bio1".to_string(), "bio12".to_string()],
            vec![b1, b2],
        )
        .expect("build mem stack");

        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let tif_path = std::env::temp_dir()
            .join(format!("maxentrust_v02a_spatial_{}.tif", nanos))
            .to_string_lossy()
            .into_owned();
        mem.write_to_file(&tif_path).expect("write tif");

        let lazy = RasterStack::open_files(&[tif_path.clone()]).expect("open lazy tif");
        assert!(!lazy.is_in_memory());
        assert_eq!(lazy.nlyr(), 2);

        // Verify both bands share the exact same Arc<Mutex<LazyRaster>> reader
        match (&lazy.layers[0], &lazy.layers[1]) {
            (
                LayerBacking::Lazy { reader: r0, .. },
                LayerBacking::Lazy { reader: r1, .. },
            ) => assert!(Arc::ptr_eq(r0, r1)),
            _ => panic!("expected Lazy backing"),
        }

        // CRS-transforming point extraction (EPSG:3857 -> EPSG:4326) with scrambled point order
        let wgs84 = terrio::crs::SpatialRef::parse("EPSG:4326").unwrap();
        let merc = terrio::crs::SpatialRef::parse("EPSG:3857").unwrap();
        let to_merc = terrio::crs::Transformer::new(&wgs84, &merc).unwrap();
        let lon_lats = [(-90.25, 10.25), (-99.75, 17.75), (-95.25, 14.25), (-99.75, 17.75)];
        let mut xs_3857 = Vec::new();
        let mut ys_3857 = Vec::new();
        for &(lon, lat) in &lon_lats {
            let (mx, my) = to_merc.transform(lon, lat).unwrap();
            xs_3857.push(mx);
            ys_3857.push(my);
        }
        let lons: Vec<f64> = lon_lats.iter().map(|p| p.0).collect();
        let lats: Vec<f64> = lon_lats.iter().map(|p| p.1).collect();

        let ext_direct = lazy.extract_xy_col_major(&lons, &lats).unwrap();
        let ext_3857 = lazy
            .extract_xy_crs_col_major(&xs_3857, &ys_3857, Some("EPSG:3857"))
            .unwrap();
        assert_eq!(ext_direct, ext_3857);

        // WKT polygon M-masking (triangle inside [-98, -94] x [12, 16])
        let wkt = "POLYGON ((-98.0 12.0, -94.0 12.0, -98.0 16.0, -98.0 12.0))";
        let masked_crop = lazy
            .mask_by_geometry(wkt, None, true, false)
            .expect("wkt mask crop");
        assert_eq!(masked_crop.rows, 8);
        assert_eq!(masked_crop.cols, 8);
        let valid_cropped = masked_crop.valid_cells_1based().unwrap();
        assert!(!valid_cropped.is_empty());
        assert!(valid_cropped.len() < 64);

        let masked_full = lazy
            .mask_by_geometry(wkt, None, false, false)
            .expect("wkt mask no crop");
        assert_eq!(masked_full.rows, rows);
        assert_eq!(masked_full.cols, cols);
        assert_eq!(
            masked_full.valid_cells_1based().unwrap().len(),
            valid_cropped.len()
        );

        // Overview / resampled preview bounded by max_dim = 8
        let prev = lazy.preview(8, "bilinear").expect("preview");
        assert_eq!(prev.cols, 8);
        assert_eq!(prev.rows, 6);
        assert_eq!(prev.nlyr(), 2);

        let _ = std::fs::remove_file(&tif_path);
    }
}
