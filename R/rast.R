#' Return Runtime Metadata for the Compiled Rust and Geospatial Backend
#'
#' @return Named list with `engine`, `terrio_version`, and `gdal_free`.
#' @export
#' @examples
#' info <- maxentrust_backend_info()
#' info$gdal_free
maxentrust_backend_info <- function() {
  has_terrio <- requireNamespace("terrio", quietly = TRUE)
  list(
    engine = if (has_terrio) "rust+savvy+terrio" else "rust+savvy",
    terrio_version = if (has_terrio) as.character(utils::packageVersion("terrio")) else NA_character_,
    gdal_free = TRUE
  )
}

.has_terrio <- function() {
  requireNamespace("terrio", quietly = TRUE)
}

.has_terra <- function() {
  requireNamespace("terra", quietly = TRUE)
}

.terrio_arr_to_cell_mat <- function(arr, nr, nc, nb) {
  matrix(aperm(arr, c(2L, 1L, 3L)), nrow = nr * nc, ncol = nb)
}

.cell_mat_to_terrio_arr <- function(mat, nr, nc, nb) {
  aperm(array(as.double(mat), dim = c(nc, nr, nb)), c(2L, 1L, 3L))
}

.terrio_rast_to_maxent_rast <- function(tr, names_override = NULL) {
  d <- dim(tr)
  nr <- as.integer(d[1L])
  nc <- as.integer(d[2L])
  nb <- as.integer(d[3L])
  b <- terrio::tr_bounds(tr)
  r <- terrio::tr_res(tr)
  crs_str <- terrio::tr_crs(tr)$wkt
  if (is.null(crs_str) || is.na(crs_str)) crs_str <- ""
  lyr_names <- if (!is.null(names_override)) {
    if (length(names_override) != nb) {
      stop(sprintf("Expected %d layer names, got %d", nb, length(names_override)), call. = FALSE)
    }
    as.character(names_override)
  } else {
    names(tr)
  }
  is_file_backed <- !is.null(tr$path) && nzchar(tr$path)
  if (!is_file_backed) {
    arr <- terrio::tr_read(tr)
    mat <- .terrio_arr_to_cell_mat(arr, nr, nc, nb)
    return(MaxentRaster$from_cells_matrix(
      as.double(mat),
      nr,
      nc,
      nb,
      as.double(b[["xmin"]]),
      as.double(b[["ymin"]]),
      as.double(r[["xres"]]),
      as.double(r[["yres"]]),
      -9999.0,
      as.character(crs_str),
      as.character(lyr_names)
    ))
  }
  read_strip_fn <- function(row_off, nrows) {
    win <- terrio::tr_read_window(
      tr,
      col = 1L,
      row = as.integer(row_off) + 1L,
      width = nc,
      height = as.integer(nrows),
      unscale = TRUE
    )
    arr <- terrio::tr_read(win)
    .terrio_arr_to_cell_mat(arr, as.integer(nrows), nc, nb)
  }
  MaxentRaster$from_r_stream(
    nr,
    nc,
    nb,
    as.double(b[["xmin"]]),
    as.double(b[["ymin"]]),
    as.double(r[["xres"]]),
    as.double(r[["yres"]]),
    -9999.0,
    as.character(crs_str),
    as.character(lyr_names),
    read_strip_fn,
    tr
  )
}

.maxent_rast_to_terrio_rast <- function(mr) {
  src <- mr$source_obj()
  inf <- mr$info()
  if (inherits(src, "terrio_rast")) {
    if (!identical(names(src), inf$names)) {
      names(src) <- inf$names
    }
    return(src)
  }
  vals <- maxent_rast_values(mr)
  arr <- .cell_mat_to_terrio_arr(vals, inf$nrows, inf$ncols, inf$nlyrs)
  terrio::tr_raster(
    arr,
    ext = c(xmin = inf$xmin, ymin = inf$ymin, xmax = inf$xmax, ymax = inf$ymax),
    crs = inf$crs,
    nodata = inf$nodata,
    names = inf$names
  )
}

.maxent_rast_to_spatraster <- function(mr) {
  src <- mr$source_obj()
  inf <- mr$info()
  if (inherits(src, "SpatRaster")) {
    if (!identical(base::names(src), inf$names)) {
      base::names(src) <- inf$names
    }
    return(src)
  }
  vals <- maxent_rast_values(mr)
  r_out <- terra::rast(
    nrows = inf$nrows,
    ncols = inf$ncols,
    nlyrs = inf$nlyrs,
    xmin = inf$xmin,
    xmax = inf$xmax,
    ymin = inf$ymin,
    ymax = inf$ymax,
    crs = if (nzchar(inf$crs)) inf$crs else ""
  )
  terra::values(r_out) <- vals
  base::names(r_out) <- inf$names
  r_out
}

