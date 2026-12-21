//! Savvy FFI bindings for `MaxentRaster` backed by `SpatialBackend`.

use std::rc::Rc;

use savvy::{
    FunctionArgs, FunctionSexp, IntegerSexp, NotAvailableValue, NullSexp, OwnedIntegerSexp,
    OwnedListSexp, OwnedLogicalSexp, OwnedRealSexp, OwnedStringSexp, RealSexp, Sexp, StringSexp,
    savvy,
};

use maxentrust::featured_space::FeaturedSpace;
use maxentrust::importance;
use maxentrust::projection::{Projection, ProjectionScale};
use maxentrust::provider::{
    BackgroundProvider, CachingBackgroundProvider, DEFAULT_RASTER_STRIP_ROWS,
    SpatialRasterBackgroundProvider, scan_backend_finite_cells,
};
use maxentrust::response_curve;
use maxentrust::spatial_backend::{
    InMemorySpatialBackend, SpatialBackend, crop_spatial_backend, preview_spatial_backend,
};
use maxentrust::telemetry::NoopObserver;

use crate::callback_provider::{RStreamRasterBackend, stash_r_callback_error};
use crate::ffi::{
    drain_occurrence_rows_from_provider, extract_featured_space_rc, featured_space_into_sexp,
    importance_rows_to_dataframe, map_provider_err, parse_feature_config_strict,
    parse_grid_coord_indices, parse_sample_indices, response_curve_to_dataframe,
};

#[derive(Clone)]
pub(crate) enum RasterBacking {
    Memory(Rc<InMemorySpatialBackend>),
    Stream(Rc<RStreamRasterBackend>),
}

impl RasterBacking {
    pub(crate) fn as_backend(&self) -> &dyn SpatialBackend {
        match self {
            RasterBacking::Memory(b) => b.as_ref(),
            RasterBacking::Stream(b) => b.as_ref(),
        }
    }

    pub(crate) fn clone_rc_backend(&self) -> Rc<dyn SpatialBackend> {
        match self {
            RasterBacking::Memory(b) => Rc::clone(b) as Rc<dyn SpatialBackend>,
            RasterBacking::Stream(b) => Rc::clone(b) as Rc<dyn SpatialBackend>,
        }
    }
}

/// Pure-Rust multi-layer raster stack (`InMemorySpatialBackend` or R `SpatialBackend` stream).
/// @noRd
#[savvy]
pub struct MaxentRaster {
    pub(crate) inner: RasterBacking,
}

#[savvy]
impl MaxentRaster {
    /// Open one or more aligned ESRI ASCII Grid (`.asc`) files natively in Rust.
    pub fn open_asc(paths: StringSexp) -> savvy::Result<Self> {
        let vec_paths: Vec<String> = paths.iter().map(|s| s.to_string()).collect();
        let inner =
            InMemorySpatialBackend::open_asc_files(&vec_paths).map_err(savvy::Error::new)?;
        Ok(Self {
            inner: RasterBacking::Memory(Rc::new(inner)),
        })
    }

    /// Open specific 1-based bands (`1` for `.asc`) from aligned ESRI ASCII Grid files.
    pub fn open_asc_bands(
        paths: StringSexp,
        bands_1based: IntegerSexp,
        names: StringSexp,
    ) -> savvy::Result<Self> {
        let vec_paths: Vec<String> = paths.iter().map(|s| s.to_string()).collect();
        let mut vec_bands: Vec<usize> = Vec::with_capacity(bands_1based.len());
        for &b in bands_1based.as_slice() {
            if b.is_na() || b < 1 {
                return Err(savvy::Error::new(
                    "bands_1based must contain positive integers >= 1",
                ));
            }
            vec_bands.push(b as usize);
        }
        let vec_names: Vec<String> = names.iter().map(|s| s.to_string()).collect();
        let inner = InMemorySpatialBackend::open_asc_bands(&vec_paths, &vec_bands, &vec_names)
            .map_err(savvy::Error::new)?;
        Ok(Self {
            inner: RasterBacking::Memory(Rc::new(inner)),
        })
    }

