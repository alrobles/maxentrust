//! R FFI layer powered by `savvy` (gated behind Cargo feature `r-ffi`).

use crate::*;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, RwLock};

use savvy::{
    ExternalPointerSexp, IntegerSexp, IntoExtPtrSexp, ListSexp, NotAvailableValue,
    OwnedIntegerSexp, OwnedListSexp, OwnedLogicalSexp, OwnedRawSexp, OwnedRealSexp,
    OwnedStringSexp, RawSexp, RealSexp, Sexp, StringSexp, savvy,
};
#[cfg(feature = "terrio-fs")]
use spatial::RasterStack;

/// Pure-Rust GDAL-free multi-layer raster stack backed by `terrio`.
/// @noRd
#[cfg(feature = "terrio-fs")]
#[savvy]
pub struct MaxentRaster {
    pub(crate) inner: Arc<RasterStack>,
}

#[cfg(feature = "terrio-fs")]
#[savvy]
impl MaxentRaster {
    /// Open one or more raster files (GeoTIFF, COG, ESRI ASCII `.asc`, etc.) via `terrio`.
    pub fn open(paths: StringSexp) -> savvy::Result<Self> {
        let vec_paths: Vec<String> = paths.iter().map(|s| s.to_string()).collect();
        let inner = RasterStack::open_files(&vec_paths).map_err(savvy::Error::new)?;
        Ok(Self {
            inner: Arc::new(inner),
        })
    }

    /// Open specific 1-based bands from one or more aligned raster files via `terrio`,
    /// preserving exact band order, duplicates, and requested layer names.
    pub fn open_bands(
        paths: StringSexp,
        bands_1based: IntegerSexp,
        names: StringSexp,
    ) -> savvy::Result<Self> {
        let vec_paths: Vec<String> = paths.iter().map(|s| s.to_string()).collect();
        let mut vec_bands: Vec<usize> = Vec::with_capacity(bands_1based.len());
        for &b in bands_1based.as_slice() {
            if b.is_na() || b < 1 {
                return Err(savvy::Error::new("bands_1based must contain positive integers >= 1"));
            }
            vec_bands.push(b as usize);
        }
        let vec_names: Vec<String> = names.iter().map(|s| s.to_string()).collect();
        let inner =
            RasterStack::open_bands(&vec_paths, &vec_bands, &vec_names).map_err(savvy::Error::new)?;
        Ok(Self {
            inner: Arc::new(inner),
        })
    }

    /// Override layer names in-place (copy-on-write over `Arc<RasterStack>`).
    pub fn set_names(&mut self, names: StringSexp) -> savvy::Result<()> {
        let vec_names: Vec<String> = names.iter().map(|s| s.to_string()).collect();
        Arc::make_mut(&mut self.inner)
            .set_names(vec_names)
            .map_err(savvy::Error::new)
    }

    /// Return a new `MaxentRaster` sharing underlying lazy/memory data with updated layer names.
    pub fn with_names(&self, names: StringSexp) -> savvy::Result<Self> {
        let vec_names: Vec<String> = names.iter().map(|s| s.to_string()).collect();
        let mut cloned = (*self.inner).clone();
        cloned.set_names(vec_names).map_err(savvy::Error::new)?;
        Ok(Self {
            inner: Arc::new(cloned),
        })
    }

    /// Construct an in-memory `MaxentRaster` from a column-major `(ncells x nlayers)` matrix
    /// ordered row-major per layer (matching `terra::values(r, mat = TRUE)`).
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
        use savvy::NotAvailableValue;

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

