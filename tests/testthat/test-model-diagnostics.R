test_that("Percent contribution returns correct structure", {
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
    n_thresholds = 0,
    n_hinges = 0
  )

  model <- maxent_featured_space(9, c(6L, 7L, 8L), features)
  maxent_fit(model, max_iter = 100, convergence = 0.001, beta_multiplier = 1.0)

  contrib <- maxent_percent_contribution(model, c("env0", "env1"))
  contrib_low <- compute_percent_contribution(model, c("env0", "env1"))

  expect_true(is.data.frame(contrib))
  expect_identical(names(contrib), c("name", "contribution"))
  expect_equal(nrow(contrib), 2L)
  expect_equal(sum(contrib$contribution), 100.0, tolerance = 1e-6)
  expect_equal(contrib, contrib_low)
})

test_that("Percent contribution handles prefix-colliding names (bio1/bio12)", {
  vals1 <- seq(0, 1, length.out = 9)
  vals12 <- seq(1, 0, length.out = 9)

  env_data <- list(bio1 = vals1, bio12 = vals12)
  features <- maxent_generate_features(
    env_data,
    types = "linear",
    n_thresholds = 0,
    n_hinges = 0
  )

  model <- maxent_featured_space(9, c(6L, 7L, 8L), features)
  maxent_fit(model, max_iter = 100, convergence = 0.001, beta_multiplier = 1.0)

  contrib <- maxent_percent_contribution(model, c("bio1", "bio12"))

  expect_equal(nrow(contrib), 2L)
  expect_equal(sum(contrib$contribution), 100.0, tolerance = 1e-6)
  expect_true(contrib$contribution[contrib$name == "bio12"] > 0)
})

test_that("Percent contribution splits product lambdas 50/50 and handles zero total", {
  vals1 <- c(0.0, 0.25, 0.5, 0.75, 1.0, 0.2, 0.8, 0.9, 1.0)
  vals2 <- c(1.0, 0.75, 0.5, 0.25, 0.0, 0.1, 0.8, 0.9, 1.0)

  features <- maxent_generate_features(
    list(bio1 = vals1, bio2 = vals2),
    types = c("linear", "product"),
    n_thresholds = 0,
    n_hinges = 0
  )
  model <- maxent_featured_space(9, c(6L, 7L, 8L), features)

  # Before fitting, all lambdas are 0 -> contributions are 0 (no NaN)
  zero_df <- maxent_percent_contribution(model, c("bio1", "bio2"))
  expect_equal(zero_df$contribution, c(0.0, 0.0))

  maxent_fit(model, max_iter = 100, convergence = 1e-5, beta_multiplier = 0.2)
  feat_names <- vapply(features, function(f) maxent_feature_info(f)$name, character(1))
  abs_lam <- abs(vapply(features, function(f) maxent_feature_info(f)$lambda, numeric(1)))
  expected_bio1 <- abs_lam[feat_names == "bio1_linear"] +
    0.5 * abs_lam[feat_names == "bio1_x_bio2"]
  expected_bio2 <- abs_lam[feat_names == "bio2_linear"] +
    0.5 * abs_lam[feat_names == "bio1_x_bio2"]
  tot <- expected_bio1 + expected_bio2

  contrib_lam <- maxent_percent_contribution(model, c("bio1", "bio2"), method = "lambda")
  expect_equal(
    contrib_lam$contribution,
    unname(100.0 * c(expected_bio1, expected_bio2) / tot),
    tolerance = 1e-12
  )
  contrib_java <- maxent_percent_contribution(model, c("bio1", "bio2"), method = "java")
  expect_equal(sum(contrib_java$contribution), 100.0, tolerance = 1e-12)
})