.open_paths_via_terrio <- function(paths, names = NULL) {
  trs <- lapply(paths, function(p) terrio::tr_raster(p, lazy = TRUE))
  nb_vec <- vapply(trs, function(t) as.integer(dim(t)[3L]), integer(1L))
  total_nb <- sum(nb_vec)
  resolve_default_names <- function() {
    unlist(lapply(seq_along(trs), function(i) {
      stem <- tools::file_path_sans_ext(basename(paths[i]))
      raw_nms <- names(trs[[i]])
      is_synth <- grepl("^lyr\\.[0-9]+$", raw_nms)
      if (any(is_synth)) {
        fallback <- if (nb_vec[i] == 1L) stem else paste0(stem, "_", seq_len(nb_vec[i]))
        raw_nms[is_synth] <- fallback[is_synth]
      }
      raw_nms
    }), use.names = FALSE)
  }
  lyr_names <- if (!is.null(names)) {
    if (length(names) != total_nb) {
      stop(sprintf("Expected %d layer names, got %d", total_nb, length(names)), call. = FALSE)
    }
    as.character(names)
  } else {
    resolve_default_names()
  }
  if (length(trs) == 1L) {
    return(.terrio_rast_to_maxent_rast(trs[[1L]], names_override = lyr_names))
  }
  d0 <- dim(trs[[1L]])
  b0 <- terrio::tr_bounds(trs[[1L]])
  r0 <- terrio::tr_res(trs[[1L]])
  crs_obj0 <- terrio::tr_crs(trs[[1L]])
  crs0 <- crs_obj0$wkt
  if (is.null(crs0) || is.na(crs0)) crs0 <- ""
  tol <- 1e-6 * max(r0[["xres"]], r0[["yres"]], 1.0)
  for (k in seq.int(2L, length(trs))) {
    dk <- dim(trs[[k]])
    bk <- terrio::tr_bounds(trs[[k]])
    if (!identical(dk[1:2], d0[1:2]) || max(abs(bk - b0)) > tol) {
      stop(sprintf("Raster '%s' does not match reference grid dimensions/extent.", paths[k]), call. = FALSE)
    }
    crs_objk <- terrio::tr_crs(trs[[k]])
    if (!isTRUE(crs_obj0$is_empty) || !isTRUE(crs_objk$is_empty)) {
      if (isTRUE(crs_obj0$is_empty) != isTRUE(crs_objk$is_empty) ||
          !identical(crs_obj0$epsg, crs_objk$epsg) ||
          (is.na(crs_obj0$epsg) && is.na(crs_objk$epsg) && !identical(crs_obj0$proj4, crs_objk$proj4))) {
        stop(sprintf("CRS does not match reference grid for '%s'.", paths[k]), call. = FALSE)
      }
    }
  }
  nr <- as.integer(d0[1L])
  nc <- as.integer(d0[2L])
  read_strip_fn <- function(row_off, nrows) {
    chunks <- lapply(seq_along(trs), function(i) {
      win <- terrio::tr_read_window(
        trs[[i]],
        col = 1L,
        row = as.integer(row_off) + 1L,
        width = nc,
        height = as.integer(nrows),
        unscale = TRUE
      )
      .terrio_arr_to_cell_mat(terrio::tr_read(win), as.integer(nrows), nc, nb_vec[i])
    })
    do.call(cbind, chunks)
  }
  MaxentRaster$from_r_stream(
    nr,
    nc,
    as.integer(total_nb),
    as.double(b0[["xmin"]]),
    as.double(b0[["ymin"]]),
    as.double(r0[["xres"]]),
    as.double(r0[["yres"]]),
    -9999.0,
    as.character(crs0),
    as.character(lyr_names),
    read_strip_fn,
    trs[[1L]]
  )
}

