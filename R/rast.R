#' Create or Open a Pure-Rust GDAL-Free Raster Stack
#'
#' Constructs a `MaxentRaster` object backed by the pure-Rust `terrio` geospatial
#' engine (zero `GDAL` or `PROJ` system dependencies). Accepts file paths
#' (GeoTIFF, Cloud Optimized GeoTIFF, ESRI ASCII `.asc`, BIL, VRT), numeric
#' matrices, or an existing `terra::SpatRaster` for seamless interoperability.
#'
#' @param x Character vector of raster file paths, a numeric `matrix`, a
#'   `MaxentRaster` object, or a `terra::SpatRaster`.
#' @param xmin,ymin Numeric lower-left corner coordinates when `x` is a `matrix`.
#' @param res Numeric scalar or length-2 vector `(dx, dy)` of cell resolution
#'   when `x` is a `matrix`.
#' @param crs Character coordinate reference system string (WKT or authority
#'   code such as `"EPSG:4326"`) when `x` is a `matrix`.
#' @param nodata Numeric sentinel value used on disk for missing cells.
#' @param names Optional character vector of layer names.
#'
#' @return An external-pointer S3 object of class `"MaxentRaster"`.
#' @export
maxent_rast <- function(x,
                        xmin = 0,
                        ymin = 0,
                        res = 1,
                        crs = "EPSG:4326",
                        nodata = -9999,
                        names = NULL) {
  if (inherits(x, "MaxentRaster")) {
    if (!is.null(names)) {
      return(x$with_names(as.character(names)))
    }
    return(x)
  }

  if (inherits(x, "maxentrust::GridFloat") || inherits(x, "GridFloat")) {
    if (!is.null(names) && length(names) != 1L) {
      stop(sprintf("Expected 1 layer name, got %d", length(names)), call. = FALSE)
    }
    inf <- grid_float_info(x)
    mat <- grid_float_to_matrix(x)
    lyr_name <- if (!is.null(names)) {
      as.character(names)[1L]
    } else if (nzchar(inf$name)) {
      inf$name
    } else {
      "layer_1"
    }
    return(MaxentRaster$from_cells_matrix(
      as.double(t(mat)),
      as.integer(inf$nrows),
      as.integer(inf$ncols),
      1L,
      as.double(inf$xll),
      as.double(inf$yll),
      as.double(inf$cellsize),
      as.double(inf$cellsize),
      as.double(inf$nodata),
      as.character(crs),
      as.character(lyr_name)
    ))
  }

  if (is.character(x)) {
    paths <- normalizePath(x, mustWork = TRUE)
    out <- MaxentRaster$open(paths)
    if (!is.null(names)) {
      out$set_names(as.character(names))
    }
    return(out)
  }

  if (inherits(x, "SpatRaster")) {
    if (!requireNamespace("terra", quietly = TRUE)) {
      stop("Package 'terra' is required to convert a SpatRaster.", call. = FALSE)
    }
    n_lyr <- as.integer(terra::nlyr(x))
    if (!is.null(names) && length(names) != n_lyr) {
      stop(sprintf("Expected %d layer names, got %d", n_lyr, length(names)), call. = FALSE)
    }
    lyr_names <- if (is.null(names)) base::names(x) else as.character(names)
    ext_v <- as.vector(terra::ext(x))
    res_v <- terra::res(x)
    nr_x <- as.integer(terra::nrow(x))
    nc_x <- as.integer(terra::ncol(x))

    if (!any(terra::inMemory(x)) && !any(terra::window(x))) {
      src_info <- tryCatch(terra::sources(x, bands = TRUE), error = function(e) NULL)
      if (is.data.frame(src_info) &&
          all(c("source", "bands") %in% colnames(src_info)) &&
          nrow(src_info) == n_lyr &&
          all(!is.na(src_info$source) & nzchar(src_info$source)) &&
          all(file.exists(src_info$source)) &&
          all(!is.na(src_info$bands) & src_info$bands >= 1L)) {
        norm_paths <- normalizePath(src_info$source, mustWork = TRUE)
        bands_int <- as.integer(src_info$bands)
        fast_rast <- tryCatch(
          MaxentRaster$open_bands(norm_paths, bands_int, as.character(lyr_names)),
          error = function(e) NULL
        )
        if (!is.null(fast_rast)) {
          inf <- fast_rast$info()
          tol <- 1e-6 * max(res_v, 1.0)
          if (inf$nrows == nr_x &&
              inf$ncols == nc_x &&
              abs(inf$xmin - ext_v[1L]) <= tol &&
              abs(inf$xmax - ext_v[2L]) <= tol &&
              abs(inf$ymin - ext_v[3L]) <= tol &&
              abs(inf$ymax - ext_v[4L]) <= tol) {
            return(fast_rast)
          }
        }
      }
    }

    vals <- terra::values(x, mat = TRUE)
    crs_v <- terra::crs(x)
    return(MaxentRaster$from_cells_matrix(
      as.double(vals),
      nr_x,
      nc_x,
      n_lyr,
      as.double(ext_v[1L]),
      as.double(ext_v[3L]),
      as.double(res_v[1L]),
      as.double(res_v[2L]),
      as.double(nodata),
      as.character(crs_v),
      as.character(lyr_names)
    ))
  }

  if (is.matrix(x)) {
    if (!is.null(names) && length(names) != 1L) {
      stop(sprintf("Expected 1 layer name, got %d", length(names)), call. = FALSE)
    }
    nr <- nrow(x)
    nc <- ncol(x)
    res_v <- if (length(res) == 1L) c(res, res) else res[1:2]
    # R matrix is column-major (nrow x ncol); raster cell buffer is row-major
    row_major <- as.double(t(x))
    lyr_name <- if (is.null(names)) "layer_1" else as.character(names)[1L]
    return(MaxentRaster$from_cells_matrix(
      row_major,
      as.integer(nr),
      as.integer(nc),
      1L,
      as.double(xmin),
      as.double(ymin),
      as.double(res_v[1L]),
      as.double(res_v[2L]),
      as.double(nodata),
      as.character(crs),
      lyr_name
    ))
  }

  stop(
    "Unsupported input to `maxent_rast()`: expected file path(s), matrix, MaxentRaster, or SpatRaster.",
    call. = FALSE
  )
}