    /// Construct an in-memory `MaxentRaster` from a column-major `(ncells x nlayers)` matrix
    /// ordered row-major per layer.
    #[allow(clippy::too_many_arguments)]
    pub fn from_cells_matrix(
        values: RealSexp,
        rows: i32,
        cols: i32,
        nlyrs: i32,
        x_min: f64,
        y_min: f64,
        cell_size_x: f64,
        cell_size_y: f64,
        nodata: f64,
        crs_wkt: &str,
        names: StringSexp,
    ) -> savvy::Result<Self> {
        if rows <= 0 || cols <= 0 || nlyrs <= 0 {
            return Err(savvy::Error::new("rows, cols, and nlyrs must be > 0"));
        }
        let r = rows as usize;
        let c = cols as usize;
        let k = nlyrs as usize;
        let ncells = r * c;
        let slice = values.as_slice();
        if slice.len() != ncells * k {
            return Err(savvy::Error::new(format!(
                "values length ({}) does not match rows * cols * nlyrs ({})",
                slice.len(),
                ncells * k
            )));
        }

        let name_vec: Vec<String> = names.iter().map(|s| s.to_string()).collect();
        let mut buffers = Vec::with_capacity(k);
        for j in 0..k {
            let col_slice = &slice[j * ncells..(j + 1) * ncells];
            let buf: Vec<f64> = col_slice
                .iter()
                .map(|&v| if v.is_na() || v.is_nan() { f64::NAN } else { v })
                .collect();
            buffers.push(buf);
        }

        let inner = InMemorySpatialBackend::from_layers_row_major(
            r,
            c,
            x_min,
            y_min,
            cell_size_x,
            cell_size_y,
            nodata,
            crs_wkt,
            name_vec,
            buffers,
        )
        .map_err(savvy::Error::new)?;

        Ok(Self {
            inner: RasterBacking::Memory(Rc::new(inner)),
        })
    }

    /// Construct a lazy streamed `MaxentRaster` backed by an R `read_strip_fn(row_off, nrows)`.
    #[allow(clippy::too_many_arguments)]
    pub fn from_r_stream(
        rows: i32,
        cols: i32,
        nlyrs: i32,
        x_min: f64,
        y_min: f64,
        cell_size_x: f64,
        cell_size_y: f64,
        nodata: f64,
        crs_wkt: &str,
        names: StringSexp,
        read_strip_fn: Sexp,
        source_obj: Sexp,
    ) -> savvy::Result<Self> {
        if rows <= 0 || cols <= 0 || nlyrs <= 0 {
            return Err(savvy::Error::new("rows, cols, and nlyrs must be > 0"));
        }
        let name_vec: Vec<String> = names.iter().map(|s| s.to_string()).collect();
        let backend = RStreamRasterBackend::new(
            rows as usize,
            cols as usize,
            nlyrs as usize,
            x_min,
            y_min,
            cell_size_x,
            cell_size_y,
            nodata,
            crs_wkt.to_string(),
            name_vec,
            read_strip_fn,
            source_obj,
        )
        .map_err(savvy::Error::new)?;
        Ok(Self {
            inner: RasterBacking::Stream(Rc::new(backend)),
        })
    }

    /// Return the preserved R source object (`terrio_rast` or `SpatRaster`) if stream-backed, else `NULL`.
    pub fn source_obj(&self) -> savvy::Result<Sexp> {
        match &self.inner {
            RasterBacking::Stream(b) => Ok(b.source_sexp().unwrap_or_else(|| NullSexp.into())),
            RasterBacking::Memory(_) => Ok(NullSexp.into()),
        }
    }

    /// Override layer names in-place.
    pub fn set_names(&mut self, names: StringSexp) -> savvy::Result<()> {
        let vec_names: Vec<String> = names.iter().map(|s| s.to_string()).collect();
        match &mut self.inner {
            RasterBacking::Memory(rc) => Rc::make_mut(rc)
                .set_names(vec_names)
                .map_err(savvy::Error::new),
            RasterBacking::Stream(rc) => {
                let updated = rc.clone_with_names(vec_names).map_err(savvy::Error::new)?;
                *rc = Rc::new(updated);
                Ok(())
            }
        }
    }