.open_paths_via_terra <- function(paths, names = NULL) {
  if (length(paths) > 1L) {
    r0 <- terra::rast(paths[1L])
    d0 <- c(terra::nrow(r0), terra::ncol(r0))
    e0 <- as.vector(terra::ext(r0))
    res0 <- terra::res(r0)
    c0 <- trimws(terra::crs(r0))
    tol <- 1e-6 * max(res0[1L], res0[2L], 1.0)
    for (k in seq.int(2L, length(paths))) {
      rk <- terra::rast(paths[k])
      dk <- c(terra::nrow(rk), terra::ncol(rk))
      ek <- as.vector(terra::ext(rk))
      if (!identical(dk, d0) || max(abs(ek - e0)) > tol) {
        stop(sprintf("Raster '%s' does not match reference grid dimensions/extent.", paths[k]), call. = FALSE)
      }
      ck <- trimws(terra::crs(rk))
      if (nzchar(c0) || nzchar(ck)) {
        if (nzchar(c0) != nzchar(ck) || !terra::same.crs(r0, rk)) {
          stop(sprintf("CRS does not match reference grid for '%s'.", paths[k]), call. = FALSE)
        }
      }
    }
  }
  r <- terra::rast(paths)
  nr <- as.integer(terra::nrow(r))
  nc <- as.integer(terra::ncol(r))
  nb <- as.integer(terra::nlyr(r))
  ext_v <- as.vector(terra::ext(r))
  res_v <- terra::res(r)
  crs_v <- terra::crs(r)
  lyr_names <- if (!is.null(names)) {
    if (length(names) != nb) {
      stop(sprintf("Expected %d layer names, got %d", nb, length(names)), call. = FALSE)
    }
    as.character(names)
  } else {
    base::names(r)
  }
  read_strip_fn <- function(row_off, nrows) {
    terra::readStart(r)
    on.exit(try(terra::readStop(r), silent = TRUE), add = TRUE)
    m <- terra::readValues(r, row = as.integer(row_off) + 1L, nrows = as.integer(nrows), mat = TRUE)
    storage.mode(m) <- "double"
    m
  }
  MaxentRaster$from_r_stream(
    nr,
    nc,
    nb,
    as.double(ext_v[1L]),
    as.double(ext_v[3L]),
    as.double(res_v[1L]),
    as.double(res_v[2L]),
    -9999.0,
    as.character(crs_v),
    as.character(lyr_names),
    read_strip_fn,
    r
  )
}

.maxent_project_rast_to_disk <- function(fs_ptr, mr, scale, out_path) {
  inf <- mr$info()
  if (.has_terrio()) {
    out_mem <- ffi_project_rast_memory(fs_ptr, mr, scale)
    vals <- maxent_rast_values(out_mem)[, 1L]
    mat <- matrix(vals, nrow = inf$nrows, ncol = inf$ncols, byrow = TRUE)
    tr_out <- terrio::tr_raster(
      mat,
      ext = c(xmin = inf$xmin, ymin = inf$ymin, xmax = inf$xmax, ymax = inf$ymax),
      crs = inf$crs,
      nodata = -9999.0,
      names = scale,
      datatype = "float32"
    )
    terrio::tr_write_raster(tr_out, out_path, compress = "DEFLATE", overwrite = TRUE)
    return(maxent_rast(out_path))
  }
  if (.has_terra()) {
    tmpl <- terra::rast(
      nrows = inf$nrows,
      ncols = inf$ncols,
      nlyrs = 1L,
      xmin = inf$xmin,
      xmax = inf$xmax,
      ymin = inf$ymin,
      ymax = inf$ymax,
      crs = if (nzchar(inf$crs)) inf$crs else ""
    )
    base::names(tmpl) <- scale
    terra::writeStart(tmpl, filename = out_path, overwrite = TRUE, datatype = "FLT4S", NAflag = -9999.0)
    on.exit(try(terra::writeStop(tmpl), silent = TRUE), add = TRUE)
    ffi_project_rast_stream(fs_ptr, mr, scale, function(row_off, nrows, values) {
      terra::writeValues(tmpl, values, start = as.integer(row_off) + 1L, nrows = as.integer(nrows))
    })
    terra::writeStop(tmpl)
    on.exit(NULL, add = FALSE)
    return(maxent_rast(out_path))
  }
  stop(
    "Writing non-.asc GeoTIFF projections requires the 'terrio' or 'terra' package.",
    call. = FALSE
  )
}

