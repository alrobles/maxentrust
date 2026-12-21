#' @importFrom methods slotNames slot
NULL

# Internal helper: plan row-wise blocks for streaming a terra::SpatRaster.
.maxent_plan_blocks <- function(rast) {
  nr <- terra::nrow(rast)
  if (exists("blocks", where = asNamespace("terra"), inherits = FALSE)) {
    blocks_fn <- get("blocks", envir = asNamespace("terra"), inherits = FALSE)
    bk <- tryCatch(blocks_fn(rast), error = function(e) NULL)
    if (!is.null(bk) && !is.null(bk$n) && bk$n > 0L) {
      return(list(
        n = as.integer(bk$n),
        row = as.integer(bk$row),
        nrows = as.integer(bk$nrows)
      ))
    }
  }
  if (exists("blockSize", where = asNamespace("terra"), inherits = FALSE)) {
    block_size_fn <- get("blockSize", envir = asNamespace("terra"), inherits = FALSE)
    bk <- tryCatch(block_size_fn(rast), error = function(e) NULL)
    if (!is.null(bk) && !is.null(bk$n) && bk$n > 0L) {
      return(list(
        n = as.integer(bk$n),
        row = as.integer(bk$row),
        nrows = as.integer(bk$nrows)
      ))
    }
  }
  list(n = 1L, row = 1L, nrows = as.integer(nr))
}

.maxent_get_spatraster_xptr <- function(rast) {
  slots <- methods::slotNames(rast)
  for (nm in c("cpp", "ptr", "pntr", "pnt")) {
    if (nm %in% slots) {
      xp <- methods::slot(rast, nm)
      if (typeof(xp) == "externalptr") return(xp)
      if (isS4(xp)) {
        env <- tryCatch(methods::slot(xp, ".xData"), error = function(e) NULL)
        if (is.environment(env) && exists(".pointer", envir = env, inherits = FALSE)) {
          inner <- get(".pointer", envir = env, inherits = FALSE)
          if (typeof(inner) == "externalptr") return(inner)
        }
      }
    }
  }
  stop("Could not locate SpatRaster external pointer slot ('cpp'/'ptr'/'pntr'/'pnt').")
}

.maxent_make_spatraster_stream <- function(rast) {
  blocks <- .maxent_plan_blocks(rast)
  n_layers <- terra::nlyr(rast)

  terra::readStart(rast)
  on.exit(try(terra::readStop(rast), silent = TRUE), add = TRUE)
  num_points <- 0L
  for (i in seq_len(blocks$n)) {
    m <- terra::readValues(
      rast,
      row = blocks$row[i],
      nrows = blocks$nrows[i],
      mat = TRUE
    )
    num_points <- num_points + sum(stats::complete.cases(m))
  }
  terra::readStop(rast)

  state <- new.env(parent = emptyenv())
  state$block_idx <- 0L
  state$open <- FALSE
  state$blocks <- blocks

  open_stream <- function() {
    if (!state$open) {
      terra::readStart(rast)
      state$open <- TRUE
    }
  }
  close_stream <- function() {
    if (state$open) {
      try(terra::readStop(rast), silent = TRUE)
      state$open <- FALSE
    }
  }
  reset_fn <- function() {
    close_stream()
    state$block_idx <- 0L
    open_stream()
    invisible(NULL)
  }
  next_tile_fn <- function() {
    while (state$open && state$block_idx < state$blocks$n) {
      state$block_idx <- state$block_idx + 1L
      i <- state$block_idx
      m <- terra::readValues(
        rast,
        row = state$blocks$row[i],
        nrows = state$blocks$nrows[i],
        mat = TRUE
      )
      keep <- stats::complete.cases(m)
      if (any(keep)) return(m[keep, , drop = FALSE])
    }
    close_stream()
    matrix(numeric(0), nrow = 0L, ncol = n_layers)
  }

  list(
    num_points = as.integer(num_points),
    num_layers = as.integer(n_layers),
    layer_names = names(rast),
    next_tile_fn = next_tile_fn,
    reset_fn = reset_fn,
    close_stream = close_stream
  )
}

