# Tests for spatial projection scales, point extraction, feature_names mapping,
# deprecated unnormalized exports, and pure-Rust terrio streaming maxent_project_rast().

make_projection_model <- function() {
  dim <- maxent_dimension(nrows = 3, ncols = 3, xll = 0, yll = 0, cellsize = 1)
  g0 <- maxent_grid(dim, "env0")
  g1 <- maxent_grid(dim, "env1")
  idx <- 0L
  for (r in 0:2) {
    for (cc in 0:2) {
      grid_set_value(g0, r, cc, idx / 8.0)
      grid_set_value(g1, r, cc, 0.5)
      idx <- idx + 1L
    }
  }

  vals0 <- vapply(0:8, function(i) i / 8.0, numeric(1))
  vals1 <- rep(0.5, 9)
  env_data <- list(env0 = vals0, env1 = vals1)
  features <- maxent_generate_features(
    env_data,
    types = "linear",
    n_thresholds = 0L,
    n_hinges = 0L
  )
  model <- maxent_featured_space(9L, c(6L, 7L, 8L), features)
  maxent_fit(model, max_iter = 200L, convergence = 1e-5, beta_multiplier = 1.0)
  list(model = model, grids = list(g0, g1), names = c("env0", "env1"))
}

test_that("cloglog projection values are in [0, 1]", {
  m <- make_projection_model()

  cloglog_grid <- maxent_project_cloglog(m$model, m$grids, m$names)
  cloglog_mat <- maxent_grid_to_matrix(cloglog_grid)

  expect_true(inherits(cloglog_grid, "externalptr"))
  expect_true(all(cloglog_mat >= 0 & cloglog_mat <= 1))
})

test_that("logistic projection values are in [0, 1]", {
  m <- make_projection_model()

  logistic_grid <- maxent_project_logistic(m$model, m$grids, m$names)
  logistic_mat <- maxent_grid_to_matrix(logistic_grid)

  expect_true(inherits(logistic_grid, "externalptr"))
  expect_true(all(logistic_mat >= 0 & logistic_mat <= 1))
})

test_that("cloglog and logistic values are in [0, 1] and increase monotonically with raw", {
  m <- make_projection_model()

  raw_grid <- maxent_project_raw(m$model, m$grids, m$names)
  cloglog_grid <- maxent_project_cloglog(m$model, m$grids, m$names)
  logistic_grid <- maxent_project_logistic(m$model, m$grids, m$names)

  raw_mat <- maxent_grid_to_matrix(raw_grid)
  cloglog_mat <- maxent_grid_to_matrix(cloglog_grid)
  logistic_mat <- maxent_grid_to_matrix(logistic_grid)

  expect_true(all(raw_mat >= 0 & raw_mat <= 1))
  expect_true(all(cloglog_mat >= 0 & cloglog_mat <= 1))
  expect_true(all(logistic_mat >= 0 & logistic_mat <= 1))

  expect_gt(stats::cor(as.vector(raw_mat), as.vector(cloglog_mat), method = "spearman"), 0.99)
  expect_gt(stats::cor(as.vector(raw_mat), as.vector(logistic_mat), method = "spearman"), 0.99)
})

test_that("cloglog_java matches 1 - exp(-exp(H) * raw_java)", {
  m <- make_projection_model()

  raw_java_grid <- maxent_project_raw(m$model, m$grids, m$names)
  cloglog_java_grid <- maxent_project_cloglog(m$model, m$grids, m$names)

  raw_java_mat <- maxent_grid_to_matrix(raw_java_grid)
  cloglog_java_mat <- maxent_grid_to_matrix(cloglog_java_grid)

  h <- maxent_model_entropy(m$model)
  exp_h <- exp(h)

  expected <- 1.0 - exp(-exp_h * raw_java_mat)
  expect_equal(cloglog_java_mat, expected, tolerance = 1e-5)
  expect_true(all(cloglog_java_mat >= 0 & cloglog_java_mat <= 1))
})

test_that("logistic_java matches (exp(H) * raw_java) / (1 + exp(H) * raw_java)", {
  m <- make_projection_model()

  raw_java_grid <- maxent_project_raw(m$model, m$grids, m$names)
  logistic_java_grid <- maxent_project_logistic(m$model, m$grids, m$names)

  raw_java_mat <- maxent_grid_to_matrix(raw_java_grid)
  logistic_java_mat <- maxent_grid_to_matrix(logistic_java_grid)

  h <- maxent_model_entropy(m$model)
  exp_h <- exp(h)
  scaled <- exp_h * raw_java_mat
  expected <- scaled / (1.0 + scaled)

  expect_equal(logistic_java_mat, expected, tolerance = 1e-5)
  expect_true(all(logistic_java_mat >= 0 & logistic_java_mat <= 1))
})