    /// Return a new `MaxentRaster` sharing underlying data with updated layer names.
    pub fn with_names(&self, names: StringSexp) -> savvy::Result<Self> {
        let vec_names: Vec<String> = names.iter().map(|s| s.to_string()).collect();
        match &self.inner {
            RasterBacking::Memory(rc) => {
                let mut cloned = (**rc).clone();
                cloned.set_names(vec_names).map_err(savvy::Error::new)?;
                Ok(Self {
                    inner: RasterBacking::Memory(Rc::new(cloned)),
                })
            }
            RasterBacking::Stream(rc) => {
                let updated = rc.clone_with_names(vec_names).map_err(savvy::Error::new)?;
                Ok(Self {
                    inner: RasterBacking::Stream(Rc::new(updated)),
                })
            }
        }
    }

    /// Return raster geometry and metadata as a named R list.
    pub fn info(&self) -> savvy::Result<Sexp> {
        let b = self.inner.as_backend();
        let [xmin, xmax, ymin, ymax] = b.extent();
        let (dx, dy) = b.resolution();

        let mut out = OwnedListSexp::new(11, true)?;

        let mut nrows = OwnedIntegerSexp::new(1)?;
        nrows[0] = b.nrows() as i32;
        out.set_name_and_value(0, "nrows", nrows)?;

        let mut ncols = OwnedIntegerSexp::new(1)?;
        ncols[0] = b.ncols() as i32;
        out.set_name_and_value(1, "ncols", ncols)?;

        let mut nlyrs = OwnedIntegerSexp::new(1)?;
        nlyrs[0] = b.nlyrs() as i32;
        out.set_name_and_value(2, "nlyrs", nlyrs)?;

        let mut xmin_s = OwnedRealSexp::new(1)?;
        xmin_s[0] = xmin;
        out.set_name_and_value(3, "xmin", xmin_s)?;

        let mut xmax_s = OwnedRealSexp::new(1)?;
        xmax_s[0] = xmax;
        out.set_name_and_value(4, "xmax", xmax_s)?;

        let mut ymin_s = OwnedRealSexp::new(1)?;
        ymin_s[0] = ymin;
        out.set_name_and_value(5, "ymin", ymin_s)?;

        let mut ymax_s = OwnedRealSexp::new(1)?;
        ymax_s[0] = ymax;
        out.set_name_and_value(6, "ymax", ymax_s)?;

        let mut res = OwnedRealSexp::new(2)?;
        res[0] = dx;
        res[1] = dy;
        out.set_name_and_value(7, "res", res)?;

        let mut nodata = OwnedRealSexp::new(1)?;
        nodata[0] = b.nodata();
        out.set_name_and_value(8, "nodata", nodata)?;

        let mut crs = OwnedStringSexp::new(1)?;
        crs.set_elt(0, b.crs_wkt())?;
        out.set_name_and_value(9, "crs", crs)?;

        let layer_names = b.layer_names();
        let mut names_sexp = OwnedStringSexp::new(layer_names.len())?;
        for (i, nm) in layer_names.iter().enumerate() {
            names_sexp.set_elt(i, nm)?;
        }
        out.set_name_and_value(10, "names", names_sexp)?;

        Ok(out.into())
    }

    /// Read a row strip (`0`-based `row_off`, `nrows` rows) as an R numeric matrix
    /// `(nrows * ncols) x nlyrs` with `NA_real_` for nodata cells.
    pub fn read_rows(&self, row_off: i32, nrows: i32) -> savvy::Result<Sexp> {
        if row_off < 0 || nrows <= 0 {
            return Err(savvy::Error::new("row_off must be >= 0 and nrows > 0"));
        }
        let b = self.inner.as_backend();
        let raw = b
            .read_row_strip_col_major(row_off as usize, nrows as usize)
            .map_err(savvy::Error::new)?;
        let strip_cells = (nrows as usize) * b.ncols();
        let nlyr = b.nlyrs();

        let mut out = OwnedRealSexp::new(raw.len())?;
        for (i, &v) in raw.iter().enumerate() {
            if v.is_nan() {
                out.set_na(i)?;
            } else {
                out[i] = v;
            }
        }
        out.set_dim(&[strip_cells as i32, nlyr as i32])?;
        Ok(out.into())
    }

