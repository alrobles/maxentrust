# Tests for maxent_run() across GridFloat lists, MaxentRaster, .asc/.tif paths, and SpatRaster

.make_synthetic_landscape <- function() {
  nr <- 10L
  nc <- 10L
  m1 <- matrix(seq(10, 30, length.out = nr * nc), nrow = nr, ncol = nc)
  m2 <- matrix(rep(seq(200, 1200, length.out = nc), each = nr), nrow = nr, ncol = nc)
  g1 <- maxent_grid_from_matrix(m1, xll = 0, yll = 0, cellsize = 1, name = "bio1")
  g2 <- maxent_grid_from_matrix(m2, xll = 0, yll = 0, cellsize = 1, name = "bio12")

  # Presence occurrences clustered in upper-right quadrant
  occ_df <- data.frame(
    species = "Synth_sp",
    long = c(6.5, 7.5, 8.5, 9.5, 6.5, 7.5, 8.5, 9.5),
    lat = c(6.5, 6.5, 6.5, 6.5, 8.5, 8.5, 8.5, 8.5),
    stringsAsFactors = FALSE
  )
  list(m1 = m1, m2 = m2, g1 = g1, g2 = g2, occ_df = occ_df)
}

test_that("maxent_run works with named and unnamed GridFloat lists and writes outputs", {
  dat <- .make_synthetic_landscape()
  out_dir <- tempfile("maxent_run_gf_")
  on.exit(unlink(out_dir, recursive = TRUE), add = TRUE)

  capture.output(
    res <- maxent_run(
      species = "Synth_sp",
      env_grids = list(bio1 = dat$g1, bio12 = dat$g2),
      occ_df = dat$occ_df,
      output_dir = out_dir,
      n_background = 80L,
      types = c("linear", "quadratic"),
      max_iter = 100L,
      seed = 42L
    )
  )

  expect_named(
    res,
    c("model", "fit_result", "evaluation", "contributions", "permutation_importance", "output_dir")
  )
  expect_true(res$evaluation$auc > 0.5)
  expect_true(file.exists(file.path(out_dir, "maxentResults.csv")))
  expect_true(file.exists(file.path(out_dir, "Synth_sp.lambdas")))
  expect_true(file.exists(file.path(out_dir, "Synth_sp_omission.csv")))
  expect_true(file.exists(file.path(out_dir, "Synth_sp_samplePredictions.csv")))
  expect_true(file.exists(file.path(out_dir, "Synth_sp.png")))
  expect_true(file.exists(file.path(out_dir, "plots", "Synth_sp_varimp.png")))
  expect_true(file.exists(file.path(out_dir, "plots", "Synth_sp_bio1.png")))

  lambdas <- maxent_extract_lambdas(res)
  expect_true(is.numeric(lambdas))
  expect_true(length(lambdas) > 0L)

  # Unnamed list of GridFloat objects uses embedded GridFloat names
  out_dir2 <- tempfile("maxent_run_gf_unnamed_")
  on.exit(unlink(out_dir2, recursive = TRUE), add = TRUE)
  capture.output(
    res2 <- maxent_run(
      species = "Synth_sp",
      env_grids = list(dat$g1, dat$g2),
      occ_df = dat$occ_df,
      output_dir = out_dir2,
      n_background = 80L,
      types = c("linear", "quadratic"),
      max_iter = 100L,
      seed = 42L,
      response_curves = FALSE,
      pictures = FALSE
    )
  )
  expect_equal(res2$evaluation$auc, res$evaluation$auc, tolerance = 1e-6)
  expect_false(file.exists(file.path(out_dir2, "Synth_sp.png")))
})

test_that("maxent_run works directly on pure-Rust MaxentRaster and .asc/.tif paths without terra", {
  dat <- .make_synthetic_landscape()
  tmp_ras_dir <- tempfile("maxent_run_ras_")
  dir.create(tmp_ras_dir, recursive = TRUE)
  on.exit(unlink(tmp_ras_dir, recursive = TRUE), add = TRUE)

  asc1 <- file.path(tmp_ras_dir, "bio1.asc")
  asc2 <- file.path(tmp_ras_dir, "bio12.asc")
  maxent_write_asc(dat$g1, asc1)
  maxent_write_asc(dat$g2, asc2)

  # (c) Character vector of .asc raster paths (zero terra / GDAL)
  out_asc <- tempfile("maxent_run_asc_out_")
  on.exit(unlink(out_asc, recursive = TRUE), add = TRUE)
  capture.output(
    res_asc <- maxent_run(
      species = "Synth_sp",
      env_grids = c(asc1, asc2),
      occ_df = dat$occ_df,
      output_dir = out_asc,
      n_background = 80L,
      types = c("linear", "quadratic"),
      max_iter = 100L,
      seed = 42L,
      response_curves = FALSE,
      pictures = FALSE
    )
  )
  expect_equal(sort(res_asc$contributions$name), c("bio1", "bio12"))
  expect_true(res_asc$evaluation$auc > 0.5)

  # (b) Multi-layer MaxentRaster opened via terrio (zero terra / GDAL)
  mr <- maxent_rast(c(asc1, asc2))
  out_mr <- tempfile("maxent_run_mr_out_")
  on.exit(unlink(out_mr, recursive = TRUE), add = TRUE)
  capture.output(
    res_mr <- maxent_run(
      species = "Synth_sp",
      env_grids = mr,
      occ_df = dat$occ_df,
      output_dir = out_mr,
      n_background = 80L,
      types = c("linear", "quadratic"),
      max_iter = 100L,
      seed = 42L,
      response_curves = FALSE,
      pictures = FALSE
    )
  )
  expect_equal(res_mr$evaluation$auc, res_asc$evaluation$auc, tolerance = 1e-6)

  # Also test .tif file paths written via pure-Rust maxent_write_rast()
  tif_stack <- file.path(tmp_ras_dir, "env_stack.tif")
  maxent_write_rast(mr, tif_stack)
  out_tif <- tempfile("maxent_run_tif_out_")
  on.exit(unlink(out_tif, recursive = TRUE), add = TRUE)
  capture.output(
    res_tif <- maxent_run(
      species = "Synth_sp",
      env_grids = tif_stack,
      occ_df = dat$occ_df,
      output_dir = out_tif,
      n_background = 80L,
      types = c("linear", "quadratic"),
      max_iter = 100L,
      seed = 42L,
      response_curves = FALSE,
      pictures = FALSE
    )
  )
  expect_equal(res_tif$evaluation$auc, res_asc$evaluation$auc, tolerance = 1e-5)
})

test_that("maxent_run accepts terra::SpatRaster directly", {
  skip_if_no_terra()
  dat <- .make_synthetic_landscape()
  r1 <- maxent_grid_to_terra(dat$g1)
  r2 <- maxent_grid_to_terra(dat$g2)
  sr <- c(r1, r2)
  names(sr) <- c("bio1", "bio12")

  out_sr <- tempfile("maxent_run_sr_out_")
  on.exit(unlink(out_sr, recursive = TRUE), add = TRUE)
  capture.output(
    res_sr <- maxent_run(
      species = "Synth_sp",
      env_grids = sr,
      occ_df = dat$occ_df,
      output_dir = out_sr,
      n_background = 80L,
      types = c("linear", "quadratic"),
      max_iter = 100L,
      seed = 42L,
      response_curves = FALSE,
      pictures = FALSE
    )
  )
  expect_equal(sort(res_sr$contributions$name), c("bio1", "bio12"))
  expect_true(res_sr$evaluation$auc > 0.5)
})