#' Return Metadata of a `MaxentRaster`
#'
#' @param r A `MaxentRaster` object (or input coercible via [maxent_rast()]).
#' @return Named list with `nrows`, `ncols`, `nlyrs`, `xmin`, `xmax`, `ymin`,
#'   `ymax`, `res`, `nodata`, `crs`, and `names`.
#' @export
maxent_rast_info <- function(r) {
  r <- maxent_rast(r)
  r$info()
}

#' Read Cell Values or a Row Strip from a `MaxentRaster`
#'
#' @param r A `MaxentRaster` object.
#' @param row_off Zero-based starting row index (default `0L`).
#' @param nrows Number of rows to read (defaults to all rows).
#' @return Numeric matrix of dimension `(nrows * ncols) x nlyrs` with column
#'   names set to layer names.
#' @export
maxent_rast_values <- function(r, row_off = 0L, nrows = NULL) {
  r <- maxent_rast(r)
  inf <- r$info()
  if (is.null(nrows)) {
    nrows <- inf$nrows - as.integer(row_off)
  }
  mat <- r$read_rows(as.integer(row_off), as.integer(nrows))
  colnames(mat) <- inf$names
  mat
}

#' Extract Raster Values at Coordinates via Pure-Rust `terrio`
#'
#' Extracts cell values across all layers at `(x, y)` coordinates using
#' tile-sorted lookups over cached `LazyRaster` handles, optionally transforming
#' input point coordinates from `xy_crs` into the raster's CRS on-the-fly via
#' `terrio::crs::Transformer`.
#'
#' @param r A `MaxentRaster` object (or input coercible via [maxent_rast()]).
#' @param xy Two-column matrix or `data.frame` of `(x, y)` / `(lon, lat)`
#'   coordinates, or a point `terra::SpatVector` / `sf` / `sfc` object.
#' @param xy_crs Optional CRS string (e.g. `"EPSG:4326"`, `"EPSG:3857"`, PROJ,
#'   or WKT) describing the coordinate reference system of `xy`. Automatically
#'   inferred when `xy` is a `SpatVector` or `sf`/`sfc` object and `xy_crs` is
#'   `NULL`.
#' @return Numeric matrix of dimension `nrow(xy) x nlyrs`.
#' @export
maxent_rast_extract <- function(r, xy, xy_crs = NULL) {
  r <- maxent_rast(r)
  if (inherits(xy, "SpatVector")) {
    if (!requireNamespace("terra", quietly = TRUE)) {
      stop("Package 'terra' is required to extract coordinates from a SpatVector.", call. = FALSE)
    }
    if (is.null(xy_crs)) {
      v_crs <- terra::crs(xy)
      if (is.character(v_crs) && length(v_crs) > 0L && nzchar(v_crs[1L])) {
        xy_crs <- v_crs[1L]
      }
    }
    crds <- terra::crds(xy, df = FALSE)
    xs <- as.double(crds[, 1L])
    ys <- as.double(crds[, 2L])
  } else if (inherits(xy, "sf") || inherits(xy, "sfc")) {
    if (!requireNamespace("sf", quietly = TRUE)) {
      stop("Package 'sf' is required to extract coordinates from an sf/sfc object.", call. = FALSE)
    }
    if (is.null(xy_crs)) {
      sf_wkt <- sf::st_crs(xy)$wkt
      if (is.character(sf_wkt) && length(sf_wkt) > 0L && !is.na(sf_wkt[1L]) && nzchar(sf_wkt[1L])) {
        xy_crs <- sf_wkt[1L]
      }
    }
    crds <- sf::st_coordinates(xy)
    if (ncol(crds) < 2L) {
      stop("`xy` sf geometry must contain 2D coordinates (X, Y).", call. = FALSE)
    }
    xs <- as.double(crds[, 1L])
    ys <- as.double(crds[, 2L])
  } else if (is.data.frame(xy) || is.matrix(xy)) {
    if (ncol(xy) < 2L) {
      stop("`xy` must have at least 2 columns (x, y).", call. = FALSE)
    }
    if (is.matrix(xy)) {
      xs <- as.double(xy[, 1L])
      ys <- as.double(xy[, 2L])
    } else {
      xs <- as.double(xy[[1L]])
      ys <- as.double(xy[[2L]])
    }
  } else {
    stop(
      "`xy` must be a two-column matrix, data.frame, SpatVector, or sf/sfc object.",
      call. = FALSE
    )
  }

  crs_str <- if (is.null(xy_crs) || length(xy_crs) == 0L || is.na(xy_crs[1L])) {
    ""
  } else {
    as.character(xy_crs)[1L]
  }
  mat <- if (nzchar(trimws(crs_str))) {
    r$extract_xy_crs(xs, ys, crs_str)
  } else {
    r$extract_xy(xs, ys)
  }
  colnames(mat) <- r$info()$names
  mat
}

