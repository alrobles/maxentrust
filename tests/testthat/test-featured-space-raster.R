# Streaming raster & callback providers: pure-Rust terrio + terra SpatRaster parity.

# ============================================================================
# Part 1: 100% Pure-Rust GDAL-free MaxentRaster & .asc file-path streaming
#         (ZERO terra / GDAL required!)
# ============================================================================

build_pure_rust_raster <- function(n_rows = 20L, n_cols = 3L, na_cells = integer(0)) {
  n_cells <- n_rows * n_cols
  # Deterministic non-collinear covariates without RNG dependence
  idx <- seq_len(n_cells)
  bio1 <- seq(10, 30, length.out = n_cells) + 0.5 * sin(idx * 0.7)
  bio12 <- seq(500, 2000, length.out = n_cells) + 20.0 * cos(idx * 1.1)
  if (length(na_cells) > 0L) {
    bio12[na_cells] <- NA_real_
  }
  mat <- cbind(bio1 = bio1, bio12 = bio12)
  MaxentRaster$from_cells_matrix(
    as.double(mat),
    as.integer(n_rows),
    as.integer(n_cols),
    2L,
    0.0,
    0.0,
    1.0,
    1.0,
    -9999.0,
    "EPSG:4326",
    c("bio1", "bio12")
  )
}

test_that("pure-Rust MaxentRaster streaming matches dense path bit-for-bit (all feature types)", {
  mr <- build_pure_rust_raster(na_cells = c(4L, 17L, 25L, 26L, 27L, 51L))
  vals <- maxent_rast_values(mr)
  dense <- vals[stats::complete.cases(vals), , drop = FALSE]

  sample_indices <- c(2L, 9L, 21L, 35L, 48L)
  ftypes <- c("linear", "quadratic", "product", "threshold", "hinge")

  feats <- maxent_generate_features(
    data = list(bio1 = dense[, "bio1"], bio12 = dense[, "bio12"]),
    types = ftypes,
    n_thresholds = 10L,
    n_hinges = 10L
  )
  fs_dense <- maxent_featured_space(nrow(dense), sample_indices, feats)
  res_dense <- maxent_fit(fs_dense, max_iter = 50L)

  fs_stream <- maxent_featured_space_from_rast(
    rast = mr,
    sample_indices = sample_indices,
    feature_types = ftypes,
    n_thresholds = 10L,
    n_hinges = 10L,
    enable_streaming_eval = TRUE
  )
  res_stream <- maxent_fit(fs_stream, max_iter = 50L)

  expect_equal(res_stream$lambdas, res_dense$lambdas, tolerance = 1e-14)
  expect_equal(res_stream$loss, res_dense$loss, tolerance = 1e-14)
  expect_equal(res_stream$entropy, res_dense$entropy, tolerance = 1e-14)
  expect_equal(res_stream$iterations, res_dense$iterations)
})

test_that("pure-Rust MaxentRaster sample indices, occurrence extraction, and maxent_train_terra work without terra", {
  mr <- build_pure_rust_raster(na_cells = c(5L, 10L, 15L))

  expect_warning(
    idx <- maxent_raster_sample_indices(mr, c(1L, 10L, NA_integer_, 20L)),
    "drop"
  )
  expect_equal(idx, c(0L, 16L))

  pts <- data.frame(
    longitude = c(0.5, 1.5, 2.5, 0.5, 2.5),
    latitude = c(1.5, 5.5, 10.5, 12.5, 18.5)
  )
  env_got <- maxent_extract_occurrence_env_terra(
    mr,
    occurrences = pts,
    lon_col = "longitude",
    lat_col = "latitude"
  )
  env_ref <- maxent_rast_extract(mr, pts)
  expect_equal(env_got, env_ref, tolerance = 1e-14)

  auto <- maxent_train_terra(
    rast = mr,
    occurrences = pts,
    lon_col = "longitude",
    lat_col = "latitude",
    feature_types = c("linear", "quadratic"),
    max_iter = 50L
  )
  expect_true(inherits(auto$model, "externalptr"))
  expect_true(is.finite(auto$loss))
  expect_equal(length(maxent_extract_lambdas(auto)), 4L)
})

test_that("pure-Rust file-path streaming works directly on .asc files", {
  p1 <- system.file("extdata", "golden", "asym", "bio1.asc", package = "maxentrust")
  p2 <- system.file("extdata", "golden", "asym", "bio2.asc", package = "maxentrust")
  expect_true(nzchar(p1) && nzchar(p2))

  fit <- maxent_train_terra(
    rast = c(p1, p2),
    occurrences = c(69L, 78L, 79L, 80L, 88L, 89L, 90L, 98L, 99L, 100L),
    feature_types = c("linear", "quadratic"),
    max_iter = 50L
  )
  expect_true(is.finite(fit$loss))
  expect_equal(length(fit$lambdas), 4L)
})

