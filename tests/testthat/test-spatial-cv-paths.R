# Tests for v0.3-A:
# 1. Warm-started beta-multiplier regularization paths (`maxent_regularization_path`)
# 2. Deterministic spatial-block partitioning (`maxent_spatial_blocks`)
# 3. CRAN-safe scoped Rayon parallelism & `_R_CHECK_LIMIT_CORES_` thread capping
# 4. Leakage-free nested spatial CV (`maxent_enmeval(nested = TRUE)`) & `saveRDS`-ready `$best_model`
# 5. Direct pure-Rust `MaxentRaster` + `xy` input with zero `terra` / `GDAL`

.make_synthetic_niche <- function(n_bg = 320L, n_occ = 45L, seed = 2026L) {
  set.seed(seed)
  lon <- stats::runif(n_bg, -105.0, -95.0)
  lat <- stats::runif(n_bg, 15.0, 25.0)
  bio1 <- 12.0 + 1.4 * (lon + 105.0) + 2.0 * sin((lat - 15.0) / 10.0 * pi)
  bio12 <- 400.0 + 110.0 * (lat - 15.0) - 8.0 * (lon + 100.0)^2

  z1 <- (bio1 - 21.0) / 3.0
  z2 <- (bio12 - 1150.0) / 260.0
  prob <- exp(-0.5 * (z1^2 + z2^2))
  occ_rows <- sort(sample.int(n_bg, size = n_occ, replace = FALSE, prob = prob))
  sample_indices <- occ_rows - 1L

  list(
    df = data.frame(bio1 = bio1, bio12 = bio12),
    env_list = list(bio1 = bio1, bio12 = bio12),
    xy_all = cbind(x = lon, y = lat),
    occ_xy = cbind(x = lon[occ_rows], y = lat[occ_rows]),
    sample_indices = as.integer(sample_indices)
  )
}

test_that("warm-started maxent_regularization_path matches cold fits in fewer iterations", {
  dat <- .make_synthetic_niche(n_bg = 360L, n_occ = 48L, seed = 101L)
  feats_warm <- maxent_generate_features(
    dat$env_list,
    types = c("linear", "quadratic", "hinge"),
    n_hinges = 12L
  )
  feats_cold <- maxent_generate_features(
    dat$env_list,
    types = c("linear", "quadratic", "hinge"),
    n_hinges = 12L
  )
  fs_warm <- maxent_featured_space(360L, dat$sample_indices, feats_warm)
  fs_cold <- maxent_featured_space(360L, dat$sample_indices, feats_cold)

  # Unsorted caller beta order to also verify exact caller-order preservation
  betas <- c(0.5, 2.0, 4.0, 1.0, 1.5, 0.75)
  path_warm <- maxent_regularization_path(
    fs_warm,
    beta_multipliers = betas,
    max_iter = 500L,
    convergence = 1e-6,
    warm_start = TRUE
  )
  path_cold <- maxent_regularization_path(
    fs_cold,
    beta_multipliers = betas,
    max_iter = 500L,
    convergence = 1e-6,
    warm_start = FALSE
  )

  expect_equal(path_warm$summary$beta_multiplier, betas)
  expect_equal(path_cold$summary$beta_multiplier, betas)
  expect_true(is.matrix(path_warm$lambdas))
  expect_equal(ncol(path_warm$lambdas), length(betas))
  expect_equal(nrow(path_warm$lambdas), length(feats_warm))
  expect_false(is.null(rownames(path_warm$lambdas)))
  expect_true(all(nzchar(rownames(path_warm$lambdas))))

  # Converged losses, unregularized losses, and entropies match within 1e-4
  expect_equal(path_warm$summary$loss, path_cold$summary$loss, tolerance = 1e-4)
  expect_equal(path_warm$summary$unreg_loss, path_cold$summary$unreg_loss, tolerance = 1e-3)
  expect_equal(path_warm$summary$entropy, path_cold$summary$entropy, tolerance = 1e-3)

  # Warm-starting uses strictly fewer total optimizer iterations
  expect_lt(sum(path_warm$summary$iterations), sum(path_cold$summary$iterations))

  # On strictly convex L+Q features, individual lambda vectors match within 1e-4
  feats_lq_w <- maxent_generate_features(dat$env_list, types = c("linear", "quadratic"))
  feats_lq_c <- maxent_generate_features(dat$env_list, types = c("linear", "quadratic"))
  fs_lq_w <- maxent_featured_space(360L, dat$sample_indices, feats_lq_w)
  fs_lq_c <- maxent_featured_space(360L, dat$sample_indices, feats_lq_c)
  lq_warm <- maxent_regularization_path(
    fs_lq_w, beta_multipliers = c(4.0, 2.0, 1.0, 0.5),
    max_iter = 500L, convergence = 1e-6, warm_start = TRUE
  )
  lq_cold <- maxent_regularization_path(
    fs_lq_c, beta_multipliers = c(4.0, 2.0, 1.0, 0.5),
    max_iter = 500L, convergence = 1e-6, warm_start = FALSE
  )
  expect_equal(lq_warm$lambdas, lq_cold$lambdas, tolerance = 1e-4)
  expect_lt(sum(lq_warm$summary$iterations), sum(lq_cold$summary$iterations))
})

