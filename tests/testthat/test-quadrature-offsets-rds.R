test_that("maxent_cos_lat_weights computes exact spherical quadrature weights and validates inputs", {
  expect_equal(maxent_cos_lat_weights(numeric(0)), numeric(0))

  w <- maxent_cos_lat_weights(c(0, 60, -60, 90, -90))
  expect_equal(w, c(1.0, 0.5, 0.5, 1e-6, 1e-6), tolerance = 1e-15)

  expect_error(maxent_cos_lat_weights("45"), "numeric")
  expect_error(maxent_cos_lat_weights(c(0, NA_real_)), "within \\[-90, 90\\]")
  expect_error(maxent_cos_lat_weights(c(0, 90.001)), "within \\[-90, 90\\]")
  expect_error(maxent_cos_lat_weights(c(-90.5, 10)), "within \\[-90, 90\\]")
  expect_error(maxent_cos_lat_weights(c(0, Inf)), "within \\[-90, 90\\]")
})

test_that("area_weights = TRUE in maxent_featured_space_from_rast and maxent_train_terra matches exact cos(lat) quadrature", {
  nr <- 16L
  nc <- 10L
  # Geographic extent: lon [-50, 50], lat [-80, 80] with 10-deg cells
  m1 <- matrix(seq(5, 30, length.out = nr * nc), nrow = nr, ncol = nc, byrow = TRUE)
  m2 <- matrix(cos(seq(0, 4 * pi, length.out = nr * nc)) * 200 + 500, nrow = nr, ncol = nc, byrow = TRUE)
  # Inject NA holes at high and low latitudes to verify finite-stream alignment
  m1[2L, 3L] <- NA_real_
  m2[2L, 3L] <- NA_real_
  m1[12L, 7L] <- NA_real_
  m2[12L, 7L] <- NA_real_

  tdir <- tempfile("v02c_rast_")
  dir.create(tdir)
  on.exit(unlink(tdir, recursive = TRUE), add = TRUE)
  f1 <- file.path(tdir, "bio1.asc")
  f2 <- file.path(tdir, "bio12.asc")
  g1 <- maxent_grid_from_matrix(m1, xll = -50, yll = -80, cellsize = 10, nodata = -9999, name = "bio1")
  g2 <- maxent_grid_from_matrix(m2, xll = -50, yll = -80, cellsize = 10, nodata = -9999, name = "bio12")
  maxent_write_asc(g1, f1)
  maxent_write_asc(g2, f2)

  mr <- maxent_rast(c(f1, f2))
  occ_cells <- c(45L, 56L, 67L, 78L, 89L, 95L, 104L, 115L)
  sample_idx <- maxent_raster_sample_indices(mr, occ_cells)

  # Build streaming FeaturedSpace with area_weights = TRUE
  fs_area <- maxent_featured_space_from_rast(
    mr,
    sample_indices = sample_idx,
    feature_types = c("linear", "quadratic", "hinge"),
    n_hinges = 6L,
    area_weights = TRUE
  )
  expect_true(maxent_space_info(fs_area)$has_bias)

  # Manual dense oracle: extract valid rows & exact row center latitudes from mr
  row_lats <- 80.0 - (seq_len(nr) - 0.5) * 10.0
  full_lats <- rep(row_lats, each = nc)
  mr_vals <- maxent_rast_values(mr)
  v1_rm <- mr_vals[, 1L]
  v2_rm <- mr_vals[, 2L]
  keep <- is.finite(v1_rm) & is.finite(v2_rm)
  manual_bw <- maxent_cos_lat_weights(full_lats[keep])

  feats_dense <- maxent_generate_features(
    list(bio1 = v1_rm[keep], bio12 = v2_rm[keep]),
    types = c("linear", "quadratic", "hinge"),
    n_hinges = 6L
  )
  fs_manual <- maxent_featured_space(
    num_points = sum(keep),
    sample_indices = sample_idx,
    features = feats_dense,
    bias_weights = manual_bw
  )

  expect_equal(maxent_model_weights(fs_area), maxent_model_weights(fs_manual), tolerance = 1e-14)

  fit_area <- maxent_fit(fs_area, max_iter = 150L)
  fit_manual <- maxent_fit(fs_manual, max_iter = 150L)
  expect_equal(fit_area$lambdas, fit_manual$lambdas, tolerance = 1e-12)
  expect_equal(fit_area$loss, fit_manual$loss, tolerance = 1e-12)
  expect_equal(fit_area$entropy, fit_manual$entropy, tolerance = 1e-12)

  # High-level maxent_train_terra(..., area_weights = TRUE) vs area_weights = FALSE
  tr_area <- maxent_train_terra(
    mr,
    occurrences = occ_cells,
    feature_types = c("linear", "quadratic", "hinge"),
    n_hinges = 6L,
    max_iter = 150L,
    area_weights = TRUE
  )
  tr_unif <- maxent_train_terra(
    mr,
    occurrences = occ_cells,
    feature_types = c("linear", "quadratic", "hinge"),
    n_hinges = 6L,
    max_iter = 150L,
    area_weights = FALSE
  )
  expect_equal(tr_area$lambdas, fit_area$lambdas, tolerance = 1e-14)
  expect_false(isTRUE(all.equal(tr_area$lambdas, tr_unif$lambdas)))

  # Projected out-of-range Y coordinates reject area_weights = TRUE cleanly
  g_bad <- maxent_grid_from_matrix(m1, xll = 0, yll = 1000, cellsize = 100, nodata = -9999, name = "bio1")
  mr_bad <- maxent_rast(g_bad)
  expect_error(
    maxent_featured_space_from_rast(mr_bad, sample_indices = c(1L, 2L, 3L), area_weights = TRUE),
    "within \\[-90, 90\\]"
  )

  # Also verify terra::SpatRaster path if terra is installed
  if (requireNamespace("terra", quietly = TRUE)) {
    sr <- terra::rast(c(f1, f2))
    tr_sr <- maxent_train_terra(
      sr,
      occurrences = occ_cells,
      feature_types = c("linear", "quadratic", "hinge"),
      n_hinges = 6L,
      max_iter = 150L,
      area_weights = TRUE
    )
    expect_equal(tr_sr$lambdas, tr_area$lambdas, tolerance = 1e-12)
    expect_equal(tr_sr$entropy, tr_area$entropy, tolerance = 1e-12)
  }
})