    /// Extract values at `(x, y)` coordinates across all layers as an `(n_points x nlyrs)` matrix.
    pub fn extract_xy(&self, x: RealSexp, y: RealSexp) -> savvy::Result<Sexp> {
        let b = self.inner.as_backend();
        let raw = b
            .extract_xy_col_major(x.as_slice(), y.as_slice(), None)
            .map_err(savvy::Error::new)?;
        let npts = x.len();
        let nlyr = b.nlyrs();

        let mut out = OwnedRealSexp::new(raw.len())?;
        for (i, &v) in raw.iter().enumerate() {
            if v.is_nan() {
                out.set_na(i)?;
            } else {
                out[i] = v;
            }
        }
        out.set_dim(&[npts as i32, nlyr as i32])?;
        Ok(out.into())
    }

    /// Write single-layer raster to ESRI ASCII Grid (`.asc`).
    pub fn write_asc(&self, path: &str) -> savvy::Result<()> {
        match &self.inner {
            RasterBacking::Memory(b) => b.write_asc_file(path).map_err(savvy::Error::new),
            RasterBacking::Stream(b) => {
                let [xmin, _, ymin, _] = b.extent();
                let (dx, dy) = b.resolution();
                let rows = b.nrows();
                let cols = b.ncols();
                let nlyr = b.nlyrs();
                let raw = b.read_row_strip_col_major(0, rows).map_err(savvy::Error::new)?;
                let ncells = rows * cols;
                let mut layers = Vec::with_capacity(nlyr);
                for j in 0..nlyr {
                    layers.push(raw[j * ncells..(j + 1) * ncells].to_vec());
                }
                let mem = InMemorySpatialBackend::from_layers_row_major(
                    rows,
                    cols,
                    xmin,
                    ymin,
                    dx,
                    dy,
                    b.nodata(),
                    b.crs_wkt(),
                    b.layer_names(),
                    layers,
                )
                .map_err(savvy::Error::new)?;
                mem.write_asc_file(path).map_err(savvy::Error::new)
            }
        }
    }

    /// Crop raster stack to `[xmin, xmax] x [ymin, ymax]` in pure Rust.
    pub fn crop(&self, xmin: f64, xmax: f64, ymin: f64, ymax: f64) -> savvy::Result<Self> {
        let cropped = crop_spatial_backend(self.inner.as_backend(), xmin, xmax, ymin, ymax)
            .map_err(savvy::Error::new)?;
        Ok(Self {
            inner: RasterBacking::Memory(Rc::new(cropped)),
        })
    }

    /// Generate a downsampled overview / thumbnail `MaxentRaster` bounded by `max_dim`.
    pub fn preview(&self, max_dim: i32, method: &str) -> savvy::Result<Self> {
        if max_dim < 1 {
            return Err(savvy::Error::new("max_dim must be >= 1"));
        }
        let prev = preview_spatial_backend(self.inner.as_backend(), max_dim as usize, method)
            .map_err(savvy::Error::new)?;
        Ok(Self {
            inner: RasterBacking::Memory(Rc::new(prev)),
        })
    }

    /// Return 1-based cell indices of all valid finite non-NaN cells across all layers.
    pub fn valid_cells(&self) -> savvy::Result<Sexp> {
        let cells = self
            .inner
            .as_backend()
            .valid_cells_1based(DEFAULT_RASTER_STRIP_ROWS)
            .map_err(savvy::Error::new)?;
        let mut out = OwnedIntegerSexp::new(cells.len())?;
        for (i, &c) in cells.iter().enumerate() {
            out[i] = c;
        }
        Ok(out.into())
    }