test_that("maxent_spatial_blocks supports checkerboard, grid, lat_bands and degenerate coords", {
  dat <- .make_synthetic_niche(n_bg = 300L, n_occ = 50L, seed = 202L)
  for (m in c("checkerboard", "grid", "lat_bands")) {
    folds <- maxent_spatial_blocks(dat$occ_xy, k = 5L, nx = 5L, ny = 5L, method = m)
    expect_type(folds, "integer")
    expect_length(folds, 50L)
    expect_equal(sort(unique(folds)), 1:5)
    # 100% deterministic
    expect_identical(folds, maxent_spatial_blocks(dat$occ_xy, k = 5L, nx = 5L, ny = 5L, method = m))
  }

  # Data.frame with longitude/latitude column names
  occ_df <- data.frame(
    species = "Panthera_onca",
    longitude = dat$occ_xy[, 1],
    latitude = dat$occ_xy[, 2]
  )
  expect_identical(
    maxent_spatial_blocks(occ_df, k = 5L, method = "checkerboard"),
    maxent_spatial_blocks(dat$occ_xy, k = 5L, method = "checkerboard")
  )

  # Degenerate zero-extent coordinates emit clean clumping warning and still populate 1..k
  deg_xy <- cbind(rep(-99.5, 15L), rep(19.4, 15L))
  expect_warning(
    deg_folds <- maxent_spatial_blocks(deg_xy, k = 5L),
    "occupied spatial block"
  )
  expect_equal(sort(unique(deg_folds)), 1:5)
})