test_that("extract_predictions_raw_java matches project_raw_java sampled at 0-based points", {
  m <- make_projection_model()

  rows <- c(0L, 1L, 2L)
  cols <- c(0L, 1L, 2L)

  pt_raw_java <- maxent_extract_predictions_raw(m$model, m$grids, m$names, rows, cols)
  raw_java_grid <- maxent_project_raw(m$model, m$grids, m$names)
  raw_java_mat <- maxent_grid_to_matrix(raw_java_grid)

  grid_vals <- mapply(function(r, c) raw_java_mat[r + 1L, c + 1L], rows, cols)
  expect_equal(pt_raw_java, grid_vals, tolerance = 1e-5)
})

test_that("extract_predictions_cloglog and logistic match formulas", {
  m <- make_projection_model()

  rows <- c(0L, 1L, 2L)
  cols <- c(0L, 1L, 2L)

  pt_raw <- maxent_extract_predictions_raw(m$model, m$grids, m$names, rows, cols)
  pt_cloglog <- maxent_extract_predictions_cloglog(m$model, m$grids, m$names, rows, cols)
  pt_logistic <- maxent_extract_predictions_logistic(m$model, m$grids, m$names, rows, cols)

  h <- maxent_model_entropy(m$model)
  exp_h <- exp(h)

  expect_equal(pt_cloglog, 1.0 - exp(-exp_h * pt_raw), tolerance = 1e-5)
  scaled <- exp_h * pt_raw
  expect_equal(pt_logistic, scaled / (1.0 + scaled), tolerance = 1e-5)
})

test_that("Projection and extract_predictions_raw work with multi-type features (quadratic + hinge + product)", {
  dim <- maxent_dimension(nrows = 3, ncols = 3, xll = 0, yll = 0, cellsize = 1)
  g0 <- maxent_grid(dim, "env0")
  g1 <- maxent_grid(dim, "env1")
  idx <- 0L
  for (r in 0:2) {
    for (cc in 0:2) {
      grid_set_value(g0, r, cc, idx / 8.0)
      grid_set_value(g1, r, cc, (1.0 - idx / 8.0)^2)
      idx <- idx + 1L
    }
  }

  vals0 <- vapply(0:8, function(i) i / 8.0, numeric(1))
  vals1 <- (1.0 - vals0)^2
  env_data <- list(env0 = vals0, env1 = vals1)
  features <- maxent_generate_features(
    env_data,
    types = c("linear", "quadratic", "product", "hinge"),
    n_thresholds = 0L,
    n_hinges = 2L
  )
  expect_gt(length(features), 2L)

  model <- maxent_featured_space(9L, c(6L, 7L, 8L), features)
  maxent_fit(model, max_iter = 100L, convergence = 1e-3, beta_multiplier = 1.0)

  pred <- maxent_project_cloglog(model, list(g0, g1), c("env0", "env1"))
  mat <- maxent_grid_to_matrix(pred)
  expect_equal(dim(mat), c(3L, 3L))
  expect_true(all(!is.na(mat)))
  expect_true(all(mat >= 0 & mat <= 1))

  # Reordered feature_names / grids produce identical spatial output
  pred_swapped <- maxent_project_cloglog(model, list(g1, g0), c("env1", "env0"))
  expect_equal(maxent_grid_to_matrix(pred_swapped), mat, tolerance = 1e-7)

  preds <- maxent_extract_predictions_raw(
    model,
    list(g0, g1),
    c("env0", "env1"),
    c(0L, 1L, 2L),
    c(0L, 1L, 2L)
  )
  expect_length(preds, 3L)
  expect_true(all(is.finite(preds) & preds >= 0 & preds <= 1))
})

test_that("NODATA cells propagate to NODATA in projected grids and NaN in point extraction", {
  m <- make_projection_model()
  grid_set_value(m$grids[[2L]], 1L, 2L, -9999.0)

  clog_mat <- maxent_grid_to_matrix(maxent_project_cloglog(m$model, m$grids, m$names))
  expect_true(is.na(clog_mat[2L, 3L]))
  expect_equal(sum(is.na(clog_mat)), 1L)

  pts <- maxent_extract_predictions_raw(
    m$model,
    m$grids,
    m$names,
    c(0L, 1L, 99L),
    c(0L, 2L, 0L)
  )
  expect_true(is.finite(pts[1L]))
  expect_true(is.nan(pts[2L]))
  expect_true(is.nan(pts[3L]))
})