        let inner = RasterStack::from_layers_row_major(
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
            inner: Arc::new(inner),
        })
    }

    /// Return raster geometry and metadata as a named R list.
    pub fn info(&self) -> savvy::Result<Sexp> {
        let mut out = OwnedListSexp::new(11, true)?;

        let mut nrows = OwnedIntegerSexp::new(1)?;
        nrows[0] = self.inner.rows as i32;
        out.set_name_and_value(0, "nrows", nrows)?;

        let mut ncols = OwnedIntegerSexp::new(1)?;
        ncols[0] = self.inner.cols as i32;
        out.set_name_and_value(1, "ncols", ncols)?;

        let mut nlyrs = OwnedIntegerSexp::new(1)?;
        nlyrs[0] = self.inner.nlyr() as i32;
        out.set_name_and_value(2, "nlyrs", nlyrs)?;

        let mut xmin = OwnedRealSexp::new(1)?;
        xmin[0] = self.inner.x_min;
        out.set_name_and_value(3, "xmin", xmin)?;

        let mut xmax = OwnedRealSexp::new(1)?;
        xmax[0] = self.inner.x_max();
        out.set_name_and_value(4, "xmax", xmax)?;

        let mut ymin = OwnedRealSexp::new(1)?;
        ymin[0] = self.inner.y_min;
        out.set_name_and_value(5, "ymin", ymin)?;

        let mut ymax = OwnedRealSexp::new(1)?;
        ymax[0] = self.inner.y_max();
        out.set_name_and_value(6, "ymax", ymax)?;

        let mut res = OwnedRealSexp::new(2)?;
        res[0] = self.inner.cell_size_x;
        res[1] = self.inner.cell_size_y;
        out.set_name_and_value(7, "res", res)?;

        let mut nodata = OwnedRealSexp::new(1)?;
        nodata[0] = self.inner.nodata;
        out.set_name_and_value(8, "nodata", nodata)?;

        let mut crs = OwnedStringSexp::new(1)?;
        crs.set_elt(0, &self.inner.crs_wkt)?;
        out.set_name_and_value(9, "crs", crs)?;

        let layer_names = self.inner.names();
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
        let raw = self
            .inner
            .read_row_strip_col_major(row_off as usize, nrows as usize)
            .map_err(savvy::Error::new)?;
        let strip_cells = (nrows as usize) * self.inner.cols;
        let nlyr = self.inner.nlyr();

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
        let raw = self
            .inner
            .extract_xy_col_major(x.as_slice(), y.as_slice())
            .map_err(savvy::Error::new)?;
        let npts = x.len();
        let nlyr = self.inner.nlyr();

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

    /// Write raster stack to GeoTIFF (`.tif`) or single-layer ESRI ASCII Grid (`.asc`).
    pub fn write(&self, path: &str) -> savvy::Result<()> {
        self.inner.write_to_file(path).map_err(savvy::Error::new)
    }

    /// Crop raster stack to `[xmin, xmax] x [ymin, ymax]` in pure Rust.
    pub fn crop(&self, xmin: f64, xmax: f64, ymin: f64, ymax: f64) -> savvy::Result<Self> {
        let inner = self
            .inner
            .crop(xmin, xmax, ymin, ymax)
            .map_err(savvy::Error::new)?;
        Ok(Self {
            inner: Arc::new(inner),
        })
    }

    /// Reproject / resample raster stack via pure-Rust `terrio::ops::warp::warp`.
    /// Pass `res_x <= 0.0` or `res_y <= 0.0` for automatic output resolution.
    pub fn warp(
        &self,
        target_crs: &str,
        res_x: f64,
        res_y: f64,
        method: &str,
    ) -> savvy::Result<Self> {
        use savvy::NotAvailableValue;
        let res = if res_x.is_na()
            || res_y.is_na()
            || !res_x.is_finite()
            || !res_y.is_finite()
            || res_x <= 0.0
            || res_y <= 0.0
        {
            None
        } else {
            Some((res_x, res_y))
        };
        let inner = self
            .inner
            .warp(target_crs, res, method)
            .map_err(savvy::Error::new)?;
        Ok(Self {
            inner: Arc::new(inner),
        })
    }

    /// Return 1-based cell indices of all valid finite non-NaN cells across all layers.
    pub fn valid_cells(&self) -> savvy::Result<Sexp> {
        let cells = self.inner.valid_cells_1based().map_err(savvy::Error::new)?;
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

    /// Extract values at `(x, y)` coordinates (optionally transforming from `src_crs`
    /// when non-empty) across all layers as an `(n_points x nlyrs)` matrix.
    pub fn extract_xy_crs(&self, x: RealSexp, y: RealSexp, src_crs: &str) -> savvy::Result<Sexp> {
        let crs_opt = if src_crs.trim().is_empty() {
            None
        } else {
            Some(src_crs)
        };
        let raw = self
            .inner
            .extract_xy_crs_col_major(x.as_slice(), y.as_slice(), crs_opt)
            .map_err(savvy::Error::new)?;
        let npts = x.len();
        let nlyr = self.inner.nlyr();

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

    /// Mask (and optionally crop) raster stack to an accessible-area (`M`) polygon
    /// given as inline WKT, inline GeoJSON, or a vector file path.
    pub fn mask_by_geometry(
        &self,
        geom_input: &str,
        geom_crs: &str,
        crop_to_bbox: bool,
        touches: bool,
    ) -> savvy::Result<Self> {
        let crs_opt = if geom_crs.trim().is_empty() {
            None
        } else {
            Some(geom_crs)
        };
        let inner = self
            .inner
            .mask_by_geometry(geom_input, crs_opt, crop_to_bbox, touches)
            .map_err(savvy::Error::new)?;
        Ok(Self {
            inner: Arc::new(inner),
        })
    }

    /// Generate a downsampled overview / thumbnail `MaxentRaster` bounded by `max_dim`
    /// along its longest axis via `terrio::LazyRaster::read_resampled`.
    pub fn preview(&self, max_dim: i32, method: &str) -> savvy::Result<Self> {
        if max_dim < 1 {
            return Err(savvy::Error::new("max_dim must be >= 1"));
        }
        let inner = self
            .inner
            .preview(max_dim as usize, method)
            .map_err(savvy::Error::new)?;
        Ok(Self {
            inner: Arc::new(inner),
        })
    }

    /// Return `TRUE` if all layers are backed in memory (`FALSE` if file-backed lazy).
    pub fn is_in_memory(&self) -> savvy::Result<Sexp> {
        let mut out = OwnedLogicalSexp::new(1)?;
        out.set_elt(0, self.inner.is_in_memory())?;
        Ok(out.into())
    }
}

/// Return Runtime Metadata for the Compiled Rust and `terrio` Backend
///
/// @return Named list with `engine`, `terrio_version`, and `gdal_free`.
/// @export
#[savvy]
pub fn maxentrust_backend_info() -> savvy::Result<Sexp> {
    let mut out = OwnedListSexp::new(3, true)?;
    let has_terrio = cfg!(feature = "terrio-fs");

    let mut engine = OwnedStringSexp::new(1)?;
    engine.set_elt(
        0,
        if has_terrio {
            "rust+savvy+terrio"
        } else {
            "rust+savvy"
        },
    )?;
    out.set_name_and_value(0, "engine", engine)?;

    let mut terrio_ver = OwnedStringSexp::new(1)?;
    if has_terrio {
        terrio_ver.set_elt(0, "0.13.1")?;
    } else {
        terrio_ver.set_na(0)?;
    }
    out.set_name_and_value(1, "terrio_version", terrio_ver)?;

    let mut gdal_free = OwnedLogicalSexp::new(1)?;
    gdal_free.set_elt(0, true)?;
    out.set_name_and_value(2, "gdal_free", gdal_free)?;

    Ok(out.into())
}

// ============================================================================
// Phase 2: Feature External-Pointer Handle & FFI Entry Points
// ============================================================================

const FEATURE_HANDLE_MAGIC: u64 = 0x4D41_5845_4E54_4654; // "MAXENTFT"

struct FeatureHandle {
    magic: u64,
    inner: Arc<RwLock<Feature>>,
}

impl IntoExtPtrSexp for FeatureHandle {}

/// RAII guard pushing a `SEXP` onto R's `PROTECT` stack (`Rf_protect`) without R heap
/// allocation and removing it by pointer (`Rf_unprotect_ptr`) on `Drop`.
struct RProtectGuard(savvy::ffi::SEXP);

impl RProtectGuard {
    #[inline]
    fn new(sexp: savvy::ffi::SEXP) -> Self {
        unsafe { Rf_protect(sexp) };
        Self(sexp)
    }
}

impl Drop for RProtectGuard {
    #[inline]
    fn drop(&mut self) {
        unsafe { Rf_unprotect_ptr(self.0) };
    }
}

#[inline]
fn feature_tag_symbol() -> savvy::ffi::SEXP {
    unsafe { Rf_install(c"maxentrust_feature_tag".as_ptr()) }
}

#[inline]
fn fs_tag_symbol() -> savvy::ffi::SEXP {
    unsafe { Rf_install(c"maxentrust_fs_tag".as_ptr()) }
}

#[inline]
fn map_provider_err(msg: String) -> savvy::Error {
    if let Some(aborted) = provider::take_pending_r_abort() {
        aborted
    } else {
        savvy::Error::new(msg)
    }
}

/// Wrap an owned [`Feature`] into a GC-safe, class-tagged R external pointer (`EXTPTRSXP`).
pub fn feature_into_sexp(feature: Feature) -> savvy::Result<Sexp> {
    feature_arc_into_sexp(Arc::new(RwLock::new(feature)))
}

/// Wrap a shared [`Arc<RwLock<Feature>>`] into a GC-safe, class-tagged R external pointer.
pub fn feature_arc_into_sexp(inner: Arc<RwLock<Feature>>) -> savvy::Result<Sexp> {
    let mut ext = FeatureHandle {
        magic: FEATURE_HANDLE_MAGIC,
        inner,
    }
    .into_external_pointer();
    let _guard = RProtectGuard::new(ext.0);
    unsafe { R_SetExternalPtrTag(ext.0, feature_tag_symbol()) };
    ext.set_class(["MaxentFeature", "externalptr"])?;
    Ok(ext)
}

/// Extract a shared [`Arc<RwLock<Feature>>`] from a validated `"MaxentFeature"` external pointer.
///
/// Used both by Phase 2 feature evaluation/introspection and by Phase 3 `FeaturedSpace`
/// so mutations to `lambda`, `expectation`, `sample_expectation`, and `sample_deviation`
/// during training are immediately visible through existing R feature pointers.
pub fn extract_feature_arc(sexp: Sexp) -> savvy::Result<Arc<RwLock<Feature>>> {
    sexp.assert_external_pointer()?;
    let has_feature_class = sexp
        .get_class()
        .is_some_and(|classes| classes.contains(&"MaxentFeature"));
    if !has_feature_class {
        return Err(savvy::Error::new(
            "Expected an external pointer of class 'MaxentFeature'",
        ));
    }
    let raw_sexp = sexp.0;
    let ext = ExternalPointerSexp::try_from(sexp)?;
    let ptr = unsafe { ext.cast_unchecked::<FeatureHandle>() };
    if ptr.is_null() {
        return Err(savvy::Error::new(
            "Invalid (null) MaxentFeature external pointer",
        ));
    }
    if unsafe { R_ExternalPtrTag(raw_sexp) != feature_tag_symbol() } {
        return Err(savvy::Error::new(
            "Corrupted MaxentFeature external pointer tag",
        ));
    }
    let handle = unsafe { &*ptr };
    if handle.magic != FEATURE_HANDLE_MAGIC {
        return Err(savvy::Error::new(
            "Corrupted MaxentFeature external pointer tag",
        ));
    }
    Ok(Arc::clone(&handle.inner))
}

/// Extract a vector of shared [`Arc<RwLock<Feature>>`] handles from an R list of feature pointers.
pub fn extract_feature_list(list: ListSexp) -> savvy::Result<Vec<Arc<RwLock<Feature>>>> {
    let mut out = Vec::with_capacity(list.len());
    for elem in list.values_iter() {
        out.push(extract_feature_arc(elem)?);
    }
    Ok(out)
}

fn real_sexp_to_arc_vec(values: &RealSexp) -> Arc<Vec<f64>> {
    let v: Vec<f64> = values
        .as_slice()
        .iter()
        .map(|&x| if x.is_na() || x.is_nan() { f64::NAN } else { x })
        .collect();
    Arc::new(v)
}

/// @noRd
#[savvy]
pub fn ffi_create_linear_feature(
    values: RealSexp,
    name: &str,
    min_val: f64,
    max_val: f64,
) -> savvy::Result<Sexp> {
    let f = Feature::new_linear(real_sexp_to_arc_vec(&values), name, min_val, max_val);
    feature_into_sexp(f)
}

/// @noRd
#[savvy]
pub fn ffi_create_quadratic_feature(
    values: RealSexp,
    name: &str,
    min_val: f64,
    max_val: f64,
) -> savvy::Result<Sexp> {
    let f = Feature::new_quadratic(real_sexp_to_arc_vec(&values), name, min_val, max_val);
    feature_into_sexp(f)
}

/// @noRd
#[savvy]
#[allow(clippy::too_many_arguments)]
pub fn ffi_create_product_feature(
    values1: RealSexp,
    values2: RealSexp,
    name: &str,
    min1: f64,
    max1: f64,
    min2: f64,
    max2: f64,
) -> savvy::Result<Sexp> {
    let f = Feature::new_product(
        real_sexp_to_arc_vec(&values1),
        real_sexp_to_arc_vec(&values2),
        name,
        min1,
        max1,
        min2,
        max2,
    )
    .map_err(savvy::Error::new)?;
    feature_into_sexp(f)
}

/// @noRd
#[savvy]
pub fn ffi_create_threshold_feature(
    values: RealSexp,
    name: &str,
    threshold: f64,
) -> savvy::Result<Sexp> {
    let f = Feature::new_threshold(real_sexp_to_arc_vec(&values), name, threshold);
    feature_into_sexp(f)
}

/// @noRd
#[savvy]
pub fn ffi_create_hinge_feature(
    values: RealSexp,
    name: &str,
    min_knot: f64,
    max_knot: f64,
    is_reverse: bool,
) -> savvy::Result<Sexp> {
    let f = Feature::new_hinge(
        real_sexp_to_arc_vec(&values),
        name,
        min_knot,
        max_knot,
        is_reverse,
    )
    .map_err(savvy::Error::new)?;
    feature_into_sexp(f)
}

/// @noRd
#[savvy]
pub fn ffi_create_binary_feature(
    values: RealSexp,
    name: &str,
    target: f64,
) -> savvy::Result<Sexp> {
    let f = Feature::new_binary(real_sexp_to_arc_vec(&values), name, target);
    feature_into_sexp(f)
}

/// @noRd
#[savvy]
pub fn ffi_feature_eval(feature_ptr: Sexp, index: i32) -> savvy::Result<Sexp> {
    let arc = extract_feature_arc(feature_ptr)?;
    let guard = arc
        .read()
        .map_err(|_| savvy::Error::new("MaxentFeature lock poisoned"))?;
    if index < 0 || (index as usize) >= guard.size() {
        return Err(savvy::Error::new(format!(
            "feature_eval: index {} out of range [0, {})",
            index,
            guard.size()
        )));
    }
    let val = guard.try_eval(index as usize).map_err(savvy::Error::new)?;
    let mut out = OwnedRealSexp::new(1)?;
    out[0] = val;
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_feature_get_info(feature_ptr: Sexp) -> savvy::Result<Sexp> {
    let arc = extract_feature_arc(feature_ptr)?;
    let guard = arc
        .read()
        .map_err(|_| savvy::Error::new("MaxentFeature lock poisoned"))?;

    let mut out = OwnedListSexp::new(6, true)?;

    let mut name = OwnedStringSexp::new(1)?;
    name.set_elt(0, guard.name())?;
    out.set_name_and_value(0, "name", name)?;

    let mut ftype = OwnedStringSexp::new(1)?;
    ftype.set_elt(0, guard.type_name())?;
    out.set_name_and_value(1, "type", ftype)?;

    let mut lambda = OwnedRealSexp::new(1)?;
    lambda[0] = guard.lambda();
    out.set_name_and_value(2, "lambda", lambda)?;

    let mut min_v = OwnedRealSexp::new(1)?;
    min_v[0] = guard.min_val();
    out.set_name_and_value(3, "min", min_v)?;

    let mut max_v = OwnedRealSexp::new(1)?;
    max_v[0] = guard.max_val();
    out.set_name_and_value(4, "max", max_v)?;

    let mut size = OwnedIntegerSexp::new(1)?;
    size[0] = guard.size() as i32;
    out.set_name_and_value(5, "size", size)?;

    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_generate_features(
    data_list: ListSexp,
    feature_types: StringSexp,
    n_thresholds: i32,
    n_hinges: i32,
    categorical_indices: IntegerSexp,
) -> savvy::Result<Sexp> {
    let mut data: Vec<(String, Arc<Vec<f64>>)> = Vec::with_capacity(data_list.len());
    for (nm, val_sexp) in data_list.iter() {
        let real_vec = RealSexp::try_from(val_sexp)?;
        data.push((nm.to_string(), real_sexp_to_arc_vec(&real_vec)));
    }

    let n_thresh = n_thresholds.max(0) as usize;
    let n_hng = n_hinges.max(0) as usize;
    let cfg = FeatureConfig::from_type_names(feature_types.iter(), n_thresh, n_hng);

    let cat_idx: Vec<usize> = categorical_indices
        .as_slice()
        .iter()
        .copied()
        .filter(|&idx| idx >= 0)
        .map(|idx| idx as usize)
        .collect();

    let features = FeatureGenerator::generate_shared(&data, &cfg, &cat_idx);

    let mut out = OwnedListSexp::new(features.len(), true)?;
    for (i, feat) in features.into_iter().enumerate() {
        let fname = feat.name.clone();
        let ext = feature_into_sexp(feat)?;
        let _ext_guard = RProtectGuard::new(ext.0);
        out.set_name_and_value(i, &fname, ext)?;
    }
    Ok(out.into())
}

// ============================================================================
// Phase 3: FeaturedSpace, Streaming Providers & Sequential Optimizer FFI
// ============================================================================

const FEATURED_SPACE_HANDLE_MAGIC: u64 = 0x4D41_5845_4E54_4653; // "MAXENTFS"

struct FeaturedSpaceHandle {
    magic: u64,
    inner: Rc<RefCell<FeaturedSpace>>,
}

impl IntoExtPtrSexp for FeaturedSpaceHandle {}

unsafe extern "C" {
    fn R_ExternalPtrAddr(s: savvy::ffi::SEXP) -> *mut std::os::raw::c_void;
    fn R_SetExternalPtrAddr(s: savvy::ffi::SEXP, p: *mut std::os::raw::c_void);
    fn R_ExternalPtrTag(s: savvy::ffi::SEXP) -> savvy::ffi::SEXP;
    fn R_SetExternalPtrTag(s: savvy::ffi::SEXP, tag: savvy::ffi::SEXP);
    fn R_ClearExternalPtr(s: savvy::ffi::SEXP);
    fn R_RegisterCFinalizerEx(
        s: savvy::ffi::SEXP,
        fun: Option<unsafe extern "C" fn(savvy::ffi::SEXP)>,
        onexit: std::os::raw::c_int,
    );
    fn Rf_install(name: *const std::os::raw::c_char) -> savvy::ffi::SEXP;
    fn Rf_protect(s: savvy::ffi::SEXP) -> savvy::ffi::SEXP;
    fn Rf_unprotect_ptr(s: savvy::ffi::SEXP);
}

unsafe extern "C" fn rehydrated_featured_space_finalizer(x: savvy::ffi::SEXP) {
    let p = unsafe { R_ExternalPtrAddr(x) };
    if !p.is_null() {
        let rust_obj = unsafe { Box::from_raw(p as *mut FeaturedSpaceHandle) };
        drop(rust_obj);
    }
    unsafe { R_ClearExternalPtr(x) };
}

fn attach_featured_space_raw_attr(mut fs_sexp: Sexp, fs: &FeaturedSpace) -> savvy::Result<()> {
    let bytes = fs.to_model_bytes().map_err(savvy::Error::new)?;
    let raw = OwnedRawSexp::try_from_slice(&bytes)?;
    fs_sexp.set_attrib("maxentrust_raw", Sexp(raw.inner()))?;
    drop(raw);
    Ok(())
}

/// Wrap an owned [`FeaturedSpace`] into a GC-safe, class-tagged R external pointer (`EXTPTRSXP`),
/// attaching `"feature_ptrs"` and `"maxentrust_raw"` so `maxent_extract_lambdas()`, R GC lifetime
/// contracts, and transparent `saveRDS()` / `readRDS()` rehydration work 1:1.
pub fn featured_space_into_sexp(
    fs: FeaturedSpace,
    feature_ptrs_attr: Option<Sexp>,
) -> savvy::Result<Sexp> {
    let _attr_guard = feature_ptrs_attr.as_ref().map(|s| RProtectGuard::new(s.0));
    let raw_bytes = fs.to_model_bytes().map_err(savvy::Error::new)?;
    let raw_attr = OwnedRawSexp::try_from_slice(&raw_bytes)?;

    let mut owned_feat_list: Option<OwnedListSexp> = None;
    let attr_sexp = match feature_ptrs_attr {
        Some(s) => s,
        None => {
            let feats = fs.features();
            let mut list = OwnedListSexp::new(feats.len(), true)?;
            for (i, arc) in feats.iter().enumerate() {
                let fname = arc
                    .read()
                    .map_err(|_| savvy::Error::new("MaxentFeature lock poisoned"))?
                    .name()
                    .to_string();
                let ext = feature_arc_into_sexp(Arc::clone(arc))?;
                let _ext_guard = RProtectGuard::new(ext.0);
                list.set_name_and_value(i, &fname, ext)?;
            }
            let s = Sexp(list.inner());
            owned_feat_list = Some(list);
            s
        }
    };

    let mut ext = FeaturedSpaceHandle {
        magic: FEATURED_SPACE_HANDLE_MAGIC,
        inner: Rc::new(RefCell::new(fs)),
    }
    .into_external_pointer();
    let _guard = RProtectGuard::new(ext.0);
    unsafe { R_SetExternalPtrTag(ext.0, fs_tag_symbol()) };
    ext.set_class(["MaxentFeaturedSpace", "externalptr"])?;
    ext.set_attrib("feature_ptrs", attr_sexp)?;
    ext.set_attrib("maxentrust_raw", Sexp(raw_attr.inner()))?;
    drop(owned_feat_list);
    drop(raw_attr);
    Ok(ext)
}

/// Extract a shared [`Rc<RefCell<FeaturedSpace>>`] from a validated `"MaxentFeaturedSpace"` pointer,
/// transparently rehydrating `<pointer: (nil)>` external pointers in-place from `"maxentrust_raw"`
/// after `saveRDS()` / `readRDS()`.
pub fn extract_featured_space_rc(sexp: Sexp) -> savvy::Result<Rc<RefCell<FeaturedSpace>>> {
    sexp.assert_external_pointer()?;
    let has_fs_class = sexp
        .get_class()
        .is_some_and(|classes| classes.contains(&"MaxentFeaturedSpace"));
    if !has_fs_class {
        return Err(savvy::Error::new(
            "Expected an external pointer of class 'MaxentFeaturedSpace'",
        ));
    }
    let raw_sexp = sexp.0;
    let ext = ExternalPointerSexp::try_from(sexp)?;
    let ptr = unsafe { ext.cast_unchecked::<FeaturedSpaceHandle>() };
    if ptr.is_null() {
        let _sexp_guard = RProtectGuard::new(raw_sexp);
        if let Some(raw_attr) = Sexp(raw_sexp).get_attrib("maxentrust_raw")?
            && raw_attr.is_raw()
        {
            let _raw_guard = RProtectGuard::new(raw_attr.0);
            let raw = RawSexp::try_from(raw_attr)?;
            let fs = FeaturedSpace::from_model_bytes(raw.as_slice()).map_err(savvy::Error::new)?;

            let feats = fs.features();
            let mut feat_list = OwnedListSexp::new(feats.len(), true)?;
            for (i, arc) in feats.iter().enumerate() {
                let fname = arc
                    .read()
                    .map_err(|_| savvy::Error::new("MaxentFeature lock poisoned"))?
                    .name()
                    .to_string();
                let f_ext = feature_arc_into_sexp(Arc::clone(arc))?;
                let _f_guard = RProtectGuard::new(f_ext.0);
                feat_list.set_name_and_value(i, &fname, f_ext)?;
            }

            let rc = Rc::new(RefCell::new(fs));
            let boxed = Box::new(FeaturedSpaceHandle {
                magic: FEATURED_SPACE_HANDLE_MAGIC,
                inner: Rc::clone(&rc),
            });
            let raw_handle_ptr = Box::into_raw(boxed);
            unsafe {
                R_SetExternalPtrAddr(raw_sexp, raw_handle_ptr as *mut std::os::raw::c_void);
                R_SetExternalPtrTag(raw_sexp, fs_tag_symbol());
                R_RegisterCFinalizerEx(raw_sexp, Some(rehydrated_featured_space_finalizer), 1);
            }
            let mut mutable_sexp = Sexp(raw_sexp);
            mutable_sexp.set_attrib("feature_ptrs", Sexp(feat_list.inner()))?;
            drop(feat_list);
            return Ok(rc);
        }
        return Err(savvy::Error::new(
            "Invalid (null) MaxentFeaturedSpace external pointer",
        ));
    }
    if unsafe { R_ExternalPtrTag(raw_sexp) != fs_tag_symbol() } {
        return Err(savvy::Error::new(
            "Corrupted MaxentFeaturedSpace external pointer tag",
        ));
    }
    let handle = unsafe { &*ptr };
    if handle.magic != FEATURED_SPACE_HANDLE_MAGIC {
        return Err(savvy::Error::new(
            "Corrupted MaxentFeaturedSpace external pointer tag",
        ));
    }
    Ok(Rc::clone(&handle.inner))
}

fn parse_sample_indices(sample_indices: &IntegerSexp) -> savvy::Result<Vec<usize>> {
    let mut out = Vec::with_capacity(sample_indices.len());
    for &idx in sample_indices.as_slice() {
        if idx.is_na() || idx < 0 {
            return Err(savvy::Error::new(format!(
                "FeaturedSpace: sample index ({idx}) must be non-negative and non-NA"
            )));
        }
        out.push(idx as usize);
    }
    Ok(out)
}

fn parse_feature_config_strict(
    feature_types: &StringSexp,
    n_thresholds: i32,
    n_hinges: i32,
) -> savvy::Result<FeatureConfig> {
    let mut cfg = FeatureConfig {
        linear: false,
        quadratic: false,
        product: false,
        threshold: false,
        hinge: false,
        n_thresholds: n_thresholds.max(0) as usize,
        n_hinges: n_hinges.max(0) as usize,
    };
    for t in feature_types.iter() {
        match t {
            "linear" => cfg.linear = true,
            "quadratic" => cfg.quadratic = true,
            "product" => cfg.product = true,
            "threshold" => cfg.threshold = true,
            "hinge" => cfg.hinge = true,
            other => {
                return Err(savvy::Error::new(format!(
                    "unknown feature type '{other}'"
                )));
            }
        }
    }
    Ok(cfg)
}

fn drain_occurrence_rows_from_provider(
    provider: &mut dyn BackgroundProvider,
    occurrence_indices: &[usize],
) -> savvy::Result<(usize, usize, Vec<f64>)> {
    let num_points = provider.num_points();
    let num_layers = provider.num_layers();
    for &idx in occurrence_indices {
        if idx >= num_points {
            return Err(savvy::Error::new(format!(
                "occurrence index {idx} out of range [0, {num_points})"
            )));
        }
    }

    provider.reset().map_err(map_provider_err)?;
    let n_out = occurrence_indices.len();
    let mut out = vec![f64::NAN; n_out * num_layers];
    let mut order: Vec<usize> = (0..n_out).collect();
    order.sort_by_key(|&a| occurrence_indices[a]);

    let mut next_pick = 0usize;
    let mut global_row = 0usize;
    while let Some(tile) = provider.next_tile().map_err(map_provider_err)? {
        if tile.nrows == 0 {
            break;
        }
        let tile_end = global_row + tile.nrows;
        while next_pick < order.len() {
            let out_row = order[next_pick];
            let wanted = occurrence_indices[out_row];
            if wanted >= tile_end {
                break;
            }
            if wanted >= global_row {
                let local = wanted - global_row;
                for j in 0..num_layers {
                    out[j * n_out + out_row] = tile.get(local, j);
                }
            }
            next_pick += 1;
        }
        global_row = tile_end;
    }

    if global_row != num_points {
        return Err(savvy::Error::new(format!(
            "stream row count ({global_row}) did not match declared num_points ({num_points})"
        )));
    }
    Ok((n_out, num_layers, out))
}

/// @noRd
#[savvy]
pub fn ffi_featured_space_create(
    num_points: i32,
    sample_indices: IntegerSexp,
    feature_ptrs: ListSexp,
    bias_weights: RealSexp,
) -> savvy::Result<Sexp> {
    if num_points < 0 {
        return Err(savvy::Error::new(
            "FeaturedSpace: num_points must be non-negative",
        ));
    }
    let idx = parse_sample_indices(&sample_indices)?;
    let features = extract_feature_list(ListSexp(feature_ptrs.inner()))?;
    let bw = if bias_weights.is_empty() {
        None
    } else {
        Some(
            bias_weights
                .as_slice()
                .iter()
                .map(|&v| if v.is_na() || v.is_nan() { f64::NAN } else { v })
                .collect(),
        )
    };

    let fs = FeaturedSpace::new(num_points as usize, idx, features, bw)
        .map_err(savvy::Error::new)?;
    featured_space_into_sexp(fs, Some(Sexp(feature_ptrs.inner())))
}

/// @noRd
#[savvy]
pub fn ffi_featured_space_info(fs_ptr: Sexp) -> savvy::Result<Sexp> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;

    let mut out = OwnedListSexp::new(6, true)?;

    let mut np = OwnedIntegerSexp::new(1)?;
    np[0] = fs.num_points() as i32;
    out.set_name_and_value(0, "num_points", np)?;

    let mut ns = OwnedIntegerSexp::new(1)?;
    ns[0] = fs.num_samples() as i32;
    out.set_name_and_value(1, "num_samples", ns)?;

    let mut nf = OwnedIntegerSexp::new(1)?;
    nf[0] = fs.num_features() as i32;
    out.set_name_and_value(2, "num_features", nf)?;

    let mut dn = OwnedRealSexp::new(1)?;
    dn[0] = fs.get_density_normalizer();
    out.set_name_and_value(3, "density_normalizer", dn)?;

    let mut lpn = OwnedRealSexp::new(1)?;
    lpn[0] = fs.get_linear_predictor_normalizer();
    out.set_name_and_value(4, "linear_predictor_normalizer", lpn)?;

    let mut hb = OwnedLogicalSexp::new(1)?;
    hb.set_elt(0, fs.has_bias())?;
    out.set_name_and_value(5, "has_bias", hb)?;

    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_set_sample_expectations(
    fs_ptr: Sexp,
    beta_multiplier: f64,
    min_deviation: f64,
) -> savvy::Result<()> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let mut fs = rc
        .try_borrow_mut()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already borrowed"))?;
    fs.set_sample_expectations(beta_multiplier, min_deviation)
        .map_err(map_provider_err)
}

/// @noRd
#[savvy]
pub fn ffi_train(
    fs_ptr: Sexp,
    max_iter: i32,
    convergence: f64,
    beta_multiplier: f64,
    min_deviation: f64,
) -> savvy::Result<Sexp> {
    let fs_raw = fs_ptr.0;
    let rc = extract_featured_space_rc(fs_ptr)?;
    let mut fs = rc
        .try_borrow_mut()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already borrowed"))?;
    let r = fs
        .train(
            max_iter.max(0) as usize,
            convergence,
            beta_multiplier,
            min_deviation,
        )
        .map_err(map_provider_err)?;
    attach_featured_space_raw_attr(Sexp(fs_raw), &fs)?;

    let mut out = OwnedListSexp::new(5, true)?;

    let mut loss = OwnedRealSexp::new(1)?;
    loss[0] = r.loss;
    out.set_name_and_value(0, "loss", loss)?;

    let mut ent = OwnedRealSexp::new(1)?;
    ent[0] = r.entropy;
    out.set_name_and_value(1, "entropy", ent)?;

    let mut iters = OwnedIntegerSexp::new(1)?;
    iters[0] = r.iterations as i32;
    out.set_name_and_value(2, "iterations", iters)?;

    let mut conv = OwnedLogicalSexp::new(1)?;
    conv.set_elt(0, r.converged)?;
    out.set_name_and_value(3, "converged", conv)?;

    let mut lams = OwnedRealSexp::new(r.lambdas.len())?;
    lams.as_mut_slice().copy_from_slice(&r.lambdas);
    out.set_name_and_value(4, "lambdas", lams)?;

    Ok(out.into())
}

/// @noRd
#[savvy]
#[allow(clippy::too_many_arguments)]
pub fn ffi_sequential_train(
    fs_ptr: Sexp,
    max_iter: i32,
    convergence: f64,
    beta_multiplier: f64,
    min_deviation: f64,
    parallel_update_frequency: i32,
    disable_convergence_test: bool,
    trajectory_iterations: IntegerSexp,
) -> savvy::Result<Sexp> {
    let fs_raw = fs_ptr.0;
    let rc = extract_featured_space_rc(fs_ptr)?;
    let mut fs = rc
        .try_borrow_mut()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already borrowed"))?;

    let params = SequentialParams {
        max_iter: max_iter.max(0) as usize,
        convergence_threshold: convergence,
        beta_multiplier,
        min_deviation,
        parallel_update_frequency: parallel_update_frequency.max(0) as usize,
        disable_convergence_test,
        ..SequentialParams::default()
    };

    let checkpoints: Vec<i32> = trajectory_iterations
        .as_slice()
        .iter()
        .copied()
        .filter(|v| !v.is_na())
        .collect();

    let nfeat = fs.num_features();
    let (r, snaps) = {
        let mut opt = Sequential::new(&mut fs, params).map_err(map_provider_err)?;
        opt.fit_with_checkpoints(&checkpoints)
            .map_err(map_provider_err)?
    };
    attach_featured_space_raw_attr(Sexp(fs_raw), &fs)?;

    let nrows = snaps.len();
    let mut traj = OwnedListSexp::new(3 + nfeat, true)?;

    let mut col_iter = OwnedIntegerSexp::new(nrows)?;
    let mut col_loss = OwnedRealSexp::new(nrows)?;
    let mut col_ent = OwnedRealSexp::new(nrows)?;
    for (i, s) in snaps.iter().enumerate() {
        col_iter[i] = s.iteration;
        col_loss[i] = s.loss;
        col_ent[i] = s.entropy;
    }
    traj.set_name_and_value(0, "iteration", col_iter)?;
    traj.set_name_and_value(1, "loss", col_loss)?;
    traj.set_name_and_value(2, "entropy", col_ent)?;

    for j in 0..nfeat {
        let mut col_lam = OwnedRealSexp::new(nrows)?;
        for (i, s) in snaps.iter().enumerate() {
            col_lam[i] = s.lambdas[j];
        }
        let col_name = format!("lambda_{j}");
        traj.set_name_and_value(3 + j, &col_name, col_lam)?;
    }

    set_dataframe_attrs_owned(&mut traj, nrows)?;

    let mut out = OwnedListSexp::new(6, true)?;

    let mut loss = OwnedRealSexp::new(1)?;
    loss[0] = r.loss;
    out.set_name_and_value(0, "loss", loss)?;

    let mut ent = OwnedRealSexp::new(1)?;
    ent[0] = r.entropy;
    out.set_name_and_value(1, "entropy", ent)?;

    let mut iters = OwnedIntegerSexp::new(1)?;
    iters[0] = r.iterations as i32;
    out.set_name_and_value(2, "iterations", iters)?;

    let mut conv = OwnedLogicalSexp::new(1)?;
    conv.set_elt(0, r.converged)?;
    out.set_name_and_value(3, "converged", conv)?;

    let mut lams = OwnedRealSexp::new(r.lambdas.len())?;
    lams.as_mut_slice().copy_from_slice(&r.lambdas);
    out.set_name_and_value(4, "lambdas", lams)?;

    out.set_name_and_value(5, "trajectory", traj)?;

    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_predict(fs_ptr: Sexp, new_data: RealSexp) -> savvy::Result<Sexp> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;

    let dims = new_data
        .get_dim()
        .ok_or_else(|| savvy::Error::new("maxent_predict: new_data must be a numeric matrix"))?;
    if dims.len() != 2 {
        return Err(savvy::Error::new(
            "maxent_predict: new_data must be a 2-D numeric matrix",
        ));
    }
    let n_rows = dims[0].max(0) as usize;
    let n_cols = dims[1].max(0) as usize;

    let scores = fs
        .predict_matrix_col_major(new_data.as_slice(), n_rows, n_cols)
        .map_err(savvy::Error::new)?;
    let mut out = OwnedRealSexp::new(scores.len())?;
    out.as_mut_slice().copy_from_slice(&scores);
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_predict_env_raw_java(fs_ptr: Sexp, env_data: RealSexp) -> savvy::Result<Sexp> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;

    let dims = env_data
        .get_dim()
        .ok_or_else(|| savvy::Error::new("env_data must be a numeric matrix"))?;
    if dims.len() != 2 {
        return Err(savvy::Error::new("env_data must be a 2-D numeric matrix"));
    }
    let n_rows = dims[0].max(0) as usize;
    let n_cols = dims[1].max(0) as usize;
    let cleaned: Vec<f64> = env_data
        .as_slice()
        .iter()
        .map(|&v| if v.is_na() || v.is_nan() { f64::NAN } else { v })
        .collect();

    let scores = fs
        .predict_raw_java_env_matrix_col_major(&cleaned, n_rows, n_cols)
        .map_err(savvy::Error::new)?;
    let mut out = OwnedRealSexp::new(scores.len())?;
    for (i, &v) in scores.iter().enumerate() {
        if v.is_nan() {
            out.set_na(i)?;
        } else {
            out[i] = v;
        }
    }
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_predict_env_cloglog_java(fs_ptr: Sexp, env_data: RealSexp) -> savvy::Result<Sexp> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;

    let dims = env_data
        .get_dim()
        .ok_or_else(|| savvy::Error::new("env_data must be a numeric matrix"))?;
    if dims.len() != 2 {
        return Err(savvy::Error::new("env_data must be a 2-D numeric matrix"));
    }
    let n_rows = dims[0].max(0) as usize;
    let n_cols = dims[1].max(0) as usize;
    let cleaned: Vec<f64> = env_data
        .as_slice()
        .iter()
        .map(|&v| if v.is_na() || v.is_nan() { f64::NAN } else { v })
        .collect();

    let scores = fs
        .predict_cloglog_java_env_matrix_col_major(&cleaned, n_rows, n_cols)
        .map_err(savvy::Error::new)?;
    let mut out = OwnedRealSexp::new(scores.len())?;
    for (i, &v) in scores.iter().enumerate() {
        if v.is_nan() {
            out.set_na(i)?;
        } else {
            out[i] = v;
        }
    }
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_predict_env_logistic_java(fs_ptr: Sexp, env_data: RealSexp) -> savvy::Result<Sexp> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;

    let dims = env_data
        .get_dim()
        .ok_or_else(|| savvy::Error::new("env_data must be a numeric matrix"))?;
    if dims.len() != 2 {
        return Err(savvy::Error::new("env_data must be a 2-D numeric matrix"));
    }
    let n_rows = dims[0].max(0) as usize;
    let n_cols = dims[1].max(0) as usize;
    let cleaned: Vec<f64> = env_data
        .as_slice()
        .iter()
        .map(|&v| if v.is_na() || v.is_nan() { f64::NAN } else { v })
        .collect();

    let scores = fs
        .predict_logistic_java_env_matrix_col_major(&cleaned, n_rows, n_cols)
        .map_err(savvy::Error::new)?;
    let mut out = OwnedRealSexp::new(scores.len())?;
    for (i, &v) in scores.iter().enumerate() {
        if v.is_nan() {
            out.set_na(i)?;
        } else {
            out[i] = v;
        }
    }
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_get_weights(fs_ptr: Sexp) -> savvy::Result<Sexp> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let w = fs.get_weights();
    let mut out = OwnedRealSexp::new(w.len())?;
    out.as_mut_slice().copy_from_slice(&w);
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_get_entropy(fs_ptr: Sexp) -> savvy::Result<Sexp> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let mut out = OwnedRealSexp::new(1)?;
    out[0] = fs.get_entropy();
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_get_loss(fs_ptr: Sexp) -> savvy::Result<Sexp> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let mut out = OwnedRealSexp::new(1)?;
    out[0] = fs.get_loss().map_err(map_provider_err)?;
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_write_lambdas(fs_ptr: Sexp, filename: &str) -> savvy::Result<()> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    fs.write_lambdas(filename).map_err(savvy::Error::new)
}

/// @noRd
#[savvy]
pub fn ffi_read_lambdas(fs_ptr: Sexp, filename: &str) -> savvy::Result<()> {
    let fs_raw = fs_ptr.0;
    let rc = extract_featured_space_rc(fs_ptr)?;
    let mut fs = rc
        .try_borrow_mut()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already borrowed"))?;
    fs.read_lambdas(filename).map_err(map_provider_err)?;
    attach_featured_space_raw_attr(Sexp(fs_raw), &fs)
}

/// @noRd
#[savvy]
pub fn ffi_set_streaming_eval(fs_ptr: Sexp, enabled: bool) -> savvy::Result<()> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let mut fs = rc
        .try_borrow_mut()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already borrowed"))?;
    fs.set_streaming_eval(enabled).map_err(map_provider_err)
}

/// @noRd
#[savvy]
#[allow(clippy::too_many_arguments)]
pub fn ffi_featured_space_from_callback(
    num_points: i32,
    num_layers: i32,
    layer_names: StringSexp,
    sample_indices: IntegerSexp,
    feature_types: StringSexp,
    n_thresholds: i32,
    n_hinges: i32,
    next_tile_fn: Sexp,
    reset_fn: Sexp,
    preserved_obj: Sexp,
    enable_streaming_eval: bool,
    use_cache: bool,
) -> savvy::Result<Sexp> {
    if num_points < 0 {
        return Err(savvy::Error::new(
            "maxent_featured_space_from_callback: num_points must be non-negative",
        ));
    }
    if num_layers <= 0 {
        return Err(savvy::Error::new(
            "maxent_featured_space_from_callback: num_layers must be positive",
        ));
    }
    if layer_names.len() != (num_layers as usize) {
        return Err(savvy::Error::new(format!(
            "maxent_featured_space_from_callback: layer_names has {} entries but num_layers is {}",
            layer_names.len(),
            num_layers
        )));
    }

    let names_vec: Vec<String> = layer_names.iter().map(|s| s.to_string()).collect();
    let cfg = parse_feature_config_strict(&feature_types, n_thresholds, n_hinges)?;
    let idx = parse_sample_indices(&sample_indices)?;

    let cb_prov = RCallbackBackgroundProvider::new(
        num_points as usize,
        num_layers as usize,
        next_tile_fn,
        reset_fn,
        Some(preserved_obj),
    )
    .map_err(savvy::Error::new)?;

    let provider: Box<dyn BackgroundProvider> = if use_cache {
        Box::new(CachingBackgroundProvider::new(Box::new(cb_prov)))
    } else {
        Box::new(cb_prov)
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
pub fn ffi_extract_occurrence_from_callback(
    num_points: i32,
    num_layers: i32,
    occurrence_indices: IntegerSexp,
    next_tile_fn: Sexp,
    reset_fn: Sexp,
    preserved_obj: Sexp,
) -> savvy::Result<Sexp> {
    if num_points < 0 || num_layers <= 0 {
        return Err(savvy::Error::new(
            "maxent_extract_occurrence_from_callback: invalid num_points or num_layers",
        ));
    }
    let occ_idx = parse_sample_indices(&occurrence_indices)?;
    let mut provider = RCallbackBackgroundProvider::new(
        num_points as usize,
        num_layers as usize,
        next_tile_fn,
        reset_fn,
        Some(preserved_obj),
    )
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

/// @noRd
#[cfg(feature = "terrio-fs")]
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
    let names_vec = rast.inner.names();
    if names_vec.is_empty() {
        return Err(savvy::Error::new("`rast` has 0 layers."));
    }
    let cfg = parse_feature_config_strict(&feature_types, n_thresholds, n_hinges)?;
    let idx = parse_sample_indices(&sample_indices)?;

    let terrio_prov =
        TerrioRasterBackgroundProvider::new(Arc::clone(&rast.inner)).map_err(savvy::Error::new)?;
    let num_points = terrio_prov.num_points();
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
        Box::new(CachingBackgroundProvider::new(Box::new(terrio_prov)))
    } else {
        Box::new(terrio_prov)
    };

    let mut fs = FeaturedSpace::from_provider_generated(provider, &names_vec, idx, &cfg, &[], None)
        .map_err(map_provider_err)?;
    if enable_streaming_eval {
        fs.set_streaming_eval(true).map_err(map_provider_err)?;
    }
    featured_space_into_sexp(fs, None)
}

/// @noRd
#[cfg(feature = "terrio-fs")]
#[savvy]
pub fn ffi_raster_sample_indices_terrio(
    rast: &MaxentRaster,
    cells: IntegerSexp,
) -> savvy::Result<Sexp> {
    let (_, is_finite) =
        provider::scan_terrio_finite_cells(&rast.inner, provider::DEFAULT_TERRIO_STRIP_ROWS)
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
#[cfg(feature = "terrio-fs")]
#[savvy]
pub fn ffi_raster_cells_from_xy_terrio(
    rast: &MaxentRaster,
    xs: RealSexp,
    ys: RealSexp,
) -> savvy::Result<Sexp> {
    if xs.len() != ys.len() {
        return Err(savvy::Error::new("xs and ys must have identical length"));
    }
    let ncols = rast.inner.cols;
    let mut out = OwnedIntegerSexp::new(xs.len())?;
    for (i, (&x, &y)) in xs.as_slice().iter().zip(ys.as_slice().iter()).enumerate() {
        if x.is_na() || y.is_na() {
            out.set_na(i)?;
            continue;
        }
        if let Some((r, c)) = rast.inner.world_to_row_col(x, y) {
            out[i] = (r * ncols + c + 1) as i32;
        } else {
            out.set_na(i)?;
        }
    }
    Ok(out.into())
}

/// @noRd
#[cfg(feature = "terrio-fs")]
#[savvy]
pub fn ffi_extract_occurrence_from_terrio_rast(
    rast: &MaxentRaster,
    occurrence_indices: IntegerSexp,
) -> savvy::Result<Sexp> {
    let occ_idx = parse_sample_indices(&occurrence_indices)?;
    let mut provider =
        TerrioRasterBackgroundProvider::new(Arc::clone(&rast.inner)).map_err(savvy::Error::new)?;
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

// ============================================================================
// Phase 4: Spatial Projection, Clamping, MESS/MoD & Model Evaluation FFI
// ============================================================================

fn extract_grid_float_cores<'a>(
    grid_ptrs: &'a ListSexp,
) -> savvy::Result<Vec<&'a grid::GridFloatCore>> {
    let mut out = Vec::with_capacity(grid_ptrs.len());
    for elem in grid_ptrs.values_iter() {
        let gf: &'a grid::GridFloat = <&'a grid::GridFloat>::try_from(elem)?;
        out.push(&gf.inner);
    }
    Ok(out)
}

fn real_sexp_to_vec(values: &RealSexp) -> Vec<f64> {
    values
        .as_slice()
        .iter()
        .map(|&v| if v.is_na() { f64::NAN } else { v })
        .collect()
}

/// @noRd
#[savvy]
pub fn ffi_project_raw(
    fs_ptr: Sexp,
    grid_ptrs: ListSexp,
    feature_names: StringSexp,
) -> savvy::Result<grid::GridFloat> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let grids = extract_grid_float_cores(&grid_ptrs)?;
    let names: Vec<String> = feature_names.iter().map(|s| s.to_string()).collect();
    let inner = Projection::project_raw_java(&fs, &grids, &names).map_err(savvy::Error::new)?;
    Ok(grid::GridFloat { inner })
}

/// @noRd
#[savvy]
pub fn ffi_project_cloglog(
    fs_ptr: Sexp,
    grid_ptrs: ListSexp,
    feature_names: StringSexp,
) -> savvy::Result<grid::GridFloat> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let grids = extract_grid_float_cores(&grid_ptrs)?;
    let names: Vec<String> = feature_names.iter().map(|s| s.to_string()).collect();
    let inner = Projection::project_cloglog_java(&fs, &grids, &names).map_err(savvy::Error::new)?;
    Ok(grid::GridFloat { inner })
}

/// @noRd
#[savvy]
pub fn ffi_project_logistic(
    fs_ptr: Sexp,
    grid_ptrs: ListSexp,
    feature_names: StringSexp,
) -> savvy::Result<grid::GridFloat> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let grids = extract_grid_float_cores(&grid_ptrs)?;
    let names: Vec<String> = feature_names.iter().map(|s| s.to_string()).collect();
    let inner =
        Projection::project_logistic_java(&fs, &grids, &names).map_err(savvy::Error::new)?;
    Ok(grid::GridFloat { inner })
}