test_that("n_threads = 1L and n_threads = 2L are bit-identical and _R_CHECK_LIMIT_CORES_ caps at <= 2", {
  dat <- .make_synthetic_niche(n_bg = 280L, n_occ = 40L, seed = 303L)

  old_lim <- Sys.getenv("_R_CHECK_LIMIT_CORES_", unset = NA_character_)
  old_omp <- Sys.getenv("OMP_THREAD_LIMIT", unset = NA_character_)
  on.exit({
    if (is.na(old_lim)) Sys.unsetenv("_R_CHECK_LIMIT_CORES_") else Sys.setenv("_R_CHECK_LIMIT_CORES_" = old_lim)
    if (is.na(old_omp)) Sys.unsetenv("OMP_THREAD_LIMIT") else Sys.setenv("OMP_THREAD_LIMIT" = old_omp)
  }, add = TRUE)

  Sys.unsetenv("_R_CHECK_LIMIT_CORES_")
  Sys.unsetenv("OMP_THREAD_LIMIT")

  ev1 <- maxent_enmeval(
    data = dat$df,
    sample_indices = dat$sample_indices,
    xy = dat$occ_xy,
    k = 4L,
    feature_classes = list("linear", c("linear", "quadratic"), c("linear", "quadratic", "hinge")),
    beta_multipliers = c(0.5, 1.0, 2.0),
    n_hinges = 10L,
    max_iter = 300L,
    n_threads = 1L
  )
  ev2 <- maxent_enmeval(
    data = dat$df,
    sample_indices = dat$sample_indices,
    xy = dat$occ_xy,
    k = 4L,
    feature_classes = list("linear", c("linear", "quadratic"), c("linear", "quadratic", "hinge")),
    beta_multipliers = c(0.5, 1.0, 2.0),
    n_hinges = 10L,
    max_iter = 300L,
    n_threads = 2L
  )

  expect_identical(ev1$results, ev2$results)
  expect_identical(ev1$fold_results, ev2$fold_results)
  expect_identical(ev1$best$fc_code, ev2$best$fc_code)
  expect_identical(ev1$best$beta_multiplier, ev2$best$beta_multiplier)

  # Mandatory CRAN guard: _R_CHECK_LIMIT_CORES_ = "TRUE" caps resolved threads at <= 2 even for n_threads = 8L
  Sys.setenv("_R_CHECK_LIMIT_CORES_" = "TRUE")
  expect_lte(maxentrust:::ffi_resolve_n_threads(8L), 2L)

  ev_cran <- maxent_enmeval(
    data = dat$df,
    sample_indices = dat$sample_indices,
    xy = dat$occ_xy,
    k = 4L,
    feature_classes = list("linear", c("linear", "quadratic")),
    beta_multipliers = c(1.0, 2.0),
    max_iter = 200L,
    n_threads = 8L
  )
  expect_lte(ev_cran$n_threads_used, 2L)

  # Single-config convenience wrapper maxent_spatial_cv
  cv_single <- maxent_spatial_cv(
    data = dat$env_list,
    sample_indices = dat$sample_indices,
    xy = dat$occ_xy,
    k = 4L,
    types = c("linear", "quadratic"),
    beta_multiplier = 1.0,
    max_iter = 200L,
    n_threads = 2L
  )
  expect_equal(nrow(cv_single$results), 1L)
  expect_equal(nrow(cv_single$fold_results), 4L)
})

test_that("nested = TRUE runs leakage-free nested spatial CV and returns saveRDS-ready best_model", {
  dat <- .make_synthetic_niche(n_bg = 300L, n_occ = 45L, seed = 404L)

  ev_nested <- maxent_enmeval(
    data = dat$df,
    sample_indices = dat$sample_indices,
    xy = dat$occ_xy,
    k = 4L,
    feature_classes = list("linear", c("linear", "quadratic")),
    beta_multipliers = c(0.5, 1.0, 2.0),
    max_iter = 300L,
    nested = TRUE,
    n_threads = 2L,
    seed = 42L
  )

  expect_s3_class(ev_nested$results, "data.frame")
  expect_equal(nrow(ev_nested$results), 6L)
  # Ranked descending by test_ipp_loglik
  expect_true(all(diff(ev_nested$results$test_ipp_loglik) <= 1e-12))

  nf <- ev_nested$nested_outer_folds
  expect_s3_class(nf, "data.frame")
  expect_equal(nrow(nf), 4L)
  expect_true(all(c(
    "test_ipp_loglik", "test_gain", "test_auc", "test_tss",
    "omission_10pct", "omission_min", "n_active_features"
  ) %in% names(ev_nested$results)))
  expect_true(all(c(
    "test_ipp_loglik", "test_gain", "test_auc", "p_roc",
    "tss", "omission_10pct", "omission_min", "n_active_features"
  ) %in% names(nf)))
  expect_true(all(is.finite(nf$test_ipp_loglik)))
  expect_true(all(is.finite(nf$test_auc) & nf$test_auc > 0.6))
  expect_true(all(is.finite(nf$p_roc) & nf$p_roc > 1.0))
  expect_true(all(is.finite(nf$tss) & nf$tss >= -1.0 & nf$tss <= 1.0))
  expect_true(all(is.finite(nf$omission_10pct) & nf$omission_10pct >= 0.0 & nf$omission_10pct <= 1.0))

  ns <- ev_nested$nested_summary
  expect_s3_class(ns, "data.frame")
  expect_equal(ns$statistic, c("mean", "sd"))
  expect_equal(ns$test_ipp_loglik[1L], mean(nf$test_ipp_loglik), tolerance = 1e-12)
  expect_equal(ns$p_roc[1L], mean(nf$p_roc), tolerance = 1e-12)

  # $best_model carries "maxentrust_raw" and round-trips through saveRDS/readRDS transparently
  expect_s3_class(ev_nested$best_model, "MaxentFeaturedSpace")
  expect_true(is.raw(attr(ev_nested$best_model, "maxentrust_raw")))
  rds_file <- tempfile(fileext = ".rds")
  on.exit(unlink(rds_file), add = TRUE)
  saveRDS(ev_nested$best_model, rds_file)
  reloaded <- readRDS(rds_file)
  lams_orig <- maxent_extract_lambdas(list(model = ev_nested$best_model))
  lams_reloaded <- maxent_extract_lambdas(list(model = reloaded))
  expect_equal(lams_reloaded, lams_orig, tolerance = 1e-12)
})