    /// Map `(x, y)` coordinates to 1-based cell indices (`NA_integer_` if out of bounds).
    pub fn cells_from_xy(&self, x: RealSexp, y: RealSexp, valid_only: bool) -> savvy::Result<Sexp> {
        let cells = self
            .inner
            .as_backend()
            .cells_from_xy_1based(x.as_slice(), y.as_slice(), valid_only)
            .map_err(savvy::Error::new)?;
        let mut out = OwnedIntegerSexp::new(cells.len())?;
        for (i, c) in cells.iter().enumerate() {
            match c {
                Some(idx) => out[i] = *idx,
                None => out.set_na(i)?,
            }
        }
        Ok(out.into())
    }

    /// Return `TRUE` if all layers are backed in memory (`FALSE` if stream-backed lazy).
    pub fn is_in_memory(&self) -> savvy::Result<Sexp> {
        let mut out = OwnedLogicalSexp::new(1)?;
        out.set_elt(0, self.inner.as_backend().is_in_memory())?;
        Ok(out.into())
    }
}

/// @noRd
#[savvy]
#[allow(clippy::too_many_arguments)]
pub fn ffi_featured_space_from_terrio_rast(
    rast: &MaxentRaster,
    sample_indices: IntegerSexp,
    feature_types: StringSexp,
    n_thresholds: i32,
    n_hinges: i32,
    enable_streaming_eval: bool,
    use_cache: bool,
) -> savvy::Result<Sexp> {
    let backend = rast.inner.clone_rc_backend();
    let names_vec = backend.layer_names();
    if names_vec.is_empty() {
        return Err(savvy::Error::new("`rast` has 0 layers."));
    }
    let cfg = parse_feature_config_strict(&feature_types, n_thresholds, n_hinges)?;
    let idx = parse_sample_indices(&sample_indices)?;

    let raster_prov =
        SpatialRasterBackgroundProvider::new(backend).map_err(savvy::Error::new)?;
    let num_points = raster_prov.num_points();
    if num_points == 0 {
        return Err(savvy::Error::new(
            "`rast` contains no finite background cells.",
        ));
    }
    if idx.is_empty() {
        return Err(savvy::Error::new(
            "`sample_indices` must contain at least one occurrence index.",
        ));
    }
    if let Some(&bad) = idx.iter().find(|&&i| i >= num_points) {
        return Err(savvy::Error::new(format!(
            "All sample_indices must lie in [0, {num_points}); got index {bad}."
        )));
    }

    let provider: Box<dyn BackgroundProvider> = if use_cache {
        Box::new(CachingBackgroundProvider::new(Box::new(raster_prov)))
    } else {
        Box::new(raster_prov)
    };

    let mut fs = FeaturedSpace::from_provider_generated(provider, &names_vec, idx, &cfg, &[], None)
        .map_err(map_provider_err)?;
    if enable_streaming_eval {
        fs.set_streaming_eval(true).map_err(map_provider_err)?;
    }
    featured_space_into_sexp(fs, None)
}