test_that("Permutation importance ranks informative variables, is reproducible, and supports MaxentRaster", {
  dim <- maxent_dimension(nrows = 8, ncols = 8, xll = 0, yll = 0, cellsize = 1)
  g0 <- maxent_grid(dim, "env0")
  g1 <- maxent_grid(dim, "env1")
  g2 <- maxent_grid(dim, "env2")
  g3 <- maxent_grid(dim, "flat")

  vals0 <- numeric(64)
  vals1 <- numeric(64)
  vals2 <- numeric(64)
  vals3 <- rep(0.5, 64)
  sample_idx <- integer(0)
  pres_r <- integer(0)
  pres_c <- integer(0)
  abs_r <- integer(0)
  abs_c <- integer(0)

  for (r in 0:7) {
    for (cc in 0:7) {
      v0 <- r / 7.0
      v1 <- cc / 7.0
      v2 <- ((r * 3L + cc * 5L) %% 8L) / 7.0
      grid_set_value(g0, r, cc, v0)
      grid_set_value(g1, r, cc, v1)
      grid_set_value(g2, r, cc, v2)
      grid_set_value(g3, r, cc, 0.5)
      flat0 <- r * 8L + cc
      vals0[flat0 + 1L] <- v0
      vals1[flat0 + 1L] <- v1
      vals2[flat0 + 1L] <- v2
      if (3.0 * v0 + 1.5 * v1 + 0.3 * v2 >= 3.1) {
        sample_idx <- c(sample_idx, flat0)
        pres_r <- c(pres_r, r)
        pres_c <- c(pres_c, cc)
      } else {
        abs_r <- c(abs_r, r)
        abs_c <- c(abs_c, cc)
      }
    }
  }

  features <- maxent_generate_features(
    list(env0 = vals0, env1 = vals1, env2 = vals2, flat = vals3),
    types = "linear",
    n_thresholds = 0,
    n_hinges = 0
  )
  model <- maxent_featured_space(64, sample_idx, features)
  maxent_fit(model, max_iter = 200, convergence = 1e-5, beta_multiplier = 0.25)

  var_names <- c("env0", "env1", "env2", "flat")
  imp1 <- maxent_permutation_importance(
    model, list(g0, g1, g2, g3), var_names,
    pres_r, pres_c, abs_r, abs_c,
    seed = 42L
  )
  imp2 <- compute_permutation_importance(
    model, list(g0, g1, g2, g3), var_names,
    pres_r, pres_c, abs_r, abs_c,
    seed = 42L
  )

  expect_true(is.data.frame(imp1))
  expect_identical(names(imp1), c("name", "permutation_importance"))
  expect_equal(imp1, imp2)
  expect_equal(sum(imp1$permutation_importance), 100.0, tolerance = 1e-8)
  expect_true(imp1$permutation_importance[1] > imp1$permutation_importance[3])
  expect_true(imp1$permutation_importance[2] > imp1$permutation_importance[3])
  expect_equal(imp1$permutation_importance[4], 0.0, tolerance = 1e-12)

  # MaxentRaster parity (in-memory and file-backed GeoTIFF)
  tif0 <- tempfile(fileext = ".tif")
  tif1 <- tempfile(fileext = ".tif")
  tif2 <- tempfile(fileext = ".tif")
  tif3 <- tempfile(fileext = ".tif")
  on.exit(unlink(c(tif0, tif1, tif2, tif3)), add = TRUE)
  maxent_write_rast(maxent_rast(g0, names = "env0"), tif0)
  maxent_write_rast(maxent_rast(g1, names = "env1"), tif1)
  maxent_write_rast(maxent_rast(g2, names = "env2"), tif2)
  maxent_write_rast(maxent_rast(g3, names = "flat"), tif3)
  rast_stack <- maxent_rast(c(tif0, tif1, tif2, tif3))

  imp_rast <- maxent_permutation_importance(
    model, rast_stack, var_names,
    pres_r, pres_c, abs_r, abs_c,
    seed = 42L
  )
  expect_equal(imp_rast, imp1, tolerance = 1e-6)

  # Validation errors
  expect_error(
    maxent_permutation_importance(
      model, list(), character(0), pres_r, pres_c, abs_r, abs_c
    ),
    "must not be empty"
  )
  expect_error(
    maxent_permutation_importance(
      model, list(g0, g1), c("env0"), pres_r, pres_c, abs_r, abs_c
    ),
    "size mismatch"
  )
  expect_error(
    maxent_permutation_importance(
      model, list(g0, g1, g2, g3), var_names, pres_r, pres_c[1:2], abs_r, abs_c
    ),
    "size mismatch"
  )
})

test_that("Response curve returns correct structure", {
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
    n_thresholds = 0,
    n_hinges = 0
  )

  model <- maxent_featured_space(9, c(6L, 7L, 8L), features)
  maxent_fit(model, max_iter = 100, convergence = 0.001, beta_multiplier = 1.0)

  curve <- maxent_response_curve(
    model, list(g0, g1), c("env0", "env1"),
    var_index = 0, n_steps = 20
  )

  expect_true(is.data.frame(curve))
  expect_identical(names(curve), c("value", "prediction"))
  expect_equal(nrow(curve), 20L)
  expect_equal(curve$value[1], 0.0, tolerance = 1e-12)
  expect_equal(curve$value[20], 1.0, tolerance = 1e-12)
  expect_true(all(curve$prediction >= 0))
  expect_true(all(curve$prediction <= 1))
})