#' Create a FeaturedSpace from a Streaming Callback Provider
#'
#' Builds a `FeaturedSpace` by draining a callback-style background provider
#' one tile at a time and generating features from the concatenated
#' `(num_points x num_layers)` matrix.
#'
#' @param num_points Integer: total number of finite background points emitted.
#' @param num_layers Integer: number of environmental layers per tile row.
#' @param layer_names Character vector of length `num_layers` naming each layer.
#' @param sample_indices Integer vector: 0-based indices of occurrence samples
#'   in the concatenated finite background stream.
#' @param feature_types Character vector of feature types to generate.
#' @param n_thresholds Number of threshold knots per continuous variable.
#' @param n_hinges Number of hinge knots per continuous variable.
#' @param next_tile_fn R function returning the next tile as a numeric matrix
#'   `(nrow x num_layers)`, or a `0`-row matrix / `NULL` at end of stream.
#' @param reset_fn R function (no arguments) rewinding the stream to the start.
#' @param use_cache Logical; wrap the callback stream in
#'   `CachingBackgroundProvider` (default `TRUE`).
#' @return External pointer to a `MaxentFeaturedSpace` object.
#' @export
maxent_featured_space_from_callback <- function(
    num_points,
    num_layers,
    layer_names,
    sample_indices,
    feature_types,
    n_thresholds,
    n_hinges,
    next_tile_fn,
    reset_fn,
    use_cache = TRUE) {
  ffi_featured_space_from_callback(
    as.integer(num_points)[1L],
    as.integer(num_layers)[1L],
    as.character(layer_names),
    as.integer(sample_indices),
    as.character(feature_types),
    as.integer(n_thresholds)[1L],
    as.integer(n_hinges)[1L],
    next_tile_fn,
    reset_fn,
    NULL,
    FALSE,
    isTRUE(use_cache)
  )
}

#' @keywords internal
maxent_featured_space_from_spatraster_callback <- function(
    preserved_rast,
    rast_xptr,
    num_points,
    num_layers,
    layer_names,
    sample_indices,
    feature_types,
    n_thresholds,
    n_hinges,
    next_tile_fn,
    reset_fn,
    enable_streaming_eval = TRUE,
    use_cache = TRUE) {
  if (typeof(rast_xptr) != "externalptr") {
    stop(
      "maxent_featured_space_from_spatraster_callback: rast_xptr must ",
      "be an external pointer (XPtr<SpatRaster>)"
    )
  }
  ffi_featured_space_from_callback(
    as.integer(num_points)[1L],
    as.integer(num_layers)[1L],
    as.character(layer_names),
    as.integer(sample_indices),
    as.character(feature_types),
    as.integer(n_thresholds)[1L],
    as.integer(n_hinges)[1L],
    next_tile_fn,
    reset_fn,
    preserved_rast,
    isTRUE(enable_streaming_eval),
    isTRUE(use_cache)
  )
}

#' @keywords internal
maxent_extract_occurrence_from_callback <- function(
    num_points,
    num_layers,
    occurrence_indices,
    next_tile_fn,
    reset_fn,
    preserved_rast = NULL) {
  ffi_extract_occurrence_from_callback(
    as.integer(num_points)[1L],
    as.integer(num_layers)[1L],
    as.integer(occurrence_indices),
    next_tile_fn,
    reset_fn,
    preserved_rast
  )
}

#' Compute Spherical Cell-Area Quadrature Weights (`cos(lat)`)
#'
#' Computes spherical geographic cell-area quadrature weights
#' `pmax(cos(lat * pi / 180), 1e-6)` for unprojected longitude/latitude grids
#' (e.g., `EPSG:4326`), preventing high-latitude cell oversampling in background
#' partition integrals while flooring polar weights at `1e-6` for strict
#' numerical positivity.
#'
#' @param lat Numeric vector of latitudes in degrees within `[-90, 90]`.
#' @return Numeric vector of positive quadrature weights in `[1e-6, 1]`.
#' @export
maxent_cos_lat_weights <- function(lat) {
  if (!is.numeric(lat)) {
    stop("`lat` must be a numeric vector of latitudes in [-90, 90].", call. = FALSE)
  }
  if (length(lat) == 0L) {
    return(numeric(0))
  }
  lat_d <- as.double(lat)
  if (any(!is.finite(lat_d) | lat_d < -90.0 | lat_d > 90.0)) {
    stop("`lat` values must be finite and within [-90, 90] degrees.", call. = FALSE)
  }
  pmax(cos(lat_d * pi / 180.0), 1e-6)
}