/// @noRd
#[savvy]
pub fn ffi_raster_sample_indices_terrio(
    rast: &MaxentRaster,
    cells: IntegerSexp,
) -> savvy::Result<Sexp> {
    let (_, is_finite) =
        scan_backend_finite_cells(rast.inner.as_backend(), DEFAULT_RASTER_STRIP_ROWS)
            .map_err(savvy::Error::new)?;
    let n_cells = is_finite.len();

    let mut prefix = vec![0i32; n_cells];
    let mut running = 0i32;
    for (i, &fin) in is_finite.iter().enumerate() {
        if fin {
            prefix[i] = running;
            running += 1;
        }
    }

    let mut mapped = Vec::with_capacity(cells.len());
    let mut dropped = 0i32;
    for &c in cells.as_slice() {
        if c.is_na() || c < 1 || (c as usize) > n_cells {
            dropped += 1;
            continue;
        }
        let idx0 = (c as usize) - 1;
        if is_finite[idx0] {
            mapped.push(prefix[idx0]);
        } else {
            dropped += 1;
        }
    }

    let mut out = OwnedListSexp::new(2, true)?;
    let mut idx_sexp = OwnedIntegerSexp::new(mapped.len())?;
    idx_sexp.as_mut_slice().copy_from_slice(&mapped);
    out.set_name_and_value(0, "indices", idx_sexp)?;

    let mut drop_sexp = OwnedIntegerSexp::new(1)?;
    drop_sexp[0] = dropped;
    out.set_name_and_value(1, "dropped", drop_sexp)?;

    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_raster_cells_from_xy_terrio(
    rast: &MaxentRaster,
    xs: RealSexp,
    ys: RealSexp,
) -> savvy::Result<Sexp> {
    if xs.len() != ys.len() {
        return Err(savvy::Error::new("xs and ys must have identical length"));
    }
    let b = rast.inner.as_backend();
    let ncols = b.ncols();
    let mut out = OwnedIntegerSexp::new(xs.len())?;
    for (i, (&x, &y)) in xs.as_slice().iter().zip(ys.as_slice().iter()).enumerate() {
        if x.is_na() || y.is_na() {
            out.set_na(i)?;
            continue;
        }
        if let Some((r, c)) = b.world_to_row_col(x, y) {
            out[i] = (r * ncols + c + 1) as i32;
        } else {
            out.set_na(i)?;
        }
    }
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_extract_occurrence_from_terrio_rast(
    rast: &MaxentRaster,
    occurrence_indices: IntegerSexp,
) -> savvy::Result<Sexp> {
    let occ_idx = parse_sample_indices(&occurrence_indices)?;
    let mut provider =
        SpatialRasterBackgroundProvider::new(rast.inner.clone_rc_backend())
            .map_err(savvy::Error::new)?;
    let (n_out, n_lyr, vals) = drain_occurrence_rows_from_provider(&mut provider, &occ_idx)?;

    let mut out = OwnedRealSexp::new(vals.len())?;
    for (i, &v) in vals.iter().enumerate() {
        if v.is_nan() {
            out.set_na(i)?;
        } else {
            out[i] = v;
        }
    }
    out.set_dim(&[n_out as i32, n_lyr as i32])?;
    Ok(out.into())
}

/// Project a trained `FeaturedSpace` over a `MaxentRaster` into memory.
/// @noRd
#[savvy]
pub fn ffi_project_rast_memory(
    fs_ptr: Sexp,
    rast: &MaxentRaster,
    scale: &str,
) -> savvy::Result<MaxentRaster> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let parsed_scale = ProjectionScale::parse(scale).map_err(savvy::Error::new)?;
    let out_mem = Projection::project_spatial_backend(&fs, rast.inner.as_backend(), parsed_scale)
        .map_err(savvy::Error::new)?;
    Ok(MaxentRaster {
        inner: RasterBacking::Memory(Rc::new(out_mem)),
    })
}

/// Stream-project a trained `FeaturedSpace` over a `MaxentRaster` in bounded row strips,
/// invoking `write_strip_fn(row_off_0based, nrows, f32_values_as_double)` per strip.
/// @noRd
#[savvy]
pub fn ffi_project_rast_stream(
    fs_ptr: Sexp,
    rast: &MaxentRaster,
    scale: &str,
    write_strip_fn: Sexp,
) -> savvy::Result<()> {
    write_strip_fn
        .assert_function()
        .map_err(|e| savvy::Error::new(format!("write_strip_fn must be a function: {e}")))?;
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let parsed_scale = ProjectionScale::parse(scale).map_err(savvy::Error::new)?;
    let func = FunctionSexp(write_strip_fn.0);

    let mut noop = NoopObserver;
    let mut sink = |row_off: usize, nrows: usize, vals: &[f32]| -> Result<(), String> {
        let mut r_vals = OwnedRealSexp::new(vals.len()).map_err(|e| format!("{e}"))?;
        for (i, &v) in vals.iter().enumerate() {
            if !v.is_finite() || (v - (-9999.0_f32)).abs() <= 1e-6 {
                r_vals.set_na(i).map_err(|e| format!("{e}"))?;
            } else {
                r_vals[i] = v as f64;
            }
        }
        let mut args = FunctionArgs::new();
        args.add(
            "row_off",
            OwnedIntegerSexp::try_from_scalar(row_off as i32).map_err(|e| format!("{e}"))?,
        )
        .map_err(|e| format!("{e}"))?;
        args.add(
            "nrows",
            OwnedIntegerSexp::try_from_scalar(nrows as i32).map_err(|e| format!("{e}"))?,
        )
        .map_err(|e| format!("{e}"))?;
        args.add("values", r_vals).map_err(|e| format!("{e}"))?;
        func.call(args)
            .map_err(|e| stash_r_callback_error("write_strip_fn", e))?;
        Ok(())
    };

    Projection::project_spatial_backend_with_observer(
        &fs,
        rast.inner.as_backend(),
        parsed_scale,
        DEFAULT_RASTER_STRIP_ROWS,
        &mut noop,
        Some(&mut sink),
    )
    .map_err(map_provider_err)?;
    Ok(())
}

/// @noRd
#[savvy]
#[allow(clippy::too_many_arguments)]
pub fn ffi_compute_permutation_importance_rast(
    fs_ptr: Sexp,
    rast: &MaxentRaster,
    feature_names: StringSexp,
    presence_rows: IntegerSexp,
    presence_cols: IntegerSexp,
    absence_rows: IntegerSexp,
    absence_cols: IntegerSexp,
    seed: i32,
) -> savvy::Result<Sexp> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let names: Vec<String> = feature_names.iter().map(|s| s.to_string()).collect();
    let pr = parse_grid_coord_indices(&presence_rows, "presence_rows")?;
    let pc = parse_grid_coord_indices(&presence_cols, "presence_cols")?;
    let ar = parse_grid_coord_indices(&absence_rows, "absence_rows")?;
    let ac = parse_grid_coord_indices(&absence_cols, "absence_cols")?;

    let rows = importance::permutation_importance_raster(
        &fs,
        rast.inner.as_backend(),
        &names,
        &pr,
        &pc,
        &ar,
        &ac,
        seed as u32,
    )
    .map_err(savvy::Error::new)?;
    importance_rows_to_dataframe(&rows, "permutation_importance")
}