#' Write a `MaxentRaster` to GeoTIFF or ESRI ASCII Grid
#'
#' @param r A `MaxentRaster` object.
#' @param filename Output file path ending in `.tif` / `.tiff` or `.asc`.
#' @return Invisibly returns normalized `filename`.
#' @export
maxent_write_rast <- function(r, filename) {
  r <- maxent_rast(r)
  r$write(path.expand(as.character(filename)[1L]))
  invisible(filename)
}

#' Crop a `MaxentRaster` to a Bounding Box via Pure-Rust `terrio`
#'
#' Subsets a `MaxentRaster` (using streaming window reads for file-backed
#' rasters) to `[xmin, xmax] x [ymin, ymax]` without `GDAL` or `terra`.
#'
#' @param r A `MaxentRaster` object (or input coercible via [maxent_rast()]).
#' @param ext Numeric vector `c(xmin, xmax, ymin, ymax)`, named list with
#'   `xmin`, `xmax`, `ymin`, `ymax`, a `MaxentRaster`, or a `terra::SpatExtent`
#'   / `terra::SpatRaster`.
#' @return A cropped `MaxentRaster` object.
#' @export
maxent_rast_crop <- function(r, ext) {
  r <- maxent_rast(r)
  if (inherits(ext, "MaxentRaster")) {
    inf <- ext$info()
    bounds <- c(inf$xmin, inf$xmax, inf$ymin, inf$ymax)
  } else if (inherits(ext, "SpatExtent") || inherits(ext, "SpatRaster")) {
    if (!requireNamespace("terra", quietly = TRUE)) {
      stop("Package 'terra' is required to extract extent from terra objects.", call. = FALSE)
    }
    bounds <- as.double(as.vector(terra::ext(ext)))
  } else if (is.list(ext) && all(c("xmin", "xmax", "ymin", "ymax") %in% names(ext))) {
    bounds <- as.double(c(ext$xmin, ext$xmax, ext$ymin, ext$ymax))
  } else if (is.numeric(ext) && length(ext) == 4L) {
    if (!is.null(names(ext)) && all(c("xmin", "xmax", "ymin", "ymax") %in% names(ext))) {
      bounds <- as.double(ext[c("xmin", "xmax", "ymin", "ymax")])
    } else {
      bounds <- as.double(ext)
    }
  } else {
    stop(
      "`ext` must be a numeric vector `c(xmin, xmax, ymin, ymax)`, named list, MaxentRaster, or SpatExtent.",
      call. = FALSE
    )
  }
  r$crop(bounds[1L], bounds[2L], bounds[3L], bounds[4L])
}