#' Create or Open a Raster Stack (`MaxentRaster`)
#'
#' Constructs a `MaxentRaster` object backed by pure-Rust `InMemorySpatialBackend`
#' (with native ESRI ASCII `.asc` I/O) or lazy streaming over `terrio::terrio_rast`
#' (or `terra::SpatRaster`). Accepts file paths (ESRI ASCII `.asc`, plus GeoTIFF /
#' Cloud Optimized GeoTIFF / BIL / VRT when `terrio` or `terra` is installed),
#' numeric matrices, `terrio_rast`, `GridFloat`, or `terra::SpatRaster`.
#'
#' @param x Character vector of raster file paths, a numeric `matrix`, a
#'   `MaxentRaster`, a `terrio_rast`, a `GridFloat`, or a `terra::SpatRaster`.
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
#' @examples
#' m <- matrix(1:6, nrow = 2, ncol = 3, byrow = TRUE)
#' r <- maxent_rast(m, xmin = -100, ymin = 18, res = 0.5, names = "bio1")
#' maxent_rast_info(r)$nrows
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

  if (inherits(x, "terrio_rast")) {
    return(.terrio_rast_to_maxent_rast(x, names_override = names))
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
    if (all(grepl("\\.asc$", paths, ignore.case = TRUE))) {
      out <- MaxentRaster$open_asc(paths)
      if (!is.null(names)) {
        out$set_names(as.character(names))
      }
      return(out)
    }
    if (.has_terrio()) {
      return(.open_paths_via_terrio(paths, names = names))
    }
    if (.has_terra()) {
      return(.open_paths_via_terra(paths, names = names))
    }
    stop(
      "Opening non-.asc raster files requires the 'terrio' or 'terra' package.",
      call. = FALSE
    )
  }

  if (inherits(x, "SpatRaster")) {
    if (!.has_terra()) {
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
    "Unsupported input to `maxent_rast()`: expected file path(s), matrix, MaxentRaster, terrio_rast, GridFloat, or SpatRaster.",
    call. = FALSE
  )
}

#' Return Metadata of a `MaxentRaster`
#'
#' @param r A `MaxentRaster` object (or input coercible via [maxent_rast()]).
#' @return Named list with `nrows`, `ncols`, `nlyrs`, `xmin`, `xmax`, `ymin`,
#'   `ymax`, `res`, `nodata`, `crs`, and `names`.
#' @export
#' @examples
#' r <- maxent_rast(matrix(1:4, 2, 2), xmin = 0, ymin = 0, res = 1)
#' maxent_rast_info(r)$nlyrs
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
#' @examples
#' r <- maxent_rast(matrix(1:6, 2, 3, byrow = TRUE), names = "bio1")
#' maxent_rast_values(r)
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

#' Extract Raster Values at Coordinates
#'
#' Extracts cell values across all layers at `(x, y)` coordinates, optionally
#' transforming input point coordinates from `xy_crs` into the raster's CRS
#' via `terrio::tr_transform_points()` (or `terra::project()`).
#'
#' @param r A `MaxentRaster` object (or input coercible via [maxent_rast()]).
#' @param xy Two-column matrix or `data.frame` of `(x, y)` / `(lon, lat)`
#'   coordinates, or a point `terra::SpatVector` / `sf` / `sfc` / `terrio_vect`
#'   object.
#' @param xy_crs Optional CRS string (e.g. `"EPSG:4326"`, `"EPSG:3857"`, PROJ,
#'   or WKT) describing the coordinate reference system of `xy`.
#' @return Numeric matrix of dimension `nrow(xy) x nlyrs`.
#' @export
#' @examples
#' r <- maxent_rast(matrix(1:4, 2, 2, byrow = TRUE), xmin = 0, ymin = 0, res = 1, names = "v1")
#' maxent_rast_extract(r, cbind(0.5, 1.5))
maxent_rast_extract <- function(r, xy, xy_crs = NULL) {
  r <- maxent_rast(r)
  if (inherits(xy, "terrio_vect")) {
    if (!.has_terrio()) {
      stop("Package 'terrio' is required to extract coordinates from a terrio_vect.", call. = FALSE)
    }
    if (is.null(xy_crs)) {
      vc <- terrio::tr_crs(xy)$wkt
      if (!is.null(vc) && nzchar(vc)) xy_crs <- vc
    }
    df <- as.data.frame(xy, geometry = "xy")
    xs <- as.double(df$x)
    ys <- as.double(df$y)
  } else if (inherits(xy, "SpatVector")) {
    if (!.has_terra()) {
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
      "`xy` must be a two-column matrix, data.frame, terrio_vect, SpatVector, or sf/sfc object.",
      call. = FALSE
    )
  }

  inf <- r$info()
  crs_str <- if (is.null(xy_crs) || length(xy_crs) == 0L || is.na(xy_crs[1L])) {
    ""
  } else {
    trimws(as.character(xy_crs)[1L])
  }
  if (nzchar(crs_str) && !nzchar(trimws(inf$crs))) {
    stop(
      sprintf("Target raster has no CRS defined; cannot reproject coordinates from '%s'.", crs_str),
      call. = FALSE
    )
  }
  if (nzchar(crs_str) && nzchar(trimws(inf$crs)) && !identical(tolower(crs_str), tolower(trimws(inf$crs)))) {
    fin <- is.finite(xs) & is.finite(ys)
    if (any(fin)) {
      if (.has_terrio()) {
        pts <- terrio::tr_transform_points(
          cbind(x = xs[fin], y = ys[fin]),
          src_crs = crs_str,
          dst_crs = inf$crs
        )
        xs[fin] <- pts[, "x"]
        ys[fin] <- pts[, "y"]
      } else if (.has_terra()) {
        pts <- terra::project(cbind(xs[fin], ys[fin]), from = crs_str, to = inf$crs)
        xs[fin] <- pts[, 1L]
        ys[fin] <- pts[, 2L]
      } else {
        stop(
          "Cross-CRS coordinate extraction requires the 'terrio' or 'terra' package.",
          call. = FALSE
        )
      }
    }
  }

  mat <- r$extract_xy(xs, ys)
  colnames(mat) <- inf$names
  mat
}