/// @noRd
#[savvy]
pub fn ffi_project_raw_deprecated(
    fs_ptr: Sexp,
    grid_ptrs: ListSexp,
    feature_names: StringSexp,
) -> savvy::Result<grid::GridFloat> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let grids = extract_grid_float_cores(&grid_ptrs)?;
    let names: Vec<String> = feature_names.iter().map(|s| s.to_string()).collect();
    let inner =
        Projection::project_raw_deprecated(&fs, &grids, &names).map_err(savvy::Error::new)?;
    Ok(grid::GridFloat { inner })
}

/// @noRd
#[savvy]
pub fn ffi_project_cloglog_deprecated(
    fs_ptr: Sexp,
    grid_ptrs: ListSexp,
    feature_names: StringSexp,
) -> savvy::Result<grid::GridFloat> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let grids = extract_grid_float_cores(&grid_ptrs)?;
    let names: Vec<String> = feature_names.iter().map(|s| s.to_string()).collect();
    let inner =
        Projection::project_cloglog_deprecated(&fs, &grids, &names).map_err(savvy::Error::new)?;
    Ok(grid::GridFloat { inner })
}

/// @noRd
#[savvy]
pub fn ffi_project_logistic_deprecated(
    fs_ptr: Sexp,
    grid_ptrs: ListSexp,
    feature_names: StringSexp,
) -> savvy::Result<grid::GridFloat> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let grids = extract_grid_float_cores(&grid_ptrs)?;
    let names: Vec<String> = feature_names.iter().map(|s| s.to_string()).collect();
    let inner =
        Projection::project_logistic_deprecated(&fs, &grids, &names).map_err(savvy::Error::new)?;
    Ok(grid::GridFloat { inner })
}