test_that("Response curve works with multi-type features, fixed values, MaxentRaster, and deprecated parity", {
  dim <- maxent_dimension(nrows = 3, ncols = 3, xll = 0, yll = 0, cellsize = 1)
  g0 <- maxent_grid(dim, "env0")
  g1 <- maxent_grid(dim, "env1")
  idx <- 0L
  for (r in 0:2) {
    for (cc in 0:2) {
      grid_set_value(g0, r, cc, idx / 8.0)
      grid_set_value(g1, r, cc, 1.0 - idx / 8.0)
      idx <- idx + 1L
    }
  }

  vals0 <- vapply(0:8, function(i) i / 8.0, numeric(1))
  vals1 <- 1.0 - vals0

  env_data <- list(env0 = vals0, env1 = vals1)
  features <- maxent_generate_features(
    env_data,
    types = c("linear", "quadratic", "hinge"),
    n_thresholds = 0,
    n_hinges = 2
  )

  model <- maxent_featured_space(9, c(6L, 7L, 8L), features)
  maxent_fit(model, max_iter = 100, convergence = 0.001, beta_multiplier = 1.0)

  curve <- maxent_response_curve(
    model, list(g0, g1), c("env0", "env1"),
    var_index = 0, n_steps = 20
  )
  expect_true(is.data.frame(curve))
  expect_equal(nrow(curve), 20L)
  expect_true(all(curve$prediction >= 0))
  expect_true(all(curve$prediction <= 1))

  # Mean of env1 across all 9 cells is 0.5 -> fixed curve at c(0.5, 0.5) over [0, 1] matches marginal curve 1:1
  fixed_curve <- maxent_response_curve_fixed(
    model, c(0.5, 0.5), c("env0", "env1"),
    var_index = 0, var_min = 0.0, var_max = 1.0, n_steps = 20
  )
  expect_equal(curve$value, fixed_curve$value, tolerance = 1e-14)
  expect_equal(curve$prediction, fixed_curve$prediction, tolerance = 1e-14)

  # MaxentRaster parity (file-backed stack)
  tif0 <- tempfile(fileext = ".tif")
  tif1 <- tempfile(fileext = ".tif")
  on.exit(unlink(c(tif0, tif1)), add = TRUE)
  maxent_write_rast(maxent_rast(g0, names = "env0"), tif0)
  maxent_write_rast(maxent_rast(g1, names = "env1"), tif1)
  rast_stack <- maxent_rast(c(tif0, tif1))

  curve_rast <- maxent_response_curve(
    model, rast_stack, c("env0", "env1"),
    var_index = 0, n_steps = 20
  )
  expect_equal(curve_rast$value, curve$value, tolerance = 1e-6)
  expect_equal(curve_rast$prediction, curve$prediction, tolerance = 1e-6)

  # Low-level deprecated exports parity
  dep_curve <- compute_response_curve_deprecated(
    model, list(g0, g1), c("env0", "env1"),
    var_index = 0, n_steps = 15
  )
  dep_fixed <- compute_response_curve_fixed_deprecated(
    model, c(0.5, 0.5), c("env0", "env1"),
    var_index = 0, var_min = 0.0, var_max = 1.0, n_steps = 15
  )
  expect_equal(nrow(dep_curve), 15L)
  expect_equal(dep_curve, dep_fixed, tolerance = 1e-14)
  expect_true(all(dep_curve$prediction >= 0 & dep_curve$prediction <= 1))

  # Validation errors
  expect_error(
    maxent_response_curve(model, list(g0, g1), c("env0", "env1"), var_index = -1),
    "var_index out of range"
  )
  expect_error(
    maxent_response_curve(model, list(g0, g1), c("env0", "env1"), var_index = 2),
    "var_index out of range"
  )
  expect_error(
    maxent_response_curve(model, list(g0, g1), c("env0", "env1"), var_index = 0, n_steps = 1),
    "n_steps must be >= 2"
  )
  expect_error(
    maxent_response_curve_fixed(model, c(0.5), c("env0", "env1"), var_index = 0, var_min = 0, var_max = 1),
    "fixed_values size"
  )
})