test_that("maxent_featured_space_from_callback streams R closures cleanly", {
  mr <- build_pure_rust_raster(n_rows = 12L, n_cols = 3L)
  dense <- maxent_rast_values(mr)

  cursor <- 0L
  tile_rows <- 9L
  reset_fn <- function() {
    cursor <<- 0L
    invisible(NULL)
  }
  next_tile_fn <- function() {
    if (cursor >= nrow(dense)) {
      return(matrix(numeric(0), nrow = 0L, ncol = ncol(dense)))
    }
    end_r <- min(nrow(dense), cursor + tile_rows)
    out <- dense[(cursor + 1L):end_r, , drop = FALSE]
    cursor <<- end_r
    out
  }

  sample_idx <- c(1L, 8L, 17L, 25L, 33L)
  fs_cb <- maxent_featured_space_from_callback(
    num_points = nrow(dense),
    num_layers = ncol(dense),
    layer_names = colnames(dense),
    sample_indices = sample_idx,
    feature_types = c("linear", "quadratic"),
    n_thresholds = 5L,
    n_hinges = 5L,
    next_tile_fn = next_tile_fn,
    reset_fn = reset_fn,
    use_cache = TRUE
  )
  res_cb <- maxent_fit(fs_cb, max_iter = 40L)

  fs_mr <- maxent_featured_space_from_rast(
    rast = mr,
    sample_indices = sample_idx,
    feature_types = c("linear", "quadratic"),
    n_thresholds = 5L,
    n_hinges = 5L
  )
  res_mr <- maxent_fit(fs_mr, max_iter = 40L)

  expect_equal(res_cb$lambdas, res_mr$lambdas, tolerance = 1e-14)
  expect_equal(res_cb$loss, res_mr$loss, tolerance = 1e-14)
})

test_that("maxent_featured_space_from_callback preserves R unwind conditions without stack imbalance", {
  mr <- build_pure_rust_raster(n_rows = 8L, n_cols = 3L)
  dense <- maxent_rast_values(mr)

  # 1. Error thrown in next_tile_fn during construction (including custom condition class)
  err_cond <- errorCondition("custom callback error", class = "maxent_test_cb_error")
  bad_next <- function() stop(err_cond)
  noop_reset <- function() invisible(NULL)

  expect_no_warning(
    expect_error(
      maxent_featured_space_from_callback(
        num_points = nrow(dense),
        num_layers = ncol(dense),
        layer_names = colnames(dense),
        sample_indices = c(1L, 5L, 10L),
        feature_types = c("linear"),
        n_thresholds = 5L,
        n_hinges = 5L,
        next_tile_fn = bad_next,
        reset_fn = noop_reset,
        use_cache = FALSE
      ),
      regexp = "custom callback error",
      class = "maxent_test_cb_error"
    )
  )

  # 2. Error thrown in reset_fn mid-training when streaming eval is active
  pass_count <- 0L
  cursor <- 0L
  reset_boom_later <- function() {
    pass_count <<- pass_count + 1L
    if (pass_count >= 5L) {
      stop("custom reset callback error")
    }
    cursor <<- 0L
    invisible(NULL)
  }
  tile_ok <- function() {
    if (cursor >= nrow(dense)) {
      return(matrix(numeric(0), nrow = 0L, ncol = ncol(dense)))
    }
    end_r <- min(nrow(dense), cursor + 8L)
    out <- dense[(cursor + 1L):end_r, , drop = FALSE]
    cursor <<- end_r
    out
  }

  fs_stream <- maxent_featured_space_from_callback(
    num_points = nrow(dense),
    num_layers = ncol(dense),
    layer_names = colnames(dense),
    sample_indices = c(1L, 5L, 10L),
    feature_types = c("linear"),
    n_thresholds = 5L,
    n_hinges = 5L,
    next_tile_fn = tile_ok,
    reset_fn = reset_boom_later,
    use_cache = FALSE
  )
  ffi_set_streaming_eval(fs_stream, TRUE)
  expect_no_warning(
    expect_error(
      maxent_fit(fs_stream, max_iter = 10L),
      "custom reset callback error"
    )
  )
})

test_that("spoofed foreign external pointers are rejected safely", {
  fake_ptr <- methods::new("externalptr")
  class(fake_ptr) <- c("MaxentFeaturedSpace", "externalptr")
  expect_error(maxent_featured_space_info(fake_ptr), "external pointer")

  fake_feat <- methods::new("externalptr")
  class(fake_feat) <- c("MaxentFeature", "externalptr")
  expect_error(maxent_feature_info(fake_feat), "external pointer")
})