test_that("prior_offsets matches analytical log(bias_weights) duality and decreases Sequential loss monotonically", {
  n <- 120L
  x1 <- seq(0, 25, length.out = n)
  x2 <- sin(seq(0, 3 * pi, length.out = n)) * 100 + 300
  env_list <- list(bio1 = x1, bio12 = x2)
  sample_idx <- as.integer(75:110)

  # Positive bias weights w_i > 0 vs prior log-offsets o_i = log(w_i)
  w <- exp(-1.5 + 2.8 * (seq_len(n) / n))
  log_w <- log(w)

  feats_bw <- maxent_generate_features(env_list, types = c("linear", "quadratic", "product", "hinge"), n_hinges = 6L)
  feats_po <- maxent_generate_features(env_list, types = c("linear", "quadratic", "product", "hinge"), n_hinges = 6L)

  fs_bw <- maxent_featured_space(n, sample_idx, feats_bw, bias_weights = w)
  fs_po <- maxent_featured_space(n, sample_idx, feats_po, prior_offsets = log_w)

  # At lambda = 0, Gibbs distributions must be identical
  expect_equal(maxent_model_weights(fs_po), maxent_model_weights(fs_bw), tolerance = 1e-13)

  # Sequential trajectory with non-zero prior_offsets must decrease regularized loss monotonically
  fit_po <- maxent_sequential_fit(
    fs_po,
    max_iter = 80L,
    disable_convergence_test = TRUE,
    trajectory_iterations = 0:80
  )
  fit_bw <- maxent_sequential_fit(
    fs_bw,
    max_iter = 80L,
    disable_convergence_test = TRUE,
    trajectory_iterations = 0:80
  )

  diffs <- diff(fit_po$trajectory$loss)
  expect_true(all(diffs <= 1e-13))
  expect_equal(fit_po$lambdas, fit_bw$lambdas, tolerance = 1e-7)
  expect_equal(maxent_model_weights(fs_po), maxent_model_weights(fs_bw), tolerance = 1e-8)

  # Clearing prior_offsets back to NULL restores exact zero-offset behavior
  feats_a <- maxent_generate_features(env_list, types = c("linear", "quadratic"))
  feats_b <- maxent_generate_features(env_list, types = c("linear", "quadratic"))
  fs_a <- maxent_featured_space(n, sample_idx, feats_a)
  fs_b <- maxent_featured_space(n, sample_idx, feats_b, prior_offsets = log_w)
  maxent_set_prior_offsets(fs_b, NULL)
  expect_identical(maxent_fit(fs_a, max_iter = 100L)$lambdas, maxent_fit(fs_b, max_iter = 100L)$lambdas)

  # Validation errors
  expect_error(maxent_set_prior_offsets(fs_a, c(1, 2, 3)), "length")
  bad_po <- log_w
  bad_po[5L] <- NA_real_
  expect_error(maxent_set_prior_offsets(fs_a, bad_po), "finite")
  bad_po[5L] <- Inf
  expect_error(maxent_set_prior_offsets(fs_a, bad_po), "finite")
})