test_that("direct MaxentRaster + xy input to maxent_enmeval works with zero terra/GDAL", {
  nr <- 20L
  nc <- 20L
  g1_mat <- outer(seq_len(nr), seq_len(nc), function(r, c) 10 + 0.8 * c + 0.3 * r)
  g2_mat <- outer(seq_len(nr), seq_len(nc), function(r, c) 500 + 30 * r - 5 * c)
  # Inject a couple of NA cells to test finite-stream alignment
  g1_mat[1L, 1L] <- NA_real_
  g2_mat[1L, 1L] <- NA_real_

  f1 <- tempfile(fileext = ".tif")
  f2 <- tempfile(fileext = ".tif")
  on.exit(unlink(c(f1, f2)), add = TRUE)

  r1 <- maxent_rast(g1_mat, xmin = -100, ymin = 10, res = 0.5, names = "bio1")
  r2 <- maxent_rast(g2_mat, xmin = -100, ymin = 10, res = 0.5, names = "bio12")
  maxent_write_rast(r1, f1)
  maxent_write_rast(r2, f2)

  stack <- maxent_rast(c(f1, f2))

  set.seed(505L)
  # Generate occurrence coordinates concentrated in high-c, high-r quadrant
  occ_x <- stats::runif(36L, -96.0, -90.5)
  occ_y <- stats::runif(36L, 11.0, 16.0)
  occ_xy <- cbind(occ_x, occ_y)

  ev_rast <- maxent_enmeval(
    data = stack,
    xy = occ_xy,
    k = 4L,
    feature_classes = list("L", "LQ"),
    beta_multipliers = c(1.0, 2.0),
    max_iter = 250L,
    n_threads = 2L
  )

  expect_equal(nrow(ev_rast$results), 4L)
  expect_true(all(is.finite(ev_rast$results$test_ipp_loglik)))
  expect_true(all(ev_rast$results$test_auc > 0.65))

  # Winning $best_model projects directly back onto MaxentRaster via pure-Rust terrio
  pred_rast <- maxent_project_rast(ev_rast$best_model, stack, scale = "cloglog")
  expect_s3_class(pred_rast, "MaxentRaster")
  vals <- as.double(maxent_rast_values(pred_rast))
  expect_true(is.na(vals[1L]))
  expect_true(all(vals[-1L] >= 0.0 & vals[-1L] <= 1.0))
})