#' Write a `MaxentRaster` to ESRI ASCII Grid or GeoTIFF
#'
#' Writes `.asc` natively in pure Rust, and `.tif` / `.tiff` (or other GDAL-free
#' formats) via `terrio::tr_write_raster()` (or `terra::writeRaster()`).
#'
#' @param r A `MaxentRaster` object.
#' @param filename Output file path ending in `.tif` / `.tiff` or `.asc`.
#' @return Invisibly returns normalized `filename`.
#' @export
#' @examples
#' r <- maxent_rast(matrix(1:4, 2, 2), xmin = 0, ymin = 0, res = 1, names = "v1")
#' tmp <- tempfile(fileext = ".asc")
#' maxent_write_rast(r, tmp)
#' unlink(tmp)
maxent_write_rast <- function(r, filename) {
  r <- maxent_rast(r)
  out_path <- path.expand(as.character(filename)[1L])
  if (grepl("\\.asc$", out_path, ignore.case = TRUE)) {
    r$write_asc(out_path)
    return(invisible(filename))
  }
  if (.has_terrio()) {
    tr <- .maxent_rast_to_terrio_rast(r)
    terrio::tr_write_raster(tr, out_path, compress = "DEFLATE", overwrite = TRUE)
    return(invisible(filename))
  }
  if (.has_terra()) {
    sr <- .maxent_rast_to_spatraster(r)
    terra::writeRaster(sr, filename = out_path, overwrite = TRUE, datatype = "FLT8S")
    return(invisible(filename))
  }
  stop(
    "Writing non-.asc raster files requires the 'terrio' or 'terra' package.",
    call. = FALSE
  )
}

#' Crop a `MaxentRaster` to a Bounding Box
#'
#' Subsets a `MaxentRaster` (using streaming window reads for stream-backed
#' rasters) to `[xmin, xmax] x [ymin, ymax]`.
#'
#' @param r A `MaxentRaster` object (or input coercible via [maxent_rast()]).
#' @param ext Numeric vector `c(xmin, xmax, ymin, ymax)`, named list with
#'   `xmin`, `xmax`, `ymin`, `ymax`, a `MaxentRaster`, a `terrio_rast`, or a
#'   `terra::SpatExtent` / `terra::SpatRaster`.
#' @return A cropped `MaxentRaster` object.
#' @export
#' @examples
#' r <- maxent_rast(matrix(1:16, 4, 4), xmin = 0, ymin = 0, res = 1)
#' rc <- maxent_rast_crop(r, c(1, 3, 1, 3))
#' maxent_rast_info(rc)$nrows
maxent_rast_crop <- function(r, ext) {
  r <- maxent_rast(r)
  if (inherits(ext, "MaxentRaster")) {
    inf <- ext$info()
    bounds <- c(inf$xmin, inf$xmax, inf$ymin, inf$ymax)
  } else if (inherits(ext, "terrio_rast")) {
    b <- terrio::tr_bounds(ext)
    bounds <- as.double(c(b[["xmin"]], b[["xmax"]], b[["ymin"]], b[["ymax"]]))
  } else if (inherits(ext, "SpatExtent") || inherits(ext, "SpatRaster")) {
    if (!.has_terra()) {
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
      "`ext` must be a numeric vector `c(xmin, xmax, ymin, ymax)`, named list, MaxentRaster, terrio_rast, or SpatExtent.",
      call. = FALSE
    )
  }
  r$crop(bounds[1L], bounds[2L], bounds[3L], bounds[4L])
}