# Internal helper: compute per-valid-cell cos(lat) quadrature weights in exact
# finite-stream cell order from raster row center latitudes.
.maxent_raster_cos_lat_weights <- function(rast) {
  if (inherits(rast, "MaxentRaster") || inherits(rast, "terrio_rast")) {
    rast <- maxent_rast(rast)
    inf <- rast$info()
    if (inf$nrows <= 0L || inf$ncols <= 0L) {
      return(numeric(0))
    }
    row_lats <- inf$ymax - (seq_len(inf$nrows) - 0.5) * inf$res[2L]
    row_w <- maxent_cos_lat_weights(row_lats)
    vc <- rast$valid_cells()
    if (length(vc) == 0L) {
      return(numeric(0))
    }
    return(row_w[((vc - 1L) %/% inf$ncols) + 1L])
  }

  nr <- terra::nrow(rast)
  nc <- terra::ncol(rast)
  if (nr <= 0L || nc <= 0L) {
    return(numeric(0))
  }
  row_lats <- terra::yFromRow(rast, seq_len(nr))
  row_w <- maxent_cos_lat_weights(row_lats)
  blocks <- .maxent_plan_blocks(rast)
  terra::readStart(rast)
  on.exit(try(terra::readStop(rast), silent = TRUE), add = TRUE)
  chunks <- vector("list", blocks$n)
  for (i in seq_len(blocks$n)) {
    m <- terra::readValues(
      rast,
      row = blocks$row[i],
      nrows = blocks$nrows[i],
      mat = TRUE
    )
    keep <- stats::complete.cases(m)
    if (any(keep)) {
      r_seq <- seq.int(blocks$row[i], length.out = blocks$nrows[i])
      chunks[[i]] <- rep(row_w[r_seq], each = nc)[keep]
    }
  }
  terra::readStop(rast)
  out <- unlist(chunks, use.names = FALSE)
  if (is.null(out)) numeric(0) else as.double(out)
}