#' Reproject and Resample a `MaxentRaster` via Pure-Rust `terrio`
#'
#' Warps a `MaxentRaster` to a target coordinate reference system (`crs`) and
#' optional output resolution (`res`) using `terrio::ops::warp::warp` and
#' `terrio::crs::SpatialRef::parse` with zero `GDAL` or `PROJ` system libraries.
#'
#' @param r A `MaxentRaster` object (or input coercible via [maxent_rast()]).
#' @param crs Target CRS string (e.g. `"EPSG:3857"`, `"EPSG:4326"`, PROJ string,
#'   or WKT).
#' @param res Optional numeric scalar or length-2 vector `c(dx, dy)` of target
#'   resolution in target CRS units. If `NULL` (default), resolution is chosen
#'   automatically.
#' @param method Resampling kernel: `"bilinear"` (default), `"nearest"` /
#'   `"near"`, `"cubic"`, `"cubicspline"`, `"lanczos"`, `"average"`, `"mode"`,
#'   `"min"`, `"max"`, `"med"`, `"q1"`, `"q3"`, or `"sum"`.
#' @return A warped `MaxentRaster` object.
#' @export
maxent_rast_warp <- function(r, crs, res = NULL, method = "bilinear") {
  r <- maxent_rast(r)
  if (is.null(res)) {
    rx <- -1.0
    ry <- -1.0
  } else {
    res_v <- as.double(res)
    if (length(res_v) == 1L) {
      rx <- res_v[1L]
      ry <- res_v[1L]
    } else if (length(res_v) >= 2L) {
      rx <- res_v[1L]
      ry <- res_v[2L]
    } else {
      stop("`res` must be NULL, a positive scalar, or length-2 numeric vector.", call. = FALSE)
    }
    if (!is.finite(rx) || !is.finite(ry) || rx <= 0 || ry <= 0) {
      stop("`res` values must be positive and finite.", call. = FALSE)
    }
  }
  r$warp(as.character(crs)[1L], rx, ry, as.character(method)[1L])
}