/// @noRd
#[savvy]
pub fn ffi_extract_predictions_raw(
    fs_ptr: Sexp,
    grid_ptrs: ListSexp,
    feature_names: StringSexp,
    rows: IntegerSexp,
    cols: IntegerSexp,
) -> savvy::Result<Sexp> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let grids = extract_grid_float_cores(&grid_ptrs)?;
    let names: Vec<String> = feature_names.iter().map(|s| s.to_string()).collect();
    let preds = Projection::extract_predictions_raw_java(
        &fs,
        &grids,
        &names,
        rows.as_slice(),
        cols.as_slice(),
    )
    .map_err(savvy::Error::new)?;
    let mut out = OwnedRealSexp::new(preds.len())?;
    out.as_mut_slice().copy_from_slice(&preds);
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_extract_predictions_deprecated(
    fs_ptr: Sexp,
    grid_ptrs: ListSexp,
    feature_names: StringSexp,
    rows: IntegerSexp,
    cols: IntegerSexp,
) -> savvy::Result<Sexp> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let grids = extract_grid_float_cores(&grid_ptrs)?;
    let names: Vec<String> = feature_names.iter().map(|s| s.to_string()).collect();
    let preds = Projection::extract_predictions_deprecated(
        &fs,
        &grids,
        &names,
        rows.as_slice(),
        cols.as_slice(),
    )
    .map_err(savvy::Error::new)?;
    let mut out = OwnedRealSexp::new(preds.len())?;
    out.as_mut_slice().copy_from_slice(&preds);
    Ok(out.into())
}