test_that("maxent_serialize_model/unserialize_model and cross-process saveRDS/readRDS rehydrate bit-identically", {
  nr <- 12L
  nc <- 10L
  m1 <- matrix(seq(4, 28, length.out = nr * nc), nrow = nr, ncol = nc, byrow = TRUE)
  m2 <- matrix(sin(seq(0, 3 * pi, length.out = nr * nc)) * 150 + 450, nrow = nr, ncol = nc, byrow = TRUE)
  m3 <- matrix(rep(c(1, 2, 3), length.out = nr * nc), nrow = nr, ncol = nc, byrow = TRUE)
  m1[1L, 2L] <- NA_real_
  m2[1L, 2L] <- NA_real_
  m3[1L, 2L] <- NA_real_

  tdir <- tempfile("v02c_rds_")
  dir.create(tdir)
  on.exit(unlink(tdir, recursive = TRUE), add = TRUE)

  f1 <- file.path(tdir, "bio1.asc")
  f2 <- file.path(tdir, "bio12.asc")
  f3 <- file.path(tdir, "soil.asc")
  g1 <- maxent_grid_from_matrix(m1, xll = -20, yll = -30, cellsize = 5, nodata = -9999, name = "bio1")
  g2 <- maxent_grid_from_matrix(m2, xll = -20, yll = -30, cellsize = 5, nodata = -9999, name = "bio12")
  g3 <- maxent_grid_from_matrix(m3, xll = -20, yll = -30, cellsize = 5, nodata = -9999, name = "soil")
  maxent_write_asc(g1, f1)
  maxent_write_asc(g2, f2)
  maxent_write_asc(g3, f3)

  mr <- maxent_rast(c(f1, f2, f3))
  occ_cells <- c(35L, 46L, 57L, 68L, 74L, 83L, 92L, 103L, 111L)
  n_valid <- length(mr$valid_cells())
  po <- seq(-0.4, 0.6, length.out = n_valid)

  train_res <- maxent_train_terra(
    mr,
    occurrences = occ_cells,
    feature_types = c("linear", "quadratic", "product", "threshold", "hinge"),
    n_thresholds = 5L,
    n_hinges = 5L,
    max_iter = 200L,
    prior_offsets = po,
    area_weights = TRUE
  )
  m_orig <- train_res$model
  expect_true(is.raw(attr(m_orig, "maxentrust_raw")))

  var_names <- c("bio1", "bio12", "soil")
  grids <- list(g1, g2, g3)

  # Reference outputs before serialization
  proj_clog_orig <- maxent_grid_to_matrix(maxent_project_cloglog(m_orig, grids, var_names))
  proj_log_orig <- maxent_grid_to_matrix(maxent_project_logistic(m_orig, grids, var_names))
  proj_raw_orig <- maxent_grid_to_matrix(maxent_project_raw(m_orig, grids, var_names))
  proj_rast_orig <- maxent_rast_values(maxent_project_rast(m_orig, mr, scale = "cloglog"))
  rc_orig <- maxent_response_curve(m_orig, grids, var_names, var_index = 0L, n_steps = 25L)
  pc_orig <- maxent_percent_contribution(m_orig, var_names)
  ent_orig <- maxent_model_entropy(m_orig)
  loss_orig <- maxent_model_loss(m_orig)
  info_orig <- maxent_space_info(m_orig)
  lams_orig <- maxent_extract_lambdas(train_res)
  lam_file_orig <- file.path(tdir, "orig.lambdas")
  maxent_save_lambdas(m_orig, lam_file_orig)

  # 1. Explicit maxent_serialize_model / maxent_unserialize_model roundtrip
  raw_vec <- maxent_serialize_model(m_orig)
  expect_true(is.raw(raw_vec))
  expect_identical(raw_vec, maxent_serialize_model(train_res))
  m_unser <- maxent_unserialize_model(raw_vec)
  expect_identical(
    maxent_grid_to_matrix(maxent_project_cloglog(m_unser, grids, var_names)),
    proj_clog_orig
  )
  expect_identical(
    maxent_response_curve(m_unser, grids, var_names, var_index = 0L, n_steps = 25L),
    rc_orig
  )
  expect_identical(maxent_percent_contribution(m_unser, var_names), pc_orig)
  expect_identical(maxent_model_entropy(m_unser), ent_orig)
  expect_error(maxent_unserialize_model(as.raw(c(1, 2, 3, 4, 5))), "MXRS")

  # 2. Cross-process saveRDS -> fresh Rscript readRDS -> transparent in-place rehydration!
  rds_in <- file.path(tdir, "fitted_result.rds")
  rds_out <- file.path(tdir, "child_outputs.rds")
  rds_gen2 <- file.path(tdir, "gen2_model.rds")
  lam_file_child <- file.path(tdir, "child.lambdas")
  script_file <- file.path(tdir, "verify_rehydrate.R")

  saveRDS(train_res, rds_in)

  libs_rds <- file.path(tdir, "libpaths.rds")
  saveRDS(.libPaths(), libs_rds)

  writeLines(c(
    "args <- commandArgs(trailingOnly = TRUE)",
    ".libPaths(readRDS(args[1L]))",
    "rds_in <- args[2L]; rds_out <- args[3L]; rds_gen2 <- args[4L]; lam_out <- args[5L]",
    "f1 <- args[6L]; f2 <- args[7L]; f3 <- args[8L]",
    "library(maxentrust)",
    "res2 <- readRDS(rds_in)",
    "m2 <- res2$model",
    "# First touch is maxent_extract_lambdas to test feature_ptrs rehydration too!",
    "lams2 <- maxent_extract_lambdas(res2)",
    "g1 <- maxent_read_asc(f1); g2 <- maxent_read_asc(f2); g3 <- maxent_read_asc(f3)",
    "grids <- list(g1, g2, g3)",
    "mr <- maxent_rast(c(f1, f2, f3))",
    "var_names <- c('bio1', 'bio12', 'soil')",
    "out <- list(",
    "  lams = lams2,",
    "  proj_clog = maxent_grid_to_matrix(maxent_project_cloglog(m2, grids, var_names)),",
    "  proj_log  = maxent_grid_to_matrix(maxent_project_logistic(m2, grids, var_names)),",
    "  proj_raw  = maxent_grid_to_matrix(maxent_project_raw(m2, grids, var_names)),",
    "  proj_rast = maxent_rast_values(maxent_project_rast(m2, mr, scale = 'cloglog')),",
    "  rc        = maxent_response_curve(m2, grids, var_names, var_index = 0L, n_steps = 25L),",
    "  pc        = maxent_percent_contribution(m2, var_names),",
    "  ent       = maxent_model_entropy(m2),",
    "  loss      = maxent_model_loss(m2),",
    "  info      = maxent_space_info(m2)",
    ")",
    "maxent_save_lambdas(m2, lam_out)",
    "saveRDS(out, rds_out)",
    "saveRDS(m2, rds_gen2)"
  ), script_file)

  rscript_bin <- file.path(R.home("bin"), "Rscript")
  status <- system2(
    rscript_bin,
    args = c(
      "--vanilla",
      shQuote(c(script_file, libs_rds, rds_in, rds_out, rds_gen2, lam_file_child, f1, f2, f3))
    ),
    stdout = TRUE,
    stderr = TRUE
  )
  exit_code <- attr(status, "status")
  expect_true(is.null(exit_code) || identical(exit_code, 0L), info = paste(status, collapse = "\n"))
  expect_true(file.exists(rds_out))

  child <- readRDS(rds_out)
  expect_identical(child$lams, lams_orig)
  expect_identical(child$proj_clog, proj_clog_orig)
  expect_identical(child$proj_log, proj_log_orig)
  expect_identical(child$proj_raw, proj_raw_orig)
  expect_identical(child$proj_rast, proj_rast_orig)
  expect_identical(child$rc, rc_orig)
  expect_identical(child$pc, pc_orig)
  expect_identical(child$ent, ent_orig)
  expect_identical(child$loss, loss_orig)
  expect_identical(child$info, info_orig)
  expect_identical(readLines(lam_file_child), readLines(lam_file_orig))

  # 3. Second-generation saveRDS -> readRDS back into parent process
  m_gen2 <- readRDS(rds_gen2)
  expect_identical(
    maxent_grid_to_matrix(maxent_project_cloglog(m_gen2, grids, var_names)),
    proj_clog_orig
  )

  # 4. maxent_load_lambdas refreshes attr(fs, "maxentrust_raw") for saveRDS persistence
  sample_idx <- maxent_raster_sample_indices(mr, occ_cells)
  fs_blank <- maxent_featured_space_from_rast(
    mr,
    sample_indices = sample_idx,
    feature_types = c("linear", "quadratic", "product", "threshold", "hinge"),
    n_thresholds = 5L,
    n_hinges = 5L,
    prior_offsets = po,
    area_weights = TRUE
  )
  maxent_load_lambdas(fs_blank, lam_file_orig)
  rds_lam <- file.path(tdir, "loaded_lambdas.rds")
  saveRDS(fs_blank, rds_lam)
  lam_check_script <- file.path(tdir, "verify_loaded_lambdas.R")
  writeLines(c(
    "args <- commandArgs(trailingOnly = TRUE)",
    ".libPaths(c(readRDS(args[3]), .libPaths()))",
    "library(maxentrust)",
    "m <- readRDS(args[1])",
    "stopifnot(abs(maxent_model_entropy(m) - as.numeric(args[2])) < 1e-13)"
  ), lam_check_script)
  r_check <- system2(
    rscript_bin,
    args = c("--vanilla", shQuote(lam_check_script), shQuote(rds_lam), sprintf("%.17g", ent_orig), shQuote(libs_rds)),
    stdout = TRUE,
    stderr = TRUE
  )
  expect_true(
    is.null(attr(r_check, "status")) || identical(attr(r_check, "status"), 0L),
    info = paste(r_check, collapse = "\n")
  )
})