#' Create a FeaturedSpace Directly from a Raster Stack
#'
#' Streams a pure-Rust `MaxentRaster` (or raster file paths via `terrio`, with
#' zero `GDAL` or `terra` dependency) or a `terra::SpatRaster` tile-by-tile into
#' the Rust `FeaturedSpace` streaming constructor, filtering `NA` cells on the
#' fly and producing bit-for-bit identical models to the dense in-memory path.
#'
#' @param rast A `MaxentRaster`, a character vector of raster file paths
#'   (GeoTIFF, COG, `.asc`), or a `terra::SpatRaster`.
#' @param sample_indices Integer vector: 0-based indices of occurrence samples
#'   in the concatenated stream of finite background cells. See
#'   [maxent_raster_sample_indices()].
#' @param feature_types Character vector of feature types to generate. Any
#'   subset of `c("linear", "quadratic", "product", "threshold", "hinge")`.
#' @param n_thresholds Integer; number of threshold knots per variable.
#' @param n_hinges Integer; number of hinge knots per variable.
#' @param enable_streaming_eval Logical; when `TRUE`, enables streaming
#'   evaluation mode after construction.
#' @param prior_offsets Optional finite numeric vector of per-valid-cell prior
#'   log-offsets (`length == num_points`), or `NULL` (default).
#' @param area_weights Logical; when `TRUE`, automatically computes spherical
#'   `cos(lat)` cell-area quadrature weights from the raster's row center
#'   latitudes via [maxent_cos_lat_weights()]. Default `FALSE`.
#' @return External pointer to a `MaxentFeaturedSpace` object.
#' @seealso [maxent_featured_space()], [maxent_featured_space_from_callback()],
#'   [maxent_rast()], [maxent_cos_lat_weights()].
#' @export
maxent_featured_space_from_rast <- function(
    rast,
    sample_indices,
    feature_types = c("linear", "quadratic", "product", "threshold", "hinge"),
    n_thresholds = 10L,
    n_hinges = 10L,
    enable_streaming_eval = TRUE,
    prior_offsets = NULL,
    area_weights = FALSE) {
  sample_indices <- as.integer(sample_indices)
  if (length(sample_indices) == 0L) {
    stop("`sample_indices` must contain at least one occurrence index.")
  }

  # 100% pure-Rust GDAL-free terrio path for MaxentRaster / file paths
  if (inherits(rast, "MaxentRaster") || inherits(rast, "terrio_rast") || is.character(rast)) {
    mr <- maxent_rast(rast)
    fs <- ffi_featured_space_from_terrio_rast(
      mr,
      sample_indices,
      as.character(feature_types),
      as.integer(n_thresholds)[1L],
      as.integer(n_hinges)[1L],
      isTRUE(enable_streaming_eval),
      TRUE
    )
    if (isTRUE(area_weights)) {
      bw <- .maxent_raster_cos_lat_weights(mr)
      ffi_set_bias_weights(fs, bw)
    }
    if (!is.null(prior_offsets)) {
      maxent_set_prior_offsets(fs, prior_offsets)
    }
    return(fs)
  }

  # Seamless terra::SpatRaster block-streaming path
  if (inherits(rast, "SpatRaster")) {
    if (!requireNamespace("terra", quietly = TRUE)) {
      stop("maxent_featured_space_from_rast requires the 'terra' package for SpatRaster inputs.")
    }
    layer_names <- names(rast)
    n_layers <- length(layer_names)
    if (n_layers == 0L) {
      stop("`rast` has 0 layers.")
    }

    stream <- .maxent_make_spatraster_stream(rast)
    num_points <- stream$num_points
    if (num_points == 0L) {
      stop("`rast` contains no finite background cells.")
    }
    if (any(is.na(sample_indices) | sample_indices < 0L | sample_indices >= num_points)) {
      stop(sprintf(
        "All sample_indices must lie in [0, %d); got range [%d, %d].",
        num_points, min(sample_indices), max(sample_indices)
      ))
    }

    on.exit(stream$close_stream(), add = TRUE)
    fs <- maxent_featured_space_from_spatraster_callback(
      preserved_rast = rast,
      rast_xptr = .maxent_get_spatraster_xptr(rast),
      num_points = stream$num_points,
      num_layers = stream$num_layers,
      layer_names = stream$layer_names,
      sample_indices = sample_indices,
      feature_types = as.character(feature_types),
      n_thresholds = as.integer(n_thresholds),
      n_hinges = as.integer(n_hinges),
      next_tile_fn = stream$next_tile_fn,
      reset_fn = stream$reset_fn,
      enable_streaming_eval = isTRUE(enable_streaming_eval),
      use_cache = TRUE
    )
    if (isTRUE(area_weights)) {
      bw <- .maxent_raster_cos_lat_weights(rast)
      ffi_set_bias_weights(fs, bw)
    }
    if (!is.null(prior_offsets)) {
      maxent_set_prior_offsets(fs, prior_offsets)
    }
    return(fs)
  }

  stop(
    "`rast` must be a MaxentRaster, raster file path(s), or a terra::SpatRaster."
  )
}

#' Convert 1-Based Raster Cell Indices to 0-Based Finite-Stream Indices
#'
#' Maps 1-based full-grid cell indices into 0-based indices within the
#' concatenated stream of finite (non-`NA`) background cells emitted by
#' [maxent_featured_space_from_rast()]. Works natively on pure-Rust
#' `MaxentRaster` / file paths (zero `terra` required) as well as
#' `terra::SpatRaster`.
#'
#' @param rast A `MaxentRaster`, character vector of raster file paths, or a
#'   `terra::SpatRaster`.
#' @param cells Integer vector of 1-based raster cell indices.
#' @return Integer vector of 0-based indices within the finite-cell stream.
#'   Cells that are `NA` or fall on `NA` raster values are dropped with a warning.
#' @export
maxent_raster_sample_indices <- function(rast, cells) {
  cells <- as.integer(cells)

  if (inherits(rast, "MaxentRaster") || inherits(rast, "terrio_rast") || is.character(rast)) {
    mr <- maxent_rast(rast)
    res <- ffi_raster_sample_indices_terrio(mr, cells)
    if (res$dropped > 0L) {
      warning(sprintf(
        "%d occurrence cell(s) fall on NA raster values; they are dropped.",
        res$dropped
      ))
    }
    return(res$indices)
  }

  if (inherits(rast, "SpatRaster")) {
    if (!requireNamespace("terra", quietly = TRUE)) {
      stop("maxent_raster_sample_indices requires the 'terra' package for SpatRaster inputs.")
    }
    blocks <- .maxent_plan_blocks(rast)
    terra::readStart(rast)
    on.exit(try(terra::readStop(rast), silent = TRUE), add = TRUE)
    n_cells <- as.integer(terra::ncell(rast))
    is_finite <- logical(n_cells)
    ncol_r <- terra::ncol(rast)
    for (i in seq_len(blocks$n)) {
      m <- terra::readValues(
        rast,
        row = blocks$row[i],
        nrows = blocks$nrows[i],
        mat = TRUE
      )
      block_finite <- stats::complete.cases(m)
      start <- (blocks$row[i] - 1L) * ncol_r + 1L
      end <- start + length(block_finite) - 1L
      is_finite[start:end] <- block_finite
    }
    terra::readStop(rast)

    finite_prefix <- cumsum(is_finite) - 1L
    valid <- !is.na(cells) & cells >= 1L & cells <= n_cells
    valid[valid] <- is_finite[cells[valid]]
    if (!all(valid)) {
      warning(sprintf(
        "%d occurrence cell(s) fall on NA raster values; they are dropped.",
        sum(!valid)
      ))
    }
    return(finite_prefix[cells[valid]])
  }

  stop(
    "`rast` must be a MaxentRaster, raster file path(s), or a terra::SpatRaster."
  )
}