/// @noRd
#[cfg(feature = "terrio-fs")]
#[savvy]
pub fn ffi_project_terrio_rast(
    fs_ptr: Sexp,
    rast: &MaxentRaster,
    scale: &str,
    filename: &str,
) -> savvy::Result<MaxentRaster> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let parsed_scale = ProjectionScale::parse(scale).map_err(savvy::Error::new)?;
    let out_path = if filename.is_empty() {
        None
    } else {
        Some(filename)
    };
    let out_stack =
        Projection::project_raster_stack(&fs, &rast.inner, parsed_scale, out_path)
            .map_err(savvy::Error::new)?;
    Ok(MaxentRaster {
        inner: Arc::new(out_stack),
    })
}

/// @noRd
#[savvy]
pub fn ffi_clamp_grids(
    grid_ptrs: ListSexp,
    var_mins: RealSexp,
    var_maxs: RealSexp,
) -> savvy::Result<Sexp> {
    let grids = extract_grid_float_cores(&grid_ptrs)?;
    let mins = real_sexp_to_vec(&var_mins);
    let maxs = real_sexp_to_vec(&var_maxs);

    let res = Clamping::clamp(&grids, &mins, &maxs).map_err(savvy::Error::new)?;

    let mut clamped_list = OwnedListSexp::new(res.clamped_grids.len(), false)?;
    for (i, g) in res.clamped_grids.into_iter().enumerate() {
        let ext = (grid::GridFloat { inner: g }).into_external_pointer();
        let _ext_guard = RProtectGuard::new(ext.0);
        clamped_list.set_value(i, ext)?;
    }
    let clamp_ext = (grid::GridFloat {
        inner: res.clamp_grid,
    })
    .into_external_pointer();
    let _clamp_guard = RProtectGuard::new(clamp_ext.0);

    let mut out = OwnedListSexp::new(2, true)?;
    out.set_name_and_value(0, "clamped_grids", clamped_list)?;
    out.set_name_and_value(1, "clamp_grid", clamp_ext)?;
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_compute_variable_ranges(grid_ptrs: ListSexp) -> savvy::Result<Sexp> {
    let grids = extract_grid_float_cores(&grid_ptrs)?;
    let (mins, maxs) = Clamping::compute_ranges(&grids).map_err(savvy::Error::new)?;
    let nrows = mins.len();

    let mut col_min = OwnedRealSexp::new(nrows)?;
    col_min.as_mut_slice().copy_from_slice(&mins);
    let mut col_max = OwnedRealSexp::new(nrows)?;
    col_max.as_mut_slice().copy_from_slice(&maxs);

    let mut df = OwnedListSexp::new(2, true)?;
    df.set_name_and_value(0, "min", col_min)?;
    df.set_name_and_value(1, "max", col_max)?;

    set_dataframe_attrs_owned(&mut df, nrows)?;
    Ok(df.into())
}

/// @noRd
#[savvy]
pub fn ffi_compute_mess(
    grid_ptrs: ListSexp,
    reference_values: ListSexp,
    feature_names: StringSexp,
) -> savvy::Result<Sexp> {
    let grids = extract_grid_float_cores(&grid_ptrs)?;
    let mut refs: Vec<Vec<f64>> = Vec::with_capacity(reference_values.len());
    for elem in reference_values.values_iter() {
        let rv = RealSexp::try_from(elem)?;
        refs.push(real_sexp_to_vec(&rv));
    }
    let names: Vec<String> = feature_names.iter().map(|s| s.to_string()).collect();

    let res = Novelty::mess(&grids, &refs, &names).map_err(savvy::Error::new)?;

    let mess_ext = (grid::GridFloat {
        inner: res.mess_grid,
    })
    .into_external_pointer();
    let _mess_guard = RProtectGuard::new(mess_ext.0);
    let mod_ext = (grid::GridFloat {
        inner: res.mod_grid,
    })
    .into_external_pointer();
    let _mod_guard = RProtectGuard::new(mod_ext.0);

    let mut out = OwnedListSexp::new(2, true)?;
    out.set_name_and_value(0, "mess_grid", mess_ext)?;
    out.set_name_and_value(1, "mod_grid", mod_ext)?;
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_compute_mess_range(
    grid_ptrs: ListSexp,
    var_mins: RealSexp,
    var_maxs: RealSexp,
) -> savvy::Result<Sexp> {
    let grids = extract_grid_float_cores(&grid_ptrs)?;
    let mins = real_sexp_to_vec(&var_mins);
    let maxs = real_sexp_to_vec(&var_maxs);

    let res = Novelty::mess_range(&grids, &mins, &maxs).map_err(savvy::Error::new)?;

    let mess_ext = (grid::GridFloat {
        inner: res.mess_grid,
    })
    .into_external_pointer();
    let _mess_guard = RProtectGuard::new(mess_ext.0);
    let mod_ext = (grid::GridFloat {
        inner: res.mod_grid,
    })
    .into_external_pointer();
    let _mod_guard = RProtectGuard::new(mod_ext.0);

    let mut out = OwnedListSexp::new(2, true)?;
    out.set_name_and_value(0, "mess_grid", mess_ext)?;
    out.set_name_and_value(1, "mod_grid", mod_ext)?;
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_eval_auc(presence: RealSexp, absence: RealSexp) -> savvy::Result<Sexp> {
    let pres = real_sexp_to_vec(&presence);
    let abs = real_sexp_to_vec(&absence);
    let (auc, mk, mkt) = ModelEvaluation::auc_with_kappa(&pres, &abs);

    let mut out = OwnedListSexp::new(3, true)?;
    let mut s_auc = OwnedRealSexp::new(1)?;
    s_auc[0] = auc;
    out.set_name_and_value(0, "auc", s_auc)?;

    let mut s_mk = OwnedRealSexp::new(1)?;
    s_mk[0] = mk;
    out.set_name_and_value(1, "max_kappa", s_mk)?;

    let mut s_mkt = OwnedRealSexp::new(1)?;
    s_mkt[0] = mkt;
    out.set_name_and_value(2, "max_kappa_thresh", s_mkt)?;

    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_eval_correlation(x: RealSexp, y: RealSexp) -> savvy::Result<Sexp> {
    let vx = real_sexp_to_vec(&x);
    let vy = real_sexp_to_vec(&y);
    let val = ModelEvaluation::correlation(&vx, &vy).map_err(savvy::Error::new)?;
    let mut out = OwnedRealSexp::new(1)?;
    out[0] = val;
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_eval_logloss(presence: RealSexp, absence: RealSexp) -> savvy::Result<Sexp> {
    let pres = real_sexp_to_vec(&presence);
    let abs = real_sexp_to_vec(&absence);
    let val = ModelEvaluation::logloss(&pres, &abs).map_err(savvy::Error::new)?;
    let mut out = OwnedRealSexp::new(1)?;
    out[0] = val;
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_eval_square_error(presence: RealSexp, absence: RealSexp) -> savvy::Result<Sexp> {
    let pres = real_sexp_to_vec(&presence);
    let abs = real_sexp_to_vec(&absence);
    let val = ModelEvaluation::square_error(&pres, &abs);
    let mut out = OwnedRealSexp::new(1)?;
    out[0] = val;
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_eval_misclassification(presence: RealSexp, absence: RealSexp) -> savvy::Result<Sexp> {
    let pres = real_sexp_to_vec(&presence);
    let abs = real_sexp_to_vec(&absence);
    let val = ModelEvaluation::misclassification(&pres, &abs);
    let mut out = OwnedRealSexp::new(1)?;
    out[0] = val;
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_eval_model(presence: RealSexp, absence: RealSexp) -> savvy::Result<Sexp> {
    let pres = real_sexp_to_vec(&presence);
    let abs = real_sexp_to_vec(&absence);
    let res = ModelEvaluation::evaluate(&pres, &abs).map_err(savvy::Error::new)?;

    let mut out = OwnedListSexp::new(8, true)?;

    let mut s_auc = OwnedRealSexp::new(1)?;
    s_auc[0] = res.auc;
    out.set_name_and_value(0, "auc", s_auc)?;

    let mut s_mk = OwnedRealSexp::new(1)?;
    s_mk[0] = res.max_kappa;
    out.set_name_and_value(1, "max_kappa", s_mk)?;

    let mut s_mkt = OwnedRealSexp::new(1)?;
    s_mkt[0] = res.max_kappa_thresh;
    out.set_name_and_value(2, "max_kappa_thresh", s_mkt)?;

    let mut s_cor = OwnedRealSexp::new(1)?;
    s_cor[0] = res.correlation;
    out.set_name_and_value(3, "correlation", s_cor)?;

    let mut s_se = OwnedRealSexp::new(1)?;
    s_se[0] = res.square_error;
    out.set_name_and_value(4, "square_error", s_se)?;

    let mut s_ll = OwnedRealSexp::new(1)?;
    s_ll[0] = res.logloss;
    out.set_name_and_value(5, "logloss", s_ll)?;

    let mut s_mc = OwnedRealSexp::new(1)?;
    s_mc[0] = res.misclassification;
    out.set_name_and_value(6, "misclassification", s_mc)?;

    let mut s_prev = OwnedRealSexp::new(1)?;
    s_prev[0] = res.prevalence;
    out.set_name_and_value(7, "prevalence", s_prev)?;

    Ok(out.into())
}

// ============================================================================
// Phase 5: Model Diagnostics — Variable Importance & Response Curves FFI
// ============================================================================

fn set_dataframe_attrs_owned(df: &mut OwnedListSexp, nrows: usize) -> savvy::Result<()> {
    df.set_class(["data.frame"])?;
    if nrows == 0 {
        let row_names = OwnedIntegerSexp::new(0)?;
        df.set_attrib("row.names", Sexp(row_names.inner()))?;
    } else {
        let mut row_names = OwnedIntegerSexp::new(2)?;
        row_names.set_na(0)?;
        row_names[1] = -(nrows as i32);
        df.set_attrib("row.names", Sexp(row_names.inner()))?;
    }
    Ok(())
}



fn parse_grid_coord_indices(indices: &IntegerSexp, label: &str) -> savvy::Result<Vec<i32>> {
    let mut out = Vec::with_capacity(indices.len());
    for &v in indices.as_slice() {
        if v.is_na() {
            return Err(savvy::Error::new(format!(
                "{label} must not contain NA values"
            )));
        }
        out.push(v);
    }
    Ok(out)
}

fn importance_rows_to_dataframe(
    rows: &[ImportanceRow],
    value_col_name: &str,
) -> savvy::Result<Sexp> {
    let nrows = rows.len();
    let mut r_names = OwnedStringSexp::new(nrows)?;
    let mut r_vals = OwnedRealSexp::new(nrows)?;
    for (i, r) in rows.iter().enumerate() {
        r_names.set_elt(i, &r.name)?;
        r_vals[i] = r.value;
    }

    let mut df = OwnedListSexp::new(2, true)?;
    df.set_name_and_value(0, "name", r_names)?;
    df.set_name_and_value(1, value_col_name, r_vals)?;

    set_dataframe_attrs_owned(&mut df, nrows)?;
    Ok(df.into())
}

fn response_curve_to_dataframe(series: &ResponseCurveSeries) -> savvy::Result<Sexp> {
    let nrows = series.values.len();
    let mut r_vals = OwnedRealSexp::new(nrows)?;
    let mut r_preds = OwnedRealSexp::new(nrows)?;
    r_vals.as_mut_slice().copy_from_slice(&series.values);
    r_preds.as_mut_slice().copy_from_slice(&series.predictions);

    let mut df = OwnedListSexp::new(2, true)?;
    df.set_name_and_value(0, "value", r_vals)?;
    df.set_name_and_value(1, "prediction", r_preds)?;

    set_dataframe_attrs_owned(&mut df, nrows)?;
    Ok(df.into())
}

/// @noRd
#[savvy]
pub fn ffi_compute_percent_contribution(
    fs_ptr: Sexp,
    feature_names: StringSexp,
) -> savvy::Result<Sexp> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let names: Vec<String> = feature_names.iter().map(|s| s.to_string()).collect();
    let rows = importance::percent_contribution(&fs, &names).map_err(savvy::Error::new)?;
    importance_rows_to_dataframe(&rows, "contribution")
}

/// @noRd
#[savvy]
#[allow(clippy::too_many_arguments)]
pub fn ffi_compute_permutation_importance(
    fs_ptr: Sexp,
    grid_ptrs: ListSexp,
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
    let grids = extract_grid_float_cores(&grid_ptrs)?;
    let names: Vec<String> = feature_names.iter().map(|s| s.to_string()).collect();
    let pr = parse_grid_coord_indices(&presence_rows, "presence_rows")?;
    let pc = parse_grid_coord_indices(&presence_cols, "presence_cols")?;
    let ar = parse_grid_coord_indices(&absence_rows, "absence_rows")?;
    let ac = parse_grid_coord_indices(&absence_cols, "absence_cols")?;

    let rows = importance::permutation_importance(
        &fs,
        &grids,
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
#[cfg(feature = "terrio-fs")]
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
        &rast.inner,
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
pub fn ffi_compute_response_curve(
    fs_ptr: Sexp,
    grid_ptrs: ListSexp,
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
    let grids = extract_grid_float_cores(&grid_ptrs)?;
    let names: Vec<String> = feature_names.iter().map(|s| s.to_string()).collect();
    let series = response_curve::marginal(&fs, &grids, &names, var_index as usize, n_steps as usize)
        .map_err(savvy::Error::new)?;
    response_curve_to_dataframe(&series)
}

/// @noRd
#[cfg(feature = "terrio-fs")]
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
    let series =
        response_curve::marginal_raster(&fs, &rast.inner, &names, var_index as usize, n_steps as usize)
            .map_err(savvy::Error::new)?;
    response_curve_to_dataframe(&series)
}

/// @noRd
#[savvy]
pub fn ffi_compute_response_curve_deprecated(
    fs_ptr: Sexp,
    grid_ptrs: ListSexp,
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
    let grids = extract_grid_float_cores(&grid_ptrs)?;
    let names: Vec<String> = feature_names.iter().map(|s| s.to_string()).collect();
    let series =
        response_curve::marginal_deprecated(&fs, &grids, &names, var_index as usize, n_steps as usize)
            .map_err(savvy::Error::new)?;
    response_curve_to_dataframe(&series)
}

/// @noRd
#[cfg(feature = "terrio-fs")]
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
        &rast.inner,
        &names,
        var_index as usize,
        n_steps as usize,
    )
    .map_err(savvy::Error::new)?;
    response_curve_to_dataframe(&series)
}

/// @noRd
#[savvy]
pub fn ffi_compute_response_curve_fixed(
    fs_ptr: Sexp,
    fixed_values: RealSexp,
    feature_names: StringSexp,
    var_index: i32,
    var_min: f64,
    var_max: f64,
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
    let fixed: Vec<f64> = fixed_values
        .as_slice()
        .iter()
        .map(|&v| if v.is_na() || v.is_nan() { f64::NAN } else { v })
        .collect();
    let names: Vec<String> = feature_names.iter().map(|s| s.to_string()).collect();
    let series = response_curve::marginal_fixed(
        &fs,
        &fixed,
        &names,
        var_index as usize,
        var_min,
        var_max,
        n_steps as usize,
    )
    .map_err(savvy::Error::new)?;
    response_curve_to_dataframe(&series)
}

/// @noRd
#[savvy]
pub fn ffi_compute_response_curve_fixed_deprecated(
    fs_ptr: Sexp,
    fixed_values: RealSexp,
    feature_names: StringSexp,
    var_index: i32,
    var_min: f64,
    var_max: f64,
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
    let fixed: Vec<f64> = fixed_values
        .as_slice()
        .iter()
        .map(|&v| if v.is_na() || v.is_nan() { f64::NAN } else { v })
        .collect();
    let names: Vec<String> = feature_names.iter().map(|s| s.to_string()).collect();
    let series = response_curve::marginal_fixed_deprecated(
        &fs,
        &fixed,
        &names,
        var_index as usize,
        var_min,
        var_max,
        n_steps as usize,
    )
    .map_err(savvy::Error::new)?;
    response_curve_to_dataframe(&series)
}

// === v0.2-B FFI ===

/// @noRd
#[savvy]
pub fn ffi_eval_ipp_loglik(
    presence: RealSexp,
    background: RealSexp,
    weights: Option<RealSexp>,
) -> savvy::Result<Sexp> {
    let pres = real_sexp_to_vec(&presence);
    let bg = real_sexp_to_vec(&background);
    let w_vec = weights.as_ref().map(real_sexp_to_vec);
    let res = ModelEvaluation::ipp_loglik(&pres, &bg, w_vec.as_deref()).map_err(savvy::Error::new)?;

    let mut out = OwnedListSexp::new(5, true)?;

    let mut s_ll = OwnedRealSexp::new(1)?;
    s_ll[0] = res.loglik;
    out.set_name_and_value(0, "loglik", s_ll)?;

    let mut s_mean = OwnedRealSexp::new(1)?;
    s_mean[0] = res.mean_loglik;
    out.set_name_and_value(1, "mean_loglik", s_mean)?;

    let mut s_gain = OwnedRealSexp::new(1)?;
    s_gain[0] = res.test_gain;
    out.set_name_and_value(2, "test_gain", s_gain)?;

    let mut s_np = OwnedIntegerSexp::new(1)?;
    s_np[0] = i32::try_from(res.n_presence)
        .map_err(|_| savvy::Error::new("ipp_loglik: n_presence exceeds i32::MAX"))?;
    out.set_name_and_value(3, "n_presence", s_np)?;

    let mut s_nb = OwnedIntegerSexp::new(1)?;
    s_nb[0] = i32::try_from(res.n_background)
        .map_err(|_| savvy::Error::new("ipp_loglik: n_background exceeds i32::MAX"))?;
    out.set_name_and_value(4, "n_background", s_nb)?;

    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_eval_partial_roc(
    presence: RealSexp,
    background: RealSexp,
    omission_threshold: f64,
    n_bootstrap: i32,
    prop_sample: f64,
    seed: i32,
) -> savvy::Result<Sexp> {
    if n_bootstrap < 1 {
        return Err(savvy::Error::new("partial_roc: n_bootstrap must be >= 1"));
    }
    let pres = real_sexp_to_vec(&presence);
    let bg = real_sexp_to_vec(&background);
    let res = ModelEvaluation::partial_roc(
        &pres,
        &bg,
        omission_threshold,
        n_bootstrap as usize,
        prop_sample,
        seed as u64,
    )
    .map_err(savvy::Error::new)?;

    let mut out = OwnedListSexp::new(4, true)?;

    let mut s_mean = OwnedRealSexp::new(1)?;
    s_mean[0] = res.auc_ratio_mean;
    out.set_name_and_value(0, "auc_ratio_mean", s_mean)?;

    let mut s_sd = OwnedRealSexp::new(1)?;
    s_sd[0] = res.auc_ratio_sd;
    out.set_name_and_value(1, "auc_ratio_sd", s_sd)?;

    let mut s_pval = OwnedRealSexp::new(1)?;
    s_pval[0] = res.p_value;
    out.set_name_and_value(2, "p_value", s_pval)?;

    let mut s_ratios = OwnedRealSexp::new(res.auc_ratios.len())?;
    for (i, &v) in res.auc_ratios.iter().enumerate() {
        s_ratios[i] = v;
    }
    out.set_name_and_value(3, "auc_ratios", s_ratios)?;

    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_eval_tss(presence: RealSexp, absence: RealSexp) -> savvy::Result<Sexp> {
    let pres = real_sexp_to_vec(&presence);
    let abs = real_sexp_to_vec(&absence);
    let res = ModelEvaluation::tss(&pres, &abs).map_err(savvy::Error::new)?;

    let mut out = OwnedListSexp::new(4, true)?;

    let mut s_tss = OwnedRealSexp::new(1)?;
    s_tss[0] = res.max_tss;
    out.set_name_and_value(0, "max_tss", s_tss)?;

    let mut s_th = OwnedRealSexp::new(1)?;
    s_th[0] = res.max_tss_thresh;
    out.set_name_and_value(1, "max_tss_thresh", s_th)?;

    let mut s_sens = OwnedRealSexp::new(1)?;
    s_sens[0] = res.sensitivity;
    out.set_name_and_value(2, "sensitivity", s_sens)?;

    let mut s_spec = OwnedRealSexp::new(1)?;
    s_spec[0] = res.specificity;
    out.set_name_and_value(3, "specificity", s_spec)?;

    Ok(out.into())
}

// === v0.2-C FFI ===

/// @noRd
#[savvy]
pub fn ffi_set_prior_offsets(fs_ptr: Sexp, prior_offsets: RealSexp) -> savvy::Result<()> {
    let fs_raw = fs_ptr.0;
    let rc = extract_featured_space_rc(fs_ptr)?;
    let mut fs = rc
        .try_borrow_mut()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already borrowed"))?;
    let po = if prior_offsets.is_empty() {
        None
    } else {
        Some(
            prior_offsets
                .as_slice()
                .iter()
                .map(|&v| if v.is_na() || v.is_nan() { f64::NAN } else { v })
                .collect(),
        )
    };
    fs.set_prior_log_offsets(po).map_err(map_provider_err)?;
    attach_featured_space_raw_attr(Sexp(fs_raw), &fs)
}

/// @noRd
#[savvy]
pub fn ffi_set_bias_weights(fs_ptr: Sexp, bias_weights: RealSexp) -> savvy::Result<()> {
    let fs_raw = fs_ptr.0;
    let rc = extract_featured_space_rc(fs_ptr)?;
    let mut fs = rc
        .try_borrow_mut()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already borrowed"))?;
    let bw = if bias_weights.is_empty() {
        None
    } else {
        Some(
            bias_weights
                .as_slice()
                .iter()
                .map(|&v| if v.is_na() || v.is_nan() { f64::NAN } else { v })
                .collect(),
        )
    };
    fs.set_bias_weights(bw).map_err(map_provider_err)?;
    attach_featured_space_raw_attr(Sexp(fs_raw), &fs)
}

/// @noRd
#[savvy]
pub fn ffi_serialize_model(fs_ptr: Sexp) -> savvy::Result<Sexp> {
    let rc = extract_featured_space_rc(fs_ptr)?;
    let fs = rc
        .try_borrow()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already mutably borrowed"))?;
    let bytes = fs.to_model_bytes().map_err(savvy::Error::new)?;
    let raw = OwnedRawSexp::try_from_slice(&bytes)?;
    Ok(raw.into())
}

/// @noRd
#[savvy]
pub fn ffi_unserialize_model(raw_bytes: RawSexp) -> savvy::Result<Sexp> {
    let fs =
        FeaturedSpace::from_model_bytes(raw_bytes.as_slice()).map_err(savvy::Error::new)?;
    featured_space_into_sexp(fs, None)
}

// === v0.3-A FFI ===

fn make_df_owned(mut list: OwnedListSexp, nrows: usize) -> savvy::Result<OwnedListSexp> {
    set_dataframe_attrs_owned(&mut list, nrows)?;
    Ok(list)
}

fn fill_real_col(vals: impl Iterator<Item = f64>, len: usize) -> savvy::Result<OwnedRealSexp> {
    let mut col = OwnedRealSexp::new(len)?;
    for (i, v) in vals.enumerate() {
        if v.is_nan() {
            col.set_na(i)?;
        } else {
            col[i] = v;
        }
    }
    Ok(col)
}

/// @noRd
#[savvy]
pub fn ffi_resolve_n_threads(requested: i32) -> savvy::Result<Sexp> {
    let n = crate::parallel_cv::resolve_n_threads(requested);
    let mut out = OwnedIntegerSexp::new(1)?;
    out[0] = n as i32;
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_seeded_sample_int(
    n: i32,
    size: i32,
    replace: bool,
    seed: i32,
) -> savvy::Result<Sexp> {
    if n < 0 || size < 0 {
        return Err(savvy::Error::new("n and size must be >= 0"));
    }
    let sampled = crate::parallel_cv::seeded_sample_int_1based(
        n as usize,
        size as usize,
        replace,
        seed,
    )
    .map_err(savvy::Error::new)?;
    let mut out = OwnedIntegerSexp::new(sampled.len())?;
    out.as_mut_slice().copy_from_slice(&sampled);
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_regularization_path(
    fs_ptr: Sexp,
    beta_multipliers: RealSexp,
    max_iter: i32,
    convergence: f64,
    min_deviation: f64,
    warm_start: bool,
) -> savvy::Result<Sexp> {
    if max_iter < 0 {
        return Err(savvy::Error::new("max_iter must be >= 0"));
    }
    let fs_raw = fs_ptr.0;
    let rc = extract_featured_space_rc(fs_ptr)?;
    let mut fs = rc
        .try_borrow_mut()
        .map_err(|_| savvy::Error::new("MaxentFeaturedSpace already borrowed"))?;
    let betas = real_sexp_to_vec(&beta_multipliers);

    let path = crate::parallel_cv::run_regularization_path(
        &mut fs,
        &betas,
        max_iter as usize,
        convergence,
        min_deviation,
        warm_start,
    )
    .map_err(map_provider_err)?;
    attach_featured_space_raw_attr(Sexp(fs_raw), &fs)?;

    let n_betas = path.steps.len();
    let nf = path.feature_names.len();

    let mut summary = OwnedListSexp::new(7, true)?;
    summary.set_name_and_value(
        0,
        "beta_multiplier",
        fill_real_col(path.steps.iter().map(|s| s.beta_multiplier), n_betas)?,
    )?;
    summary.set_name_and_value(
        1,
        "loss",
        fill_real_col(path.steps.iter().map(|s| s.loss), n_betas)?,
    )?;
    summary.set_name_and_value(
        2,
        "unreg_loss",
        fill_real_col(path.steps.iter().map(|s| s.unreg_loss), n_betas)?,
    )?;
    summary.set_name_and_value(
        3,
        "entropy",
        fill_real_col(path.steps.iter().map(|s| s.entropy), n_betas)?,
    )?;

    let mut col_iter = OwnedIntegerSexp::new(n_betas)?;
    let mut col_conv = OwnedLogicalSexp::new(n_betas)?;
    let mut col_act = OwnedIntegerSexp::new(n_betas)?;
    for (i, s) in path.steps.iter().enumerate() {
        col_iter[i] = s.iterations as i32;
        col_conv.set_elt(i, s.converged)?;
        col_act[i] = s.n_active_features as i32;
    }
    summary.set_name_and_value(4, "iterations", col_iter)?;
    summary.set_name_and_value(5, "converged", col_conv)?;
    summary.set_name_and_value(6, "n_active_features", col_act)?;
    let summary_df = make_df_owned(summary, n_betas)?;

    let mut lam_mat = OwnedRealSexp::new(nf * n_betas)?;
    for (b, s) in path.steps.iter().enumerate() {
        let dst = &mut lam_mat.as_mut_slice()[b * nf..(b + 1) * nf];
        dst.copy_from_slice(&s.lambdas);
    }

    let mut fnames = OwnedStringSexp::new(nf)?;
    for (j, nm) in path.feature_names.iter().enumerate() {
        fnames.set_elt(j, nm)?;
    }

    let mut out = OwnedListSexp::new(3, true)?;
    out.set_name_and_value(0, "summary", summary_df)?;
    out.set_name_and_value(1, "lambdas", lam_mat)?;
    out.set_name_and_value(2, "feature_names", fnames)?;
    Ok(out.into())
}

/// @noRd
#[savvy]
pub fn ffi_spatial_blocks(
    xs: RealSexp,
    ys: RealSexp,
    k: i32,
    nx: i32,
    ny: i32,
    method: &str,
) -> savvy::Result<Sexp> {
    if k < 2 {
        return Err(savvy::Error::new("k must be >= 2"));
    }
    if nx < 1 || ny < 1 {
        return Err(savvy::Error::new("nx and ny must be >= 1"));
    }
    let m = crate::parallel_cv::SpatialBlockMethod::parse(method).map_err(savvy::Error::new)?;
    let x_vec = real_sexp_to_vec(&xs);
    let y_vec = real_sexp_to_vec(&ys);
    let res = crate::parallel_cv::assign_spatial_blocks(
        &x_vec,
        &y_vec,
        k as usize,
        nx as usize,
        ny as usize,
        m,
    )
    .map_err(savvy::Error::new)?;

    let mut s_folds = OwnedIntegerSexp::new(res.folds.len())?;
    s_folds.as_mut_slice().copy_from_slice(&res.folds);

    let mut s_occ = OwnedIntegerSexp::new(1)?;
    s_occ[0] = res.occupied_blocks as i32;

    let mut s_fb = OwnedLogicalSexp::new(1)?;
    s_fb.set_elt(0, res.fallback_used)?;

    let mut out = OwnedListSexp::new(3, true)?;
    out.set_name_and_value(0, "folds", s_folds)?;
    out.set_name_and_value(1, "occupied_blocks", s_occ)?;
    out.set_name_and_value(2, "fallback_used", s_fb)?;
    Ok(out.into())
}

/// @noRd
#[savvy]
#[allow(clippy::too_many_arguments)]
pub fn ffi_enmeval(
    env_cols: ListSexp,
    env_names: StringSexp,
    categorical_indices: IntegerSexp,
    sample_indices: IntegerSexp,
    folds: IntegerSexp,
    k: i32,
    occ_xs: RealSexp,
    occ_ys: RealSexp,
    feature_classes_list: ListSexp,
    beta_multipliers: RealSexp,
    n_thresholds: i32,
    n_hinges: i32,
    bias_weights: RealSexp,
    prior_offsets: RealSexp,
    max_iter: i32,
    convergence: f64,
    min_deviation: f64,
    nested: bool,
    n_threads: i32,
    seed: i32,
) -> savvy::Result<Sexp> {
    if k < 2 {
        return Err(savvy::Error::new("k must be >= 2"));
    }
    if max_iter < 0 {
        return Err(savvy::Error::new("max_iter must be >= 0"));
    }
    if env_cols.len() != env_names.len() {
        return Err(savvy::Error::new(
            "env_cols and env_names must have equal length",
        ));
    }

    let names_vec: Vec<String> = env_names.iter().map(|s| s.to_string()).collect();
    let mut columns: Vec<(String, Arc<Vec<f64>>)> = Vec::with_capacity(env_cols.len());
    for (i, (_, sexp)) in env_cols.iter().enumerate() {
        let col_real = RealSexp::try_from(sexp)?;
        let vec_col = real_sexp_to_vec(&col_real);
        if let Some(pos) = vec_col.iter().position(|v| !v.is_finite()) {
            return Err(savvy::Error::new(format!(
                "Environmental column '{}' contains NA/non-finite value at row {}",
                names_vec[i],
                pos + 1
            )));
        }
        columns.push((names_vec[i].clone(), Arc::new(vec_col)));
    }

    let mut cat_idx = Vec::with_capacity(categorical_indices.len());
    for &c in categorical_indices.as_slice() {
        if c.is_na() || c < 0 || (c as usize) >= columns.len() {
            return Err(savvy::Error::new(
                "Invalid 0-based categorical variable index",
            ));
        }
        cat_idx.push(c as usize);
    }

    let samp_idx = parse_sample_indices(&sample_indices)?;
    let mut fold_vec = Vec::with_capacity(folds.len());
    for &f in folds.as_slice() {
        if f.is_na() {
            return Err(savvy::Error::new("folds must not contain NA"));
        }
        fold_vec.push(f);
    }

    let occ_xy = if occ_xs.is_empty() && occ_ys.is_empty() {
        None
    } else {
        let xv = real_sexp_to_vec(&occ_xs);
        let yv = real_sexp_to_vec(&occ_ys);
        Some((xv, yv))
    };

    let nth = n_thresholds.max(0) as usize;
    let nhg = n_hinges.max(0) as usize;
    let mut fc_specs = Vec::with_capacity(feature_classes_list.len());
    for (_, sexp) in feature_classes_list.iter() {
        let str_sexp = StringSexp::try_from(sexp)?;
        let raw_types: Vec<String> = str_sexp.iter().map(|s| s.to_string()).collect();
        let spec = crate::parallel_cv::FeatureClassSpec::from_types(&raw_types, nth, nhg)
            .map_err(savvy::Error::new)?;
        fc_specs.push(spec);
    }

    let betas = real_sexp_to_vec(&beta_multipliers);
    let bw = if bias_weights.is_empty() {
        None
    } else {
        Some(real_sexp_to_vec(&bias_weights))
    };
    let po = if prior_offsets.is_empty() {
        None
    } else {
        Some(real_sexp_to_vec(&prior_offsets))
    };

    let seed_u64 = (seed as i64).unsigned_abs();

    let res = crate::parallel_cv::run_enmeval(crate::parallel_cv::EnmevalRequest {
        columns,
        categorical_indices: cat_idx,
        sample_indices: samp_idx,
        folds: fold_vec,
        k: k as usize,
        occ_xy,
        feature_classes: fc_specs.clone(),
        beta_multipliers: betas,
        bias_weights: bw,
        prior_offsets: po,
        max_iter: max_iter as usize,
        convergence_threshold: convergence,
        min_deviation,
        nested,
        n_threads,
        seed: seed_u64,
    })
    .map_err(savvy::Error::new)?;

    // Build `$results` data.frame
    let n_res = res.results.len();
    let mut res_list = OwnedListSexp::new(20, true)?;
    let mut c_fc = OwnedStringSexp::new(n_res)?;
    let mut c_code = OwnedStringSexp::new(n_res)?;
    let mut c_act = OwnedIntegerSexp::new(n_res)?;
    let mut c_fiter = OwnedIntegerSexp::new(n_res)?;
    for (i, r) in res.results.iter().enumerate() {
        c_fc.set_elt(i, &r.feature_classes)?;
        c_code.set_elt(i, &r.fc_code)?;
        c_act[i] = r.n_active_features as i32;
        c_fiter[i] = r.full_iterations as i32;
    }
    res_list.set_name_and_value(0, "feature_classes", c_fc)?;
    res_list.set_name_and_value(1, "fc_code", c_code)?;
    res_list.set_name_and_value(
        2,
        "beta_multiplier",
        fill_real_col(res.results.iter().map(|r| r.beta_multiplier), n_res)?,
    )?;
    res_list.set_name_and_value(
        3,
        "test_ipp_loglik",
        fill_real_col(res.results.iter().map(|r| r.test_ipp_loglik), n_res)?,
    )?;
    res_list.set_name_and_value(
        4,
        "test_ipp_loglik_sd",
        fill_real_col(res.results.iter().map(|r| r.test_ipp_loglik_sd), n_res)?,
    )?;
    res_list.set_name_and_value(
        5,
        "test_gain",
        fill_real_col(res.results.iter().map(|r| r.test_gain), n_res)?,
    )?;
    res_list.set_name_and_value(
        6,
        "test_gain_sd",
        fill_real_col(res.results.iter().map(|r| r.test_gain_sd), n_res)?,
    )?;
    res_list.set_name_and_value(
        7,
        "test_auc",
        fill_real_col(res.results.iter().map(|r| r.test_auc), n_res)?,
    )?;
    res_list.set_name_and_value(
        8,
        "test_auc_sd",
        fill_real_col(res.results.iter().map(|r| r.test_auc_sd), n_res)?,
    )?;
    res_list.set_name_and_value(
        9,
        "test_tss",
        fill_real_col(res.results.iter().map(|r| r.test_tss), n_res)?,
    )?;
    res_list.set_name_and_value(
        10,
        "test_tss_sd",
        fill_real_col(res.results.iter().map(|r| r.test_tss_sd), n_res)?,
    )?;
    res_list.set_name_and_value(
        11,
        "omission_10pct",
        fill_real_col(res.results.iter().map(|r| r.omission_10pct), n_res)?,
    )?;
    res_list.set_name_and_value(
        12,
        "omission_10pct_sd",
        fill_real_col(res.results.iter().map(|r| r.omission_10pct_sd), n_res)?,
    )?;
    res_list.set_name_and_value(
        13,
        "omission_min",
        fill_real_col(res.results.iter().map(|r| r.omission_min), n_res)?,
    )?;
    res_list.set_name_and_value(
        14,
        "omission_min_sd",
        fill_real_col(res.results.iter().map(|r| r.omission_min_sd), n_res)?,
    )?;
    res_list.set_name_and_value(15, "n_active_features", c_act)?;
    res_list.set_name_and_value(
        16,
        "mean_fold_active_features",
        fill_real_col(
            res.results.iter().map(|r| r.mean_fold_active_features),
            n_res,
        )?,
    )?;
    res_list.set_name_and_value(
        17,
        "full_loss",
        fill_real_col(res.results.iter().map(|r| r.full_loss), n_res)?,
    )?;
    res_list.set_name_and_value(
        18,
        "full_entropy",
        fill_real_col(res.results.iter().map(|r| r.full_entropy), n_res)?,
    )?;
    res_list.set_name_and_value(19, "full_iterations", c_fiter)?;
    let results_df = make_df_owned(res_list, n_res)?;

    // Build `$fold_results` data.frame
    let n_fr = res.fold_results.len();
    let mut fr_list = OwnedListSexp::new(16, true)?;
    let mut f_fold = OwnedIntegerSexp::new(n_fr)?;
    let mut f_fc = OwnedStringSexp::new(n_fr)?;
    let mut f_code = OwnedStringSexp::new(n_fr)?;
    let mut f_ntrain = OwnedIntegerSexp::new(n_fr)?;
    let mut f_ntest = OwnedIntegerSexp::new(n_fr)?;
    let mut f_act = OwnedIntegerSexp::new(n_fr)?;
    let mut f_iter = OwnedIntegerSexp::new(n_fr)?;
    let mut f_conv = OwnedLogicalSexp::new(n_fr)?;
    for (i, r) in res.fold_results.iter().enumerate() {
        f_fold[i] = r.fold as i32;
        f_fc.set_elt(i, &fc_specs[r.fc_idx].label)?;
        f_code.set_elt(i, &fc_specs[r.fc_idx].fc_code)?;
        f_ntrain[i] = r.n_train as i32;
        f_ntest[i] = r.n_test as i32;
        f_act[i] = r.n_active_features as i32;
        f_iter[i] = r.iterations as i32;
        f_conv.set_elt(i, r.converged)?;
    }
    fr_list.set_name_and_value(0, "fold", f_fold)?;
    fr_list.set_name_and_value(1, "feature_classes", f_fc)?;
    fr_list.set_name_and_value(2, "fc_code", f_code)?;
    fr_list.set_name_and_value(
        3,
        "beta_multiplier",
        fill_real_col(res.fold_results.iter().map(|r| r.beta_multiplier), n_fr)?,
    )?;
    fr_list.set_name_and_value(4, "n_train", f_ntrain)?;
    fr_list.set_name_and_value(5, "n_test", f_ntest)?;
    fr_list.set_name_and_value(
        6,
        "train_loss",
        fill_real_col(res.fold_results.iter().map(|r| r.train_loss), n_fr)?,
    )?;
    fr_list.set_name_and_value(
        7,
        "test_ipp_loglik",
        fill_real_col(res.fold_results.iter().map(|r| r.test_ipp_loglik), n_fr)?,
    )?;
    fr_list.set_name_and_value(
        8,
        "test_gain",
        fill_real_col(res.fold_results.iter().map(|r| r.test_gain), n_fr)?,
    )?;
    fr_list.set_name_and_value(
        9,
        "test_auc",
        fill_real_col(res.fold_results.iter().map(|r| r.test_auc), n_fr)?,
    )?;
    fr_list.set_name_and_value(
        10,
        "test_tss",
        fill_real_col(res.fold_results.iter().map(|r| r.test_tss), n_fr)?,
    )?;
    fr_list.set_name_and_value(
        11,
        "omission_10pct",
        fill_real_col(res.fold_results.iter().map(|r| r.omission_10pct), n_fr)?,
    )?;
    fr_list.set_name_and_value(
        12,
        "omission_min",
        fill_real_col(res.fold_results.iter().map(|r| r.omission_min), n_fr)?,
    )?;
    fr_list.set_name_and_value(13, "n_active_features", f_act)?;
    fr_list.set_name_and_value(14, "iterations", f_iter)?;
    fr_list.set_name_and_value(15, "converged", f_conv)?;
    let fold_results_df = make_df_owned(fr_list, n_fr)?;

    let best_model_sexp = featured_space_into_sexp(res.best_model, None)?;
    let _best_model_guard = RProtectGuard::new(best_model_sexp.0);

    let mut s_best_fc = OwnedIntegerSexp::new(1)?;
    s_best_fc[0] = (res.best_fc_idx + 1) as i32;
    let mut s_best_beta = OwnedIntegerSexp::new(1)?;
    s_best_beta[0] = (res.best_beta_idx + 1) as i32;
    let mut s_folds = OwnedIntegerSexp::new(res.folds.len())?;
    s_folds.as_mut_slice().copy_from_slice(&res.folds);
    let mut s_threads = OwnedIntegerSexp::new(1)?;
    s_threads[0] = res.n_threads_used as i32;

    let nested_df_opt: Option<OwnedListSexp> = if let Some(ref nrows_vec) = res.nested_outer_folds {
        let nr = nrows_vec.len();
        let mut nl = OwnedListSexp::new(17, true)?;
        let mut n_of = OwnedIntegerSexp::new(nr)?;
        let mut n_fc = OwnedStringSexp::new(nr)?;
        let mut n_code = OwnedStringSexp::new(nr)?;
        let mut n_tr = OwnedIntegerSexp::new(nr)?;
        let mut n_te = OwnedIntegerSexp::new(nr)?;
        let mut n_act = OwnedIntegerSexp::new(nr)?;
        for (i, r) in nrows_vec.iter().enumerate() {
            n_of[i] = r.outer_fold as i32;
            n_fc.set_elt(i, &r.selected_feature_classes)?;
            n_code.set_elt(i, &r.selected_fc_code)?;
            n_tr[i] = r.n_train as i32;
            n_te[i] = r.n_test as i32;
            n_act[i] = r.n_active_features as i32;
        }
        nl.set_name_and_value(0, "outer_fold", n_of)?;
        nl.set_name_and_value(1, "selected_feature_classes", n_fc)?;
        nl.set_name_and_value(2, "selected_fc_code", n_code)?;
        nl.set_name_and_value(
            3,
            "selected_beta_multiplier",
            fill_real_col(nrows_vec.iter().map(|r| r.selected_beta_multiplier), nr)?,
        )?;
        nl.set_name_and_value(
            4,
            "inner_cv_ipp_loglik",
            fill_real_col(nrows_vec.iter().map(|r| r.inner_cv_ipp_loglik), nr)?,
        )?;
        nl.set_name_and_value(5, "n_train", n_tr)?;
        nl.set_name_and_value(6, "n_test", n_te)?;
        nl.set_name_and_value(
            7,
            "test_ipp_loglik",
            fill_real_col(nrows_vec.iter().map(|r| r.test_ipp_loglik), nr)?,
        )?;
        nl.set_name_and_value(
            8,
            "test_gain",
            fill_real_col(nrows_vec.iter().map(|r| r.test_gain), nr)?,
        )?;
        nl.set_name_and_value(
            9,
            "test_auc",
            fill_real_col(nrows_vec.iter().map(|r| r.test_auc), nr)?,
        )?;
        nl.set_name_and_value(
            10,
            "p_roc",
            fill_real_col(nrows_vec.iter().map(|r| r.p_roc), nr)?,
        )?;
        nl.set_name_and_value(
            11,
            "p_roc_p_value",
            fill_real_col(nrows_vec.iter().map(|r| r.p_roc_p_value), nr)?,
        )?;
        nl.set_name_and_value(
            12,
            "test_tss",
            fill_real_col(nrows_vec.iter().map(|r| r.test_tss), nr)?,
        )?;
        nl.set_name_and_value(
            13,
            "tss",
            fill_real_col(nrows_vec.iter().map(|r| r.test_tss), nr)?,
        )?;
        nl.set_name_and_value(
            14,
            "omission_10pct",
            fill_real_col(nrows_vec.iter().map(|r| r.omission_10pct), nr)?,
        )?;
        nl.set_name_and_value(
            15,
            "omission_min",
            fill_real_col(nrows_vec.iter().map(|r| r.omission_min), nr)?,
        )?;
        nl.set_name_and_value(16, "n_active_features", n_act)?;
        Some(make_df_owned(nl, nr)?)
    } else {
        None
    };

    let mut out = OwnedListSexp::new(8, true)?;
    out.set_name_and_value(0, "results", results_df)?;
    out.set_name_and_value(1, "fold_results", fold_results_df)?;
    out.set_name_and_value(2, "best_fc_idx", s_best_fc)?;
    out.set_name_and_value(3, "best_beta_idx", s_best_beta)?;
    out.set_name_and_value(4, "best_model", best_model_sexp)?;
    out.set_name_and_value(5, "folds", s_folds)?;
    out.set_name_and_value(6, "n_threads_used", s_threads)?;
    match nested_df_opt {
        Some(nl_df) => out.set_name_and_value(7, "nested_outer_folds", nl_df)?,
        None => out.set_name_and_value(7, "nested_outer_folds", savvy::NullSexp)?,
    }
    Ok(out.into())
}