#' Query 1-Based Cell Indices on a `MaxentRaster` Without `terra`
#'
#' When `xy` is `NULL`, returns an integer vector of 1-based row-major cell
#' indices (`1 .. nrows * ncols`) for all cells with valid finite (non-`NA` /
#' non-`NaN`) values across all layers (analogous to `terra::cells(r)`).
#' When `xy` is a two-column coordinate matrix or `data.frame`, returns the
#' 1-based cell index for each `(x, y)` point (`NA_integer_` if out of bounds,
#' analogous to `terra::cellFromXY(r, xy)`).
#'
#' @param r A `MaxentRaster` object (or input coercible via [maxent_rast()]).
#' @param xy Optional two-column matrix or `data.frame` of `(x, y)` coordinates.
#' @param valid_only Logical: when `xy` is supplied, if `TRUE`, points falling
#'   on `NA`/NODATA cells also return `NA_integer_` (default `FALSE`).
#' @return Integer vector of 1-based cell indices.
#' @export
maxent_rast_cells <- function(r, xy = NULL, valid_only = FALSE) {
  r <- maxent_rast(r)
  if (is.null(xy)) {
    return(r$valid_cells())
  }
  if (is.matrix(xy)) {
    if (ncol(xy) < 2L) {
      stop("`xy` must have at least 2 columns (x, y).", call. = FALSE)
    }
    xs <- as.double(xy[, 1L])
    ys <- as.double(xy[, 2L])
  } else if (is.data.frame(xy)) {
    if (ncol(xy) < 2L) {
      stop("`xy` must have at least 2 columns (x, y).", call. = FALSE)
    }
    xs <- as.double(xy[[1L]])
    ys <- as.double(xy[[2L]])
  } else {
    stop("`xy` must be NULL or a two-column matrix or data.frame.", call. = FALSE)
  }
  r$cells_from_xy(xs, ys, as.logical(valid_only)[1L])
}

#' Mask (and Crop) a `MaxentRaster` to an Accessible-Area (`M`) Polygon via Pure-Rust `terrio`
#'
#' Clips and masks a `MaxentRaster` to an accessible calibration region (`M` in
#' the BAM framework) without `GDAL`, `GEOS`, or `PROJ` system dependencies.
#' Supports inline WKT (`"POLYGON ((...))"`, `"MULTIPOLYGON (((...)))"`), inline
#' GeoJSON strings, vector file paths (`.geojson`, `.json`, `.shp`, `.fgb`,
#' `.kml`, `.gpkg`), or `terra::SpatVector` / `sf` polygon objects.
#'
#' @param r A `MaxentRaster` object (or input coercible via [maxent_rast()]).
#' @param poly Polygon accessible area (`M`): an inline WKT character string
#'   (or character vector of WKT polygons), an inline GeoJSON string, a path to
#'   a vector file, or a `terra::SpatVector` / `sf` / `sfc` / `sfg` object.
#' @param crs Optional CRS string (e.g. `"EPSG:4326"`, `"EPSG:3857"`, WKT) for
#'   `poly`. When `poly` and `r` have different non-empty CRSes, polygon
#'   vertices are reprojected into `r`'s CRS via `terrio::crs::Transformer`.
#' @param crop Logical: if `TRUE` (default), first window-crops `r` to `poly`'s
#'   bounding box before rasterizing the mask.
#' @param touches Logical: if `TRUE`, cells touched by polygon edges are kept
#'   inside `M` (`all_touched = TRUE`); if `FALSE` (default), only cells whose
#'   centers fall inside `M` are retained.
#' @return A masked (and optionally cropped) `MaxentRaster` object with cells
#'   outside `M` set to `NA` / `nodata`.
#' @export
maxent_rast_mask <- function(r, poly, crs = NULL, crop = TRUE, touches = FALSE) {
  r <- maxent_rast(r)

  encode_wkt_vec <- function(wkts) {
    wkts <- as.character(wkts)
    wkts <- wkts[!is.na(wkts) & nzchar(trimws(wkts))]
    if (length(wkts) == 0L) {
      stop("`poly` contains no non-empty polygon geometries.", call. = FALSE)
    }
    if (length(wkts) == 1L) {
      wkts[1L]
    } else {
      escaped <- gsub('"', '\\"', gsub("\\", "\\\\", wkts, fixed = TRUE), fixed = TRUE)
      paste0("[", paste0('"', escaped, '"', collapse = ","), "]")
    }
  }

  if (inherits(poly, "SpatVector")) {
    if (!requireNamespace("terra", quietly = TRUE)) {
      stop("Package 'terra' is required to mask with a SpatVector.", call. = FALSE)
    }
    if (is.null(crs)) {
      v_crs <- terra::crs(poly)
      if (is.character(v_crs) && length(v_crs) > 0L && nzchar(v_crs[1L])) {
        crs <- v_crs[1L]
      }
    }
    geom_str <- encode_wkt_vec(terra::geom(poly, wkt = TRUE))
  } else if (inherits(poly, "sf") || inherits(poly, "sfc") || inherits(poly, "sfg")) {
    if (!requireNamespace("sf", quietly = TRUE)) {
      stop("Package 'sf' is required to mask with an sf/sfc/sfg object.", call. = FALSE)
    }
    if (is.null(crs) && !inherits(poly, "sfg")) {
      sf_wkt <- sf::st_crs(poly)$wkt
      if (is.character(sf_wkt) && length(sf_wkt) > 0L && !is.na(sf_wkt[1L]) && nzchar(sf_wkt[1L])) {
        crs <- sf_wkt[1L]
      }
    }
    geom_str <- encode_wkt_vec(sf::st_as_text(sf::st_geometry(poly)))
  } else if (is.character(poly) && length(poly) >= 1L) {
    if (length(poly) == 1L) {
      cand <- poly[1L]
      if (is.na(cand) || !nzchar(trimws(cand))) {
        stop("`poly` must not be empty or NA.", call. = FALSE)
      }
      expanded <- path.expand(cand)
      geom_str <- if (file.exists(expanded)) {
        normalizePath(expanded, mustWork = TRUE)
      } else {
        cand
      }
    } else {
      geom_str <- encode_wkt_vec(poly)
    }
  } else {
    stop(
      "`poly` must be a WKT string, GeoJSON string, vector file path, SpatVector, or sf object.",
      call. = FALSE
    )
  }

  crs_str <- if (is.null(crs) || length(crs) == 0L || is.na(crs[1L])) {
    ""
  } else {
    as.character(crs)[1L]
  }

  r$mask_by_geometry(
    geom_str,
    crs_str,
    as.logical(crop)[1L],
    as.logical(touches)[1L]
  )
}