# Internal helper: resolve occurrence specification (1-based cells, 2-col matrix,
# or data.frame) into 1-based raster cell indices for either MaxentRaster or SpatRaster.
.maxent_occurrences_to_cells <- function(rast, occurrences, lon_col, lat_col) {
  if (is.numeric(occurrences) || is.integer(occurrences)) {
    if (!is.matrix(occurrences)) {
      return(as.integer(occurrences))
    }
  }

  if (is.matrix(occurrences) && ncol(occurrences) >= 2L) {
    xs <- as.double(occurrences[, 1L])
    ys <- as.double(occurrences[, 2L])
  } else if (is.data.frame(occurrences)) {
    if (!(lon_col %in% names(occurrences) && lat_col %in% names(occurrences))) {
      stop("occurrences data.frame must contain lon_col and lat_col.")
    }
    xs <- as.double(occurrences[[lon_col]])
    ys <- as.double(occurrences[[lat_col]])
  } else {
    stop("`occurrences` must be cells, a 2-column matrix, or a data.frame.")
  }

  if (inherits(rast, "MaxentRaster") || inherits(rast, "terrio_rast")) {
    return(ffi_raster_cells_from_xy_terrio(maxent_rast(rast), xs, ys))
  }
  terra::cellFromXY(rast, cbind(xs, ys))
}

#' Extract Environmental Values for Occurrences from a Raster Stack
#'
#' Streams finite raster rows through the same streaming provider path used by
#' [maxent_featured_space_from_rast()], returning covariate values at valid
#' occurrence locations. Supports pure-Rust `MaxentRaster` / file paths (zero
#' `terra` required) as well as `terra::SpatRaster`.
#'
#' @param rast A `MaxentRaster`, character vector of raster file paths, or a
#'   `terra::SpatRaster`.
#' @param occurrences Either a two-column matrix / `data.frame` `(x, y)` or a
#'   vector of 1-based raster cell indices.
#' @param lon_col Longitude column name when `occurrences` is a `data.frame`.
#' @param lat_col Latitude column name when `occurrences` is a `data.frame`.
#' @return Numeric matrix with one row per retained occurrence and one column
#'   per raster layer.
#' @export
maxent_extract_occurrence_env_terra <- function(
    rast,
    occurrences,
    lon_col = "longitude",
    lat_col = "latitude") {
  if (inherits(rast, "MaxentRaster") || inherits(rast, "terrio_rast") || is.character(rast)) {
    mr <- maxent_rast(rast)
    inf <- mr$info()
    cells <- .maxent_occurrences_to_cells(mr, occurrences, lon_col, lat_col)
    idx <- maxent_raster_sample_indices(mr, cells)
    if (length(idx) == 0L) {
      out <- matrix(numeric(0), nrow = 0L, ncol = inf$nlyrs)
      colnames(out) <- inf$names
      return(out)
    }
    out <- ffi_extract_occurrence_from_terrio_rast(mr, idx)
    colnames(out) <- inf$names
    return(out)
  }

  if (inherits(rast, "SpatRaster")) {
    if (!requireNamespace("terra", quietly = TRUE)) {
      stop("maxent_extract_occurrence_env_terra requires the 'terra' package for SpatRaster inputs.")
    }
    cells <- .maxent_occurrences_to_cells(rast, occurrences, lon_col, lat_col)
    idx <- maxent_raster_sample_indices(rast, cells)
    if (length(idx) == 0L) {
      out <- matrix(numeric(0), nrow = 0L, ncol = terra::nlyr(rast))
      colnames(out) <- names(rast)
      return(out)
    }
    stream <- .maxent_make_spatraster_stream(rast)
    on.exit(stream$close_stream(), add = TRUE)
    out <- maxent_extract_occurrence_from_callback(
      num_points = stream$num_points,
      num_layers = stream$num_layers,
      occurrence_indices = idx,
      next_tile_fn = stream$next_tile_fn,
      reset_fn = stream$reset_fn,
      preserved_rast = rast
    )
    colnames(out) <- names(rast)
    return(out)
  }

  stop(
    "`rast` must be a MaxentRaster, raster file path(s), or a terra::SpatRaster."
  )
}