# ============================================================================
# Part 2: Full maxentcpp terra::SpatRaster streaming test suite
# ============================================================================

build_test_raster <- function(n_rows = 20L, n_cols = 3L) {
  skip_if_no_terra()
  n_cells <- n_rows * n_cols
  idx <- seq_len(n_cells)
  bio1 <- seq(10, 30, length.out = n_cells) + 0.5 * sin(idx * 0.7)
  bio12 <- seq(500, 2000, length.out = n_cells) + 20.0 * cos(idx * 1.1)
  r1 <- terra::rast(
    nrows = n_rows, ncols = n_cols,
    xmin = 0, xmax = n_cols, ymin = 0, ymax = n_rows,
    vals = bio1
  )
  names(r1) <- "bio1"
  r2 <- terra::rast(
    nrows = n_rows, ncols = n_cols,
    xmin = 0, xmax = n_cols, ymin = 0, ymax = n_rows,
    vals = bio12
  )
  names(r2) <- "bio12"
  c(r1, r2)
}

raster_to_dense <- function(rast) {
  vals <- terra::values(rast, mat = TRUE)
  vals[stats::complete.cases(vals), , drop = FALSE]
}

train_args <- list(
  max_iter = 50L,
  convergence = 1e-5,
  beta_multiplier = 1.0,
  min_deviation = 0.001
)

fit_dense <- function(rast, sample_indices, feature_types) {
  dense <- raster_to_dense(rast)
  features <- maxent_generate_features(
    data = stats::setNames(as.list(as.data.frame(dense)), names(rast)),
    types = feature_types,
    n_thresholds = 10L,
    n_hinges = 10L
  )
  fs <- maxent_featured_space(
    num_points = nrow(dense),
    sample_indices = sample_indices,
    features = features
  )
  res <- do.call(maxent_fit, c(list(featured_space = fs), train_args))
  list(fs = fs, res = res)
}

fit_streaming <- function(rast, sample_indices, feature_types) {
  fs <- maxent_featured_space_from_rast(
    rast = rast,
    sample_indices = sample_indices,
    feature_types = feature_types,
    n_thresholds = 10L,
    n_hinges = 10L
  )
  res <- do.call(maxent_fit, c(list(featured_space = fs), train_args))
  list(fs = fs, res = res)
}

test_that("streaming path matches dense path bit-for-bit (linear + quadratic)", {
  skip_if_no_terra()
  rast <- build_test_raster()
  sample_indices <- c(3L, 11L, 29L, 41L, 55L)
  feature_types <- c("linear", "quadratic")

  dense <- fit_dense(rast, sample_indices, feature_types)
  streamed <- fit_streaming(rast, sample_indices, feature_types)

  expect_equal(streamed$res$lambdas, dense$res$lambdas, tolerance = 1e-14)
  expect_equal(streamed$res$loss, dense$res$loss, tolerance = 1e-14)
  expect_equal(streamed$res$entropy, dense$res$entropy, tolerance = 1e-14)
  expect_equal(streamed$res$iterations, dense$res$iterations)
})

test_that("streaming path matches dense path (all feature types)", {
  skip_if_no_terra()
  rast <- build_test_raster()
  sample_indices <- c(3L, 11L, 29L, 41L, 55L)
  feature_types <- c("linear", "quadratic", "product", "threshold", "hinge")

  dense <- fit_dense(rast, sample_indices, feature_types)
  streamed <- fit_streaming(rast, sample_indices, feature_types)

  expect_equal(streamed$res$lambdas, dense$res$lambdas, tolerance = 1e-14)
  expect_equal(streamed$res$loss, dense$res$loss, tolerance = 1e-14)
  expect_equal(streamed$res$entropy, dense$res$entropy, tolerance = 1e-14)
})

test_that("streaming path survives NA cells identical to dense path", {
  skip_if_no_terra()
  rast <- build_test_raster()
  na_cells <- c(4L, 17L, 33L, 51L)
  terra::values(rast[[2]])[na_cells] <- NA_real_

  sample_indices <- c(3L, 10L, 25L, 40L, 50L)
  feature_types <- c("linear", "quadratic")

  dense <- fit_dense(rast, sample_indices, feature_types)
  streamed <- fit_streaming(rast, sample_indices, feature_types)

  expect_equal(streamed$res$lambdas, dense$res$lambdas, tolerance = 1e-14)
  expect_equal(streamed$res$loss, dense$res$loss, tolerance = 1e-14)
})