#' Generate a Downsampled Overview / Thumbnail Preview of a `MaxentRaster`
#'
#' Produces a low-resolution preview `MaxentRaster` whose longest dimension is
#' at most `max_dim` pixels using `terrio::LazyRaster::read_resampled`
#' (automatically reading Cloud Optimized GeoTIFF internal overview levels when
#' available without decoding the full-resolution raster).
#'
#' @param r A `MaxentRaster` object (or input coercible via [maxent_rast()]).
#' @param max_dim Positive integer maximum width or height in pixels (default
#'   `256L`). Rasters already smaller than `max_dim` in both dimensions keep
#'   their native dimensions.
#' @param method Resampling kernel: `"bilinear"` (default), `"nearest"` /
#'   `"near"`, `"cubic"`, `"cubicspline"`, `"lanczos"`, `"average"`, `"rms"`,
#'   or `"mode"`.
#' @return A downsampled `MaxentRaster` object preserving extent, CRS, and layer
#'   names.
#' @export
maxent_rast_preview <- function(r, max_dim = 256L, method = "bilinear") {
  r <- maxent_rast(r)
  md <- as.integer(max_dim)[1L]
  if (is.na(md) || md < 1L) {
    stop("`max_dim` must be a positive integer >= 1.", call. = FALSE)
  }
  r$preview(md, as.character(method)[1L])
}

#' @export
print.MaxentRaster <- function(x, ...) {
  inf <- x$info()
  cat("class       : MaxentRaster (pure-Rust terrio)\n")
  cat(sprintf(
    "dimensions  : %d, %d, %d  (nrow, ncol, nlyr)\n",
    inf$nrows, inf$ncols, inf$nlyrs
  ))
  cat(sprintf("resolution  : %g, %g  (x, y)\n", inf$res[1L], inf$res[2L]))
  cat(sprintf(
    "extent      : %g, %g, %g, %g  (xmin, xmax, ymin, ymax)\n",
    inf$xmin, inf$xmax, inf$ymin, inf$ymax
  ))
  cat(sprintf(
    "coord. ref. : %s\n",
    if (nzchar(inf$crs)) substr(inf$crs, 1L, 60L) else "(none)"
  ))
  cat(sprintf("names       : %s\n", paste(inf$names, collapse = ", ")))
  invisible(x)
}