#' Reproject and Resample a `MaxentRaster`
#'
#' Warps a `MaxentRaster` to a target coordinate reference system (`crs`) and
#' optional output resolution (`res`) using `terrio::tr_warp()` (or
#' `terra::project()` fallback).
#'
#' @param r A `MaxentRaster` object (or input coercible via [maxent_rast()]).
#' @param crs Target CRS string (e.g. `"EPSG:3857"`, `"EPSG:4326"`, PROJ string,
#'   or WKT).
#' @param res Optional numeric scalar or length-2 vector `c(dx, dy)` of target
#'   resolution in target CRS units.
#' @param method Resampling kernel: `"bilinear"` (default), `"nearest"` /
#'   `"near"`, `"cubic"`, `"cubicspline"`, `"lanczos"`, `"average"`, `"mode"`,
#'   `"min"`, `"max"`, `"med"`, `"q1"`, `"q3"`, or `"sum"`.
#' @return A warped `MaxentRaster` object.
#' @export
#' @examples
#' if (requireNamespace("terrio", quietly = TRUE)) {
#'   r <- maxent_rast(matrix(1:16, 4, 4), xmin = -105, ymin = 19, res = 0.25, crs = "EPSG:4326")
#'   rw <- maxent_rast_warp(r, "EPSG:3857", res = 25000)
#'   maxent_rast_info(rw)$res
#' }
maxent_rast_warp <- function(r, crs, res = NULL, method = "bilinear") {
  r <- maxent_rast(r)
  if (!is.null(res)) {
    res_v <- as.double(res)
    if (length(res_v) == 1L) {
      res_pair <- c(res_v[1L], res_v[1L])
    } else if (length(res_v) >= 2L) {
      res_pair <- res_v[1:2]
    } else {
      stop("`res` must be NULL, a positive scalar, or length-2 numeric vector.", call. = FALSE)
    }
    if (!all(is.finite(res_pair)) || any(res_pair <= 0)) {
      stop("`res` values must be positive and finite.", call. = FALSE)
    }
  } else {
    res_pair <- NULL
  }

  m_chr <- as.character(method)[1L]
  if (.has_terrio()) {
    tr <- .maxent_rast_to_terrio_rast(r)
    resampling <- if (identical(tolower(m_chr), "near")) "nearest" else tolower(m_chr)
    res_arg <- if (is.null(res_pair)) {
      NULL
    } else if (abs(res_pair[1L] - res_pair[2L]) <= 1e-12) {
      res_pair[1L]
    } else {
      c(x = res_pair[1L], y = res_pair[2L])
    }
    tr_w <- terrio::tr_warp(
      tr,
      dst_crs = as.character(crs)[1L],
      res = res_arg,
      resampling = resampling
    )
    return(.terrio_rast_to_maxent_rast(tr_w))
  }
  if (.has_terra()) {
    sr <- .maxent_rast_to_spatraster(r)
    res_arg <- if (is.null(res_pair)) NULL else res_pair
    m_terra <- switch(tolower(m_chr), nearest = "near", med = "median", tolower(m_chr))
    sr_w <- terra::project(sr, y = as.character(crs)[1L], res = res_arg, method = m_terra)
    return(maxent_rast(sr_w))
  }
  stop(
    "maxent_rast_warp() requires the 'terrio' or 'terra' package.",
    call. = FALSE
  )
}

#' Query 1-Based Cell Indices on a `MaxentRaster`
#'
#' @param r A `MaxentRaster` object (or input coercible via [maxent_rast()]).
#' @param xy Optional two-column matrix or `data.frame` of `(x, y)` coordinates.
#' @param valid_only Logical: when `xy` is supplied, if `TRUE`, points falling
#'   on `NA`/NODATA cells also return `NA_integer_` (default `FALSE`).
#' @return Integer vector of 1-based cell indices.
#' @export
#' @examples
#' r <- maxent_rast(matrix(c(1, NA, 3, 4), 2, 2, byrow = TRUE), xmin = 0, ymin = 0, res = 1)
#' maxent_rast_cells(r)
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