/// @noRd
#[savvy]
pub fn ffi_compute_response_curve_rast(
    fs_ptr: Sexp,
    rast: &MaxentRaster,
    feature_names: StringSexp,
    var_index: i32,
    n_steps: i32,
) -> savvy::Result<Sexp> {
    if var_index < 0 {
        return Err(savvy::Error::new("response_curve: var_index out of range"));
    }
    if n_steps < 2 {
        return Err(savvy::Error::new("response_curve: n_steps must be >= 2"));
    }
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let names: Vec<String> = feature_names.iter().map(|s| s.to_string()).collect();
    let series = response_curve::marginal_raster(
        &fs,
        rast.inner.as_backend(),
        &names,
        var_index as usize,
        n_steps as usize,
    )
    .map_err(savvy::Error::new)?;
    response_curve_to_dataframe(&series)
}

/// @noRd
#[savvy]
pub fn ffi_compute_response_curve_deprecated_rast(
    fs_ptr: Sexp,
    rast: &MaxentRaster,
    feature_names: StringSexp,
    var_index: i32,
    n_steps: i32,
) -> savvy::Result<Sexp> {
    if var_index < 0 {
        return Err(savvy::Error::new("response_curve: var_index out of range"));
    }
    if n_steps < 2 {
        return Err(savvy::Error::new("response_curve: n_steps must be >= 2"));
    }
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let names: Vec<String> = feature_names.iter().map(|s| s.to_string()).collect();
    let series = response_curve::marginal_raster_deprecated(
        &fs,
        rast.inner.as_backend(),
        &names,
        var_index as usize,
        n_steps as usize,
    )
    .map_err(savvy::Error::new)?;
    response_curve_to_dataframe(&series)
}
