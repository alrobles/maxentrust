build_asym_fixture <- function() {
  nrows <- 10L
  ncols <- 10L
  n <- nrows * ncols
  bio1_raw <- numeric(n)
  bio2_raw <- numeric(n)
  for (r in 0:(nrows - 1L)) {
    for (cc in 0:(ncols - 1L)) {
      idx <- r * ncols + cc + 1L
      bio1_raw[idx] <- 10 + cc + 2 * r
      bio2_raw[idx] <- 100 + 50 * cc + 10 * r
    }
  }
  prescale <- function(v) (v - min(v)) / (max(v) - min(v))
  sample_idx <- as.integer(c(
    6L * ncols + 8L,
    7L * ncols + 7L, 7L * ncols + 8L, 7L * ncols + 9L,
    8L * ncols + 7L, 8L * ncols + 8L, 8L * ncols + 9L,
    9L * ncols + 7L, 9L * ncols + 8L, 9L * ncols + 9L
  ))
  list(
    env_list = list(bio1 = prescale(bio1_raw), bio2 = prescale(bio2_raw)),
    n_pts = n,
    sample_idx = sample_idx
  )
}

.predict_env_raw <- function(fs_ptr, mat) {
  m <- as.matrix(mat)
  storage.mode(m) <- "double"
  ffi_predict_env_raw_java(fs_ptr, m)
}

test_that("Phillips & Dudik (2008) java reg_schedule matches Java 3.4.4 LQ and LQP at beta_multiplier = 1", {
  skip_if_not_installed("maxentrust")

  # Verify beta_multiplier = 1 with reg_schedule = "java"
  # produces the exact same trajectory as uniform beta_multiplier = 0.8 (LQ, m=10) and 1.6 (LQP, m=10).
  fx <- build_asym_fixture()

  for (spec in list(
    list(types = c("linear", "quadratic"), equiv_beta = 0.8),
    list(types = c("linear", "quadratic", "product"), equiv_beta = 1.6)
  )) {
    feats_j <- maxent_generate_features(fx$env_list, types = spec$types, n_thresholds = 0L, n_hinges = 0L)
    fs_j <- maxent_featured_space(fx$n_pts, fx$sample_idx, feats_j)
    r_j <- maxent_sequential_fit(fs_j, max_iter = 40L, beta_multiplier = 1.0,
                                 disable_convergence_test = TRUE, reg_schedule = "java")

    feats_u <- maxent_generate_features(fx$env_list, types = spec$types, n_thresholds = 0L, n_hinges = 0L)
    fs_u <- maxent_featured_space(fx$n_pts, fx$sample_idx, feats_u)
    r_u <- maxent_sequential_fit(fs_u, max_iter = 40L, beta_multiplier = spec$equiv_beta,
                                 disable_convergence_test = TRUE, reg_schedule = "uniform")

    expect_equal(r_j$loss, r_u$loss, tolerance = 1e-12)
    expect_equal(r_j$lambdas, r_u$lambdas, tolerance = 1e-12)
    expect_gte(r_j$gain, 0.0)
  }
})

test_that("types = 'auto' and 'auto_3.3' follow Classic Java sample-size thresholds", {
  skip_if_not_installed("maxentrust")

  set.seed(11)
  n <- 120L
  env <- list(a = rnorm(n), b = rnorm(n))

  f_l <- maxent_generate_features(env, types = "auto", n_samples = 7L, n_hinges = 2L, n_thresholds = 2L)
  expect_setequal(unique(vapply(f_l, function(f) maxent_feature_info(f)$type, "")), "linear")

  f_lq <- maxent_generate_features(env, types = "auto", n_samples = 12L, n_hinges = 2L, n_thresholds = 2L)
  expect_setequal(unique(vapply(f_lq, function(f) maxent_feature_info(f)$type, "")), c("linear", "quadratic"))

  f_lqh <- maxent_generate_features(env, types = "auto", n_samples = 30L, n_hinges = 2L, n_thresholds = 2L)
  expect_setequal(
    unique(vapply(f_lqh, function(f) maxent_feature_info(f)$type, "")),
    c("linear", "quadratic", "hinge", "reverse_hinge")
  )

  f_lqph <- maxent_generate_features(env, types = "auto", n_samples = 90L, n_hinges = 2L, n_thresholds = 2L)
  expect_setequal(
    unique(vapply(f_lqph, function(f) maxent_feature_info(f)$type, "")),
    c("linear", "quadratic", "product", "hinge", "reverse_hinge")
  )

  f_lqpth <- maxent_generate_features(env, types = "auto_3.3", n_samples = 90L, n_hinges = 2L, n_thresholds = 2L)
  expect_true("threshold" %in% unique(vapply(f_lqpth, function(f) maxent_feature_info(f)$type, "")))
})