#' Mask (and Crop) a `MaxentRaster` to an Accessible-Area (`M`) Polygon
#'
#' Clips and masks a `MaxentRaster` to an accessible calibration region (`M` in
#' the BAM framework) via `terrio` (`tr_vector()`, `tr_to_crs()`, `tr_rasterize()`)
#' or `terra` fallback.
#'
#' @param r A `MaxentRaster` object (or input coercible via [maxent_rast()]).
#' @param poly Polygon accessible area (`M`): an inline WKT character string
#'   (or character vector of WKT polygons), an inline GeoJSON string, a path to
#'   a vector file, a `terrio_vect`, or a `terra::SpatVector` / `sf` / `sfc` /
#'   `sfg` object.
#' @param crs Optional CRS string (e.g. `"EPSG:4326"`, `"EPSG:3857"`, WKT) for
#'   `poly`.
#' @param crop Logical: if `TRUE` (default), first window-crops `r` to `poly`'s
#'   bounding box before masking.
#' @param touches Logical: if `TRUE`, cells touched by polygon edges are kept
#'   inside `M` (`all_touched = TRUE`); if `FALSE` (default), only cells whose
#'   centers fall inside `M` are retained.
#' @return A masked (and optionally cropped) `MaxentRaster` object with cells
#'   outside `M` set to `NA`.
#' @export
#' @examples
#' if (requireNamespace("terrio", quietly = TRUE)) {
#'   r <- maxent_rast(matrix(1:16, 4, 4), xmin = 0, ymin = 0, res = 1, crs = "EPSG:4326")
#'   rm <- maxent_rast_mask(r, "POLYGON ((1 1, 3 1, 3 3, 1 3, 1 1))")
#'   maxent_rast_info(rm)$nrows
#' }
maxent_rast_mask <- function(r, poly, crs = NULL, crop = TRUE, touches = FALSE) {
  r <- maxent_rast(r)
  inf <- r$info()

  crs_str <- if (is.null(crs) || length(crs) == 0L || is.na(crs[1L])) {
    ""
  } else {
    trimws(as.character(crs)[1L])
  }

  if (nzchar(crs_str) && !nzchar(trimws(inf$crs))) {
    stop(
      sprintf("Target raster has no CRS defined; cannot reproject mask geometry from '%s'.", crs_str),
      call. = FALSE
    )
  }

  if (.has_terrio()) {
    v <- if (inherits(poly, "terrio_vect")) {
      if (nzchar(crs_str)) terrio::tr_assign_crs(poly, crs_str) else poly
    } else if (inherits(poly, "SpatVector")) {
      if (!.has_terra()) stop("Package 'terra' is required for SpatVector inputs.", call. = FALSE)
      if (!nzchar(crs_str)) {
        vc <- terra::crs(poly)
        if (is.character(vc) && length(vc) > 0L && nzchar(vc[1L])) crs_str <- vc[1L]
      }
      terrio::tr_vector(terra::geom(poly, wkt = TRUE), crs = crs_str)
    } else if (inherits(poly, "sf") || inherits(poly, "sfc") || inherits(poly, "sfg")) {
      if (!requireNamespace("sf", quietly = TRUE)) stop("Package 'sf' is required.", call. = FALSE)
      if (!nzchar(crs_str) && !inherits(poly, "sfg")) {
        sw <- sf::st_crs(poly)$wkt
        if (is.character(sw) && length(sw) > 0L && !is.na(sw[1L]) && nzchar(sw[1L])) crs_str <- sw[1L]
      }
      terrio::tr_vector(sf::st_as_text(sf::st_geometry(poly)), crs = crs_str)
    } else if (is.character(poly) && length(poly) >= 1L) {
      if (length(poly) == 1L) {
        cand <- poly[1L]
        if (is.na(cand) || !nzchar(trimws(cand))) {
          stop("`poly` must not be empty or NA.", call. = FALSE)
        }
        expanded <- path.expand(cand)
        if (file.exists(expanded)) {
          tv <- terrio::tr_vector(normalizePath(expanded, mustWork = TRUE))
          if (nzchar(crs_str)) tv <- terrio::tr_assign_crs(tv, crs_str)
          tv
        } else {
          terrio::tr_vector(cand, crs = crs_str)
        }
      } else {
        wkts <- as.character(poly)
        wkts <- wkts[!is.na(wkts) & nzchar(trimws(wkts))]
        if (!length(wkts)) stop("`poly` contains no non-empty polygon geometries.", call. = FALSE)
        terrio::tr_vector(wkts, crs = crs_str)
      }
    } else {
      stop(
        "`poly` must be a WKT string, GeoJSON string, vector file path, terrio_vect, SpatVector, or sf object.",
        call. = FALSE
      )
    }

    v_crs <- terrio::tr_crs(v)
    if (!isTRUE(v_crs$is_empty) && nzchar(trimws(inf$crs))) {
      r_crs <- terrio::tr_crs(inf$crs)
      if (!isTRUE(r_crs$is_empty) &&
          (!identical(v_crs$epsg, r_crs$epsg) ||
           (is.na(v_crs$epsg) && is.na(r_crs$epsg) && !identical(v_crs$proj4, r_crs$proj4)))) {
        v <- terrio::tr_to_crs(v, inf$crs)
      }
    }

    vb <- terrio::tr_bounds(v)
    if (vb[["xmax"]] <= inf$xmin || vb[["xmin"]] >= inf$xmax ||
        vb[["ymax"]] <= inf$ymin || vb[["ymin"]] >= inf$ymax) {
      stop("Mask geometry extent does not overlap raster extent.", call. = FALSE)
    }

    r_sub <- if (isTRUE(crop)) {
      maxent_rast_crop(r, c(vb[["xmin"]], vb[["xmax"]], vb[["ymin"]], vb[["ymax"]]))
    } else {
      r
    }
    sub_inf <- r_sub$info()
    tmpl <- terrio::tr_raster(
      matrix(0, nrow = sub_inf$nrows, ncol = sub_inf$ncols),
      ext = c(xmin = sub_inf$xmin, ymin = sub_inf$ymin, xmax = sub_inf$xmax, ymax = sub_inf$ymax),
      crs = sub_inf$crs,
      names = "mask"
    )
    mask_tr <- terrio::tr_rasterize(
      v,
      burn = 1,
      like = tmpl,
      init = 0,
      datatype = "Byte",
      all_touched = isTRUE(touches)
    )
    mask_vec <- as.double(aperm(terrio::tr_read(mask_tr), c(2L, 1L, 3L)))
    keep <- !is.na(mask_vec) & mask_vec > 0
    vals_mat <- maxent_rast_values(r_sub)
    vals_mat[!keep, ] <- NA_real_
    return(MaxentRaster$from_cells_matrix(
      as.double(vals_mat),
      as.integer(sub_inf$nrows),
      as.integer(sub_inf$ncols),
      as.integer(sub_inf$nlyrs),
      as.double(sub_inf$xmin),
      as.double(sub_inf$ymin),
      as.double(sub_inf$res[1L]),
      as.double(sub_inf$res[2L]),
      as.double(sub_inf$nodata),
      as.character(sub_inf$crs),
      as.character(sub_inf$names)
    ))
  }

  if (.has_terra()) {
    sv <- if (inherits(poly, "SpatVector")) {
      poly
    } else if (inherits(poly, "sf") || inherits(poly, "sfc") || inherits(poly, "sfg")) {
      if (!requireNamespace("sf", quietly = TRUE)) stop("Package 'sf' is required.", call. = FALSE)
      terra::vect(poly)
    } else if (is.character(poly) && length(poly) >= 1L) {
      if (length(poly) == 1L && file.exists(path.expand(poly[1L]))) {
        terra::vect(normalizePath(path.expand(poly[1L]), mustWork = TRUE))
      } else {
        terra::vect(as.character(poly), crs = crs_str)
      }
    } else {
      stop("Unsupported `poly` argument.", call. = FALSE)
    }
    if (nzchar(crs_str)) {
      terra::crs(sv) <- crs_str
    }
    v_crs_now <- trimws(terra::crs(sv))
    r_crs_now <- trimws(inf$crs)
    if (nzchar(v_crs_now) && !nzchar(r_crs_now)) {
      stop(
        sprintf("Target raster has no CRS defined; cannot reproject mask geometry from '%s'.", v_crs_now),
        call. = FALSE
      )
    }
    if (nzchar(v_crs_now) && nzchar(r_crs_now)) {
      if (!terra::same.crs(sv, r_crs_now)) {
        sv <- terra::project(sv, r_crs_now)
      }
    } else if (!nzchar(v_crs_now) && nzchar(r_crs_now)) {
      terra::crs(sv) <- r_crs_now
    }
    se <- as.vector(terra::ext(sv))
    if (se[2L] <= inf$xmin || se[1L] >= inf$xmax || se[4L] <= inf$ymin || se[3L] >= inf$ymax) {
      stop("Mask geometry extent does not overlap raster extent.", call. = FALSE)
    }
    sr <- .maxent_rast_to_spatraster(r)
    if (isTRUE(crop)) {
      sr <- terra::crop(sr, sv)
    }
    sr <- terra::mask(sr, sv, touches = isTRUE(touches))
    return(maxent_rast(sr))
  }

  stop(
    "maxent_rast_mask() requires the 'terrio' or 'terra' package.",
    call. = FALSE
  )
}

#' Generate a Downsampled Overview / Thumbnail Preview of a `MaxentRaster`
#'
#' Produces a low-resolution preview `MaxentRaster` whose longest dimension is
#' at most `max_dim` pixels.
#'
#' @param r A `MaxentRaster` object (or input coercible via [maxent_rast()]).
#' @param max_dim Positive integer maximum width or height in pixels (default
#'   `256L`).
#' @param method Resampling kernel: `"bilinear"` (default), `"nearest"` /
#'   `"near"`, `"cubic"`, `"cubicspline"`, `"lanczos"`, `"average"`, `"rms"`,
#'   or `"mode"`.
#' @return A downsampled `MaxentRaster` object preserving extent, CRS, and layer
#'   names.
#' @export
#' @examples
#' r <- maxent_rast(matrix(1:16, 4, 4), xmin = 0, ymin = 0, res = 1)
#' maxent_rast_info(maxent_rast_preview(r, max_dim = 2L))$ncols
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
  cat("class       : MaxentRaster\n")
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