test_that("maxent_raster_sample_indices maps cells into the finite stream", {
  skip_if_no_terra()
  rast <- build_test_raster()
  terra::values(rast[[1]])[c(5L, 10L, 15L)] <- NA_real_

  cells <- c(1L, 10L, 20L)
  expect_warning(
    idx <- maxent_raster_sample_indices(rast, cells),
    "drop"
  )
  expect_equal(idx, c(0L, 16L))
})

test_that("streaming path handles mid-stream all-NA blocks without truncation", {
  skip_if_no_terra()
  rast <- build_test_raster(n_rows = 20L, n_cols = 3L)
  old_memfrac <- terra::terraOptions(print = FALSE)$memfrac
  terra::terraOptions(memfrac = 1e-6)
  on.exit(terra::terraOptions(memfrac = old_memfrac), add = TRUE)

  terra::values(rast[[1]])[25:27] <- NA_real_
  terra::values(rast[[2]])[25:27] <- NA_real_

  sample_indices <- c(3L, 10L, 25L, 40L, 50L)
  feature_types <- c("linear", "quadratic")

  dense <- fit_dense(rast, sample_indices, feature_types)
  streamed <- fit_streaming(rast, sample_indices, feature_types)

  expect_equal(streamed$res$lambdas, dense$res$lambdas, tolerance = 1e-14)
  expect_equal(streamed$res$loss, dense$res$loss, tolerance = 1e-14)
})

test_that("maxent_raster_sample_indices handles NA cells without error", {
  skip_if_no_terra()
  rast <- build_test_raster()
  cells <- c(1L, NA_integer_, 20L)
  expect_warning(
    idx <- maxent_raster_sample_indices(rast, cells),
    "drop"
  )
  expect_equal(idx, c(0L, 19L))
})

test_that("maxent_extract_occurrence_env_terra matches terra::extract", {
  skip_if_no_terra()
  rast <- build_test_raster()
  pts <- data.frame(
    longitude = c(0.5, 1.5, 2.5),
    latitude = c(1.5, 5.5, 10.5)
  )

  got <- maxent_extract_occurrence_env_terra(
    rast,
    occurrences = pts,
    lon_col = "longitude",
    lat_col = "latitude"
  )
  expect_equal(colnames(got), names(rast))

  cells <- terra::cellFromXY(rast, as.matrix(pts[, c("longitude", "latitude")]))
  ref <- terra::values(rast, mat = TRUE)[cells, , drop = FALSE]
  expect_equal(unname(got), unname(ref), tolerance = 1e-14)
})

test_that("maxent_train_terra matches manual streaming fit and terrio MaxentRaster fit", {
  skip_if_no_terra()
  rast <- build_test_raster()
  pts <- data.frame(
    longitude = c(0.5, 1.5, 2.5, 0.5, 2.5),
    latitude = c(1.5, 5.5, 10.5, 12.5, 18.5)
  )
  feature_types <- c("linear", "quadratic")

  cells <- terra::cellFromXY(rast, as.matrix(pts[, c("longitude", "latitude")]))
  idx <- maxent_raster_sample_indices(rast, cells)

  manual_fs <- maxent_featured_space_from_rast(
    rast = rast,
    sample_indices = idx,
    feature_types = feature_types,
    n_thresholds = 10L,
    n_hinges = 10L,
    enable_streaming_eval = TRUE
  )
  manual <- maxent_fit(
    manual_fs,
    max_iter = 50L, convergence = 1e-5,
    beta_multiplier = 1.0, min_deviation = 0.001
  )

  auto_terra <- maxent_train_terra(
    rast = rast,
    occurrences = pts,
    lon_col = "longitude",
    lat_col = "latitude",
    feature_types = feature_types,
    n_thresholds = 10L,
    n_hinges = 10L,
    max_iter = 50L,
    convergence = 1e-5,
    beta_multiplier = 1.0,
    min_deviation = 0.001
  )

  auto_terrio <- maxent_train_terra(
    rast = maxent_rast(rast),
    occurrences = pts,
    lon_col = "longitude",
    lat_col = "latitude",
    feature_types = feature_types,
    n_thresholds = 10L,
    n_hinges = 10L,
    max_iter = 50L,
    convergence = 1e-5,
    beta_multiplier = 1.0,
    min_deviation = 0.001
  )

  expect_equal(auto_terra$sample_indices, idx)
  expect_equal(auto_terra$lambdas, manual$lambdas, tolerance = 1e-14)
  expect_equal(auto_terra$loss, manual$loss, tolerance = 1e-14)
  expect_equal(auto_terra$entropy, manual$entropy, tolerance = 1e-14)
  expect_equal(auto_terrio$lambdas, auto_terra$lambdas, tolerance = 1e-14)
  expect_equal(auto_terrio$loss, auto_terra$loss, tolerance = 1e-14)
  expect_true(inherits(auto_terra$model, "externalptr"))
})