test_that("java_compat post-op QuadraticJava/ProductJava and Java .lambdas I/O round-trip", {
  skip_if_not_installed("maxentrust")

  set.seed(19)
  n <- 100L
  env <- list(temp = seq(-10, 30, length.out = n), precip = seq(100, 900, length.out = n))
  idx <- 70:99L

  feats <- maxent_generate_features(
    env,
    types = c("linear", "quadratic", "product", "threshold", "hinge"),
    categorical = NULL,
    java_compat = TRUE
  )
  # Default java_compat n_hinges = 49
  hinge_cnt <- sum(vapply(feats, function(f) maxent_feature_info(f)$type == "hinge", logical(1)))
  expect_equal(hinge_cnt, 2L * 49L)

  fs <- maxent_featured_space(n, idx, feats)
  fit <- maxent_fit(fs, max_iter = 60L, reg_schedule = "java")
  expect_gt(fit$gain, 0.0)

  # MXRS serialization preserves QuadraticJava / ProductJava predictions
  raw_bytes <- maxent_serialize_model(fs)
  fs_unser <- maxent_unserialize_model(raw_bytes)
  mat <- cbind(env$temp, env$precip)
  expect_equal(.predict_env_raw(fs_unser, mat), .predict_env_raw(fs, mat), tolerance = 1e-12)

  # Java .lambdas export uses 'var, `var, (thr<var), var^2, v1*v2 and reloads identically
  lam_file <- tempfile(fileext = ".lambdas")
  on.exit(unlink(lam_file), add = TRUE)
  maxent_save_lambdas(fs, lam_file, format = "java")
  lines <- readLines(lam_file)
  expect_true(any(grepl("^temp\\^2,", lines)))
  expect_true(any(grepl("^temp\\*precip,", lines)))
  expect_true(any(grepl("^'temp,", lines)))
  expect_true(any(grepl("^`temp,", lines)))
  expect_true(any(grepl("^\\(.*<temp\\),", lines)))

  feats2 <- maxent_generate_features(
    env,
    types = c("linear", "quadratic", "product", "threshold", "hinge"),
    java_compat = TRUE
  )
  fs2 <- maxent_featured_space(n, idx, feats2)
  maxent_load_lambdas(fs2, lam_file)
  expect_equal(.predict_env_raw(fs2, mat), .predict_env_raw(fs, mat), tolerance = 1e-12)
})

test_that("maxent_jackknife reports positive training gain and ranks informative > noise", {
  skip_if_not_installed("maxentrust")

  set.seed(123)
  n <- 150L
  env <- list(
    signal = seq(0, 1, length.out = n),
    noise = rnorm(n)
  )
  idx <- 120:149L
  jk <- maxent_jackknife(env, idx, num_points = n, types = "linear", max_iter = 100L)
  expect_true(all(jk$gain_only >= 0.0))
  expect_gt(jk$gain_only[jk$variable == "signal"], jk$gain_only[jk$variable == "noise"])
  expect_lte(jk$gain_without[jk$variable == "signal"], jk$gain_full[1] + 1e-8)
})

test_that("compute_response_curve holds categorical variables at modal category", {
  skip_if_not_installed("maxentrust")

  dim <- maxent_dimension(nrows = 6L, ncols = 6L, xll = 0, yll = 0, cellsize = 1)
  g_num <- maxent_grid(dim, "bio1")
  g_cat <- maxent_grid(dim, "soil")
  vals_num <- seq(0, 1, length.out = 36L)
  # Mode of soil is 2 (24 occurrences of 2, 12 occurrences of 1) -> mean ~ 1.67 (not a valid category!)
  vals_cat <- c(rep(1, 12L), rep(2, 24L))
  for (i in seq_len(36L)) {
    r <- (i - 1L) %/% 6L
    cc <- (i - 1L) %% 6L
    grid_set_value(g_num, r, cc, vals_num[i])
    grid_set_value(g_cat, r, cc, vals_cat[i])
  }
  idx <- 24:35L
  feats <- maxent_generate_features(list(bio1 = vals_num, soil = vals_cat),
                                    types = "linear", categorical = "soil")
  fs <- maxent_featured_space(36L, idx, feats)
  maxent_fit(fs, max_iter = 100L)

  rc <- compute_response_curve(fs, list(g_num, g_cat), c("bio1", "soil"), var_index = 0L, n_steps = 10L)
  # With modal soil = 2 held constant, predictions equal explicit fixed_values = c(0, 2)
  rc_fixed <- compute_response_curve_fixed(fs, c(0, 2), c("bio1", "soil"),
                                           var_index = 0L, var_min = 0, var_max = 1, n_steps = 10L)
  expect_equal(rc$predictions, rc_fixed$predictions, tolerance = 1e-12)
})