#' Train MaxEnt Directly from a Raster Stack (`terrio` or `terra`)
#'
#' High-level convenience wrapper that builds a streaming `FeaturedSpace` from
#' `rast`, maps occurrence locations to finite-stream sample indices, and
#' trains with [maxent_fit()]. Works natively on pure-Rust `MaxentRaster` or
#' raster file paths (zero `terra` / `GDAL` needed) as well as
#' `terra::SpatRaster`.
#'
#' @param rast A `MaxentRaster`, character vector of raster file paths, or a
#'   `terra::SpatRaster`.
#' @param occurrences Either a two-column matrix / `data.frame` `(x, y)` or a
#'   vector of 1-based raster cell indices.
#' @param lon_col Longitude column name when `occurrences` is a `data.frame`.
#' @param lat_col Latitude column name when `occurrences` is a `data.frame`.
#' @param feature_types Feature type set passed to feature generation.
#' @param n_thresholds Number of threshold knots.
#' @param n_hinges Number of hinge knots.
#' @param max_iter Maximum training iterations.
#' @param convergence Convergence threshold.
#' @param beta_multiplier Regularization multiplier.
#' @param min_deviation Minimum deviation floor.
#' @param prior_offsets Optional finite numeric vector of per-valid-cell prior
#'   log-offsets (`length == num_points`), or `NULL` (default).
#' @param area_weights Logical; when `TRUE`, automatically applies spherical
#'   `cos(lat)` cell-area quadrature weights from the raster's row center
#'   latitudes via [maxent_cos_lat_weights()]. Default `FALSE`.
#' @return Named list with training results plus `model` and `sample_indices`.
#' @export
maxent_train_terra <- function(
    rast,
    occurrences,
    lon_col = "longitude",
    lat_col = "latitude",
    feature_types = c("linear", "quadratic", "product", "threshold", "hinge"),
    n_thresholds = 10L,
    n_hinges = 10L,
    max_iter = 500L,
    convergence = 1e-5,
    beta_multiplier = 1.0,
    min_deviation = 0.001,
    prior_offsets = NULL,
    area_weights = FALSE) {
  if (inherits(rast, "MaxentRaster") || inherits(rast, "terrio_rast") || is.character(rast)) {
    rast <- maxent_rast(rast)
  } else if (inherits(rast, "SpatRaster")) {
    if (!requireNamespace("terra", quietly = TRUE)) {
      stop("maxent_train_terra requires the 'terra' package for SpatRaster inputs.")
    }
  } else {
    stop("`rast` must be a MaxentRaster, raster file path(s), or a terra::SpatRaster.")
  }

  cells <- .maxent_occurrences_to_cells(rast, occurrences, lon_col, lat_col)
  sample_indices <- maxent_raster_sample_indices(rast, cells)
  if (length(sample_indices) == 0L) {
    stop("No valid occurrence points remain after finite-cell filtering.")
  }

  fs <- maxent_featured_space_from_rast(
    rast = rast,
    sample_indices = sample_indices,
    feature_types = feature_types,
    n_thresholds = n_thresholds,
    n_hinges = n_hinges,
    enable_streaming_eval = TRUE,
    prior_offsets = prior_offsets,
    area_weights = isTRUE(area_weights)
  )
  fit <- maxent_fit(
    featured_space = fs,
    max_iter = max_iter,
    convergence = convergence,
    beta_multiplier = beta_multiplier,
    min_deviation = min_deviation
  )
  fit$model <- fs
  fit$sample_indices <- sample_indices
  fit
}