test_that("Low-level deprecated unnormalized projection exports maintain 1:1 symbol and formula parity", {
  m <- make_projection_model()

  g_raw <- project_raw_deprecated(m$model, m$grids, m$names)
  g_clog <- project_cloglog_deprecated(m$model, m$grids, m$names)
  g_log <- project_logistic_deprecated(m$model, m$grids, m$names)

  m_raw <- maxent_grid_to_matrix(g_raw)
  m_clog <- maxent_grid_to_matrix(g_clog)
  m_log <- maxent_grid_to_matrix(g_log)

  expect_equal(m_clog, 1.0 - exp(-m_raw), tolerance = 1e-5)
  expect_equal(m_log, m_raw / (1.0 + m_raw), tolerance = 1e-5)

  pts_unnorm <- extract_predictions_deprecated(
    m$model,
    m$grids,
    m$names,
    c(0L, 1L, 2L),
    c(0L, 1L, 2L)
  )
  dn <- maxent_space_info(m$model)$density_normalizer
  pts_java <- extract_predictions_raw(
    m$model,
    m$grids,
    m$names,
    c(0L, 1L, 2L),
    c(0L, 1L, 2L)
  )
  expect_equal(pmin(1.0, pts_unnorm / dn), pts_java, tolerance = 1e-12)
})

test_that("Pure-Rust terrio streaming maxent_project_rast projects in-memory, reordered, and disk (.tif / .asc) rasters", {
  p1 <- system.file("extdata", "golden", "asym", "bio1.asc", package = "maxentrust")
  p2 <- system.file("extdata", "golden", "asym", "bio2.asc", package = "maxentrust")
  expect_true(nzchar(p1) && nzchar(p2))

  fit <- maxent_train_terra(
    rast = c(p1, p2),
    occurrences = c(69L, 78L, 79L, 80L, 88L, 89L, 90L, 98L, 99L, 100L),
    feature_types = c("linear", "quadratic"),
    max_iter = 50L
  )

  g1 <- maxent_read_asc(p1)
  g2 <- maxent_read_asc(p2)

  for (sc in c("cloglog", "logistic", "raw")) {
    # Accepts both fit list ($model) and direct FeaturedSpace pointer, plus reversed file order!
    r_pred <- maxent_project_rast(fit, c(p2, p1), scale = sc)
    expect_true(inherits(r_pred, "MaxentRaster"))
    inf <- maxent_rast_info(r_pred)
    expect_equal(inf$nlyrs, 1L)
    expect_equal(inf$names, sc)

    r_mat <- matrix(maxent_rast_values(r_pred)[, 1L], nrow = inf$nrows, ncol = inf$ncols, byrow = TRUE)
    g_pred <- switch(
      sc,
      cloglog = maxent_project_cloglog(fit$model, list(g1, g2), c("bio1", "bio2")),
      logistic = maxent_project_logistic(fit$model, list(g1, g2), c("bio1", "bio2")),
      raw = maxent_project_raw(fit$model, list(g1, g2), c("bio1", "bio2"))
    )
    expect_equal(r_mat, maxent_grid_to_matrix(g_pred), tolerance = 1e-5)
  }

  # Direct streaming write to GeoTIFF (.tif) and ESRI ASCII (.asc) via terrio
  tif_file <- tempfile(fileext = ".tif")
  asc_file <- tempfile(fileext = ".asc")
  on.exit(unlink(c(tif_file, asc_file)), add = TRUE)

  r_tif <- maxent_project_rast(fit$model, c(p1, p2), scale = "cloglog", filename = tif_file)
  r_asc <- maxent_project_rast(fit$model, c(p1, p2), scale = "cloglog", filename = asc_file)
  expect_true(file.exists(tif_file))
  expect_true(file.exists(asc_file))

  vals_mem <- maxent_rast_values(maxent_project_rast(fit$model, c(p1, p2), scale = "cloglog"))
  vals_tif <- maxent_rast_values(r_tif)
  vals_asc <- maxent_rast_values(r_asc)
  expect_equal(as.numeric(vals_tif), as.numeric(vals_mem), tolerance = 1e-12)
  expect_equal(as.numeric(vals_asc), as.numeric(vals_mem), tolerance = 1e-5)
})
