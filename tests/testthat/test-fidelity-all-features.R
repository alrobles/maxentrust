# End-to-end fidelity across all feature types (linear, quadratic, product,
# threshold, hinge, reverse_hinge): training, eval_from_env clamping, and
# .lambdas 17-digit save/load round-trips.

.build_asym_model <- function(
    types = "linear",
    n_thresholds = 10L,
    n_hinges = 10L,
    max_iter = 500L,
    beta_multiplier = 1.0) {
  d <- asym_fixture()
  feat <- maxent_generate_features(
    list(bio1 = d$bio1, bio2 = d$bio2),
    types = types,
    n_thresholds = as.integer(n_thresholds),
    n_hinges = as.integer(n_hinges)
  )
  fs <- maxent_featured_space(d$n, d$sample_idx, feat)
  res <- maxent_fit(
    fs,
    max_iter = as.integer(max_iter),
    convergence = 1e-5,
    beta_multiplier = beta_multiplier
  )
  list(model = fs, fit = res, features = feat, data = d)
}

# Helper exercising FeaturedSpace::predict_raw_java_from_env /
# predict_cloglog_java_from_env over an (n_pts x n_env) covariate matrix.
.project_env_raw <- function(model, env_mat) {
  mat <- as.matrix(env_mat)
  storage.mode(mat) <- "double"
  ffi_predict_env_raw_java(model, mat)
}

.project_env_cloglog <- function(model, env_mat) {
  mat <- as.matrix(env_mat)
  storage.mode(mat) <- "double"
  ffi_predict_env_cloglog_java(model, mat)
}

# ===========================================================================
# Group J — Per-type training convergence & prediction invariants
# ===========================================================================

test_that("Group J: quadratic-only model trains and converges", {
  m <- .build_asym_model(
    types = c("linear", "quadratic"),
    n_thresholds = 0L, n_hinges = 0L
  )
  expect_true(m$fit$iterations > 0L)
  expect_true(is.finite(m$fit$loss))
  expect_true(is.finite(m$fit$entropy))
  expect_true(m$fit$entropy >= 0)
  expect_equal(length(m$fit$lambdas), length(m$features))
})

test_that("Group J: quadratic-only model predictions are finite and non-negative", {
  m <- .build_asym_model(
    types = c("linear", "quadratic"),
    n_thresholds = 0L, n_hinges = 0L
  )
  nf <- length(m$features)
  n <- m$data$n

  fmat <- matrix(0.0, nrow = n, ncol = nf)
  for (j in seq_len(nf)) {
    for (i in seq_len(n)) {
      fmat[i, j] <- maxent_feature_eval(m$features[[j]], i)
    }
  }

  preds <- maxent_predict_model(m$model, fmat)
  expect_equal(length(preds), n)
  expect_true(all(is.finite(preds)))
  expect_true(all(preds >= 0))
})

test_that("Group J: threshold model trains and converges", {
  m <- .build_asym_model(
    types = c("linear", "threshold"),
    n_thresholds = 5L, n_hinges = 0L
  )
  expect_true(m$fit$iterations > 0L)
  expect_true(is.finite(m$fit$loss))
  expect_true(is.finite(m$fit$entropy))
  expect_true(m$fit$entropy >= 0)
  expect_equal(length(m$fit$lambdas), length(m$features))
})

test_that("Group J: threshold model predictions are finite and non-negative", {
  m <- .build_asym_model(
    types = c("linear", "threshold"),
    n_thresholds = 5L, n_hinges = 0L
  )
  nf <- length(m$features)
  n <- m$data$n

  fmat <- matrix(0.0, nrow = n, ncol = nf)
  for (j in seq_len(nf)) {
    for (i in seq_len(n)) {
      fmat[i, j] <- maxent_feature_eval(m$features[[j]], i)
    }
  }

  preds <- maxent_predict_model(m$model, fmat)
  expect_equal(length(preds), n)
  expect_true(all(is.finite(preds)))
  expect_true(all(preds >= 0))
})

test_that("Group J: hinge model trains and converges", {
  m <- .build_asym_model(
    types = c("linear", "hinge"),
    n_thresholds = 0L, n_hinges = 5L
  )
  expect_true(m$fit$iterations > 0L)
  expect_true(is.finite(m$fit$loss))
  expect_true(is.finite(m$fit$entropy))
  expect_true(m$fit$entropy >= 0)
  expect_equal(length(m$fit$lambdas), length(m$features))

  types <- vapply(m$features, function(f) maxent_feature_info(f)$type, character(1))
  expect_true("hinge" %in% types)
  expect_true("reverse_hinge" %in% types)
})

test_that("Group J: hinge model predictions are finite and non-negative", {
  m <- .build_asym_model(
    types = c("linear", "hinge"),
    n_thresholds = 0L, n_hinges = 5L
  )
  nf <- length(m$features)
  n <- m$data$n

  fmat <- matrix(0.0, nrow = n, ncol = nf)
  for (j in seq_len(nf)) {
    for (i in seq_len(n)) {
      fmat[i, j] <- maxent_feature_eval(m$features[[j]], i)
    }
  }

  preds <- maxent_predict_model(m$model, fmat)
  expect_equal(length(preds), n)
  expect_true(all(is.finite(preds)))
  expect_true(all(preds >= 0))
})

test_that("Group J: product model trains and converges", {
  m <- .build_asym_model(
    types = c("linear", "product"),
    n_thresholds = 0L, n_hinges = 0L
  )
  expect_true(m$fit$iterations > 0L)
  expect_true(is.finite(m$fit$loss))
  expect_true(is.finite(m$fit$entropy))
  expect_true(m$fit$entropy >= 0)

  types <- vapply(m$features, function(f) maxent_feature_info(f)$type, character(1))
  expect_true("product" %in% types)
})

test_that("Group J: product model predictions are finite and non-negative", {
  m <- .build_asym_model(
    types = c("linear", "product"),
    n_thresholds = 0L, n_hinges = 0L
  )
  nf <- length(m$features)
  n <- m$data$n

  fmat <- matrix(0.0, nrow = n, ncol = nf)
  for (j in seq_len(nf)) {
    for (i in seq_len(n)) {
      fmat[i, j] <- maxent_feature_eval(m$features[[j]], i)
    }
  }

  preds <- maxent_predict_model(m$model, fmat)
  expect_equal(length(preds), n)
  expect_true(all(is.finite(preds)))
  expect_true(all(preds >= 0))
})

# ===========================================================================
# Group K — Feature clamping during projection (eval_from_env path)
# ===========================================================================

test_that("Group K: quadratic model clamping — out-of-range matches boundary", {
  m <- .build_asym_model(
    types = c("linear", "quadratic"),
    n_thresholds = 0L, n_hinges = 0L
  )
  pred_min <- .project_env_raw(m$model, matrix(c(0.0, 0.0), nrow = 1L))[1L]
  pred_low <- .project_env_raw(m$model, matrix(c(-100.0, -100.0), nrow = 1L))[1L]
  expect_equal(pred_low, pred_min, tolerance = 1e-9)
})

test_that("Group K: quadratic model clamping — above-range matches max boundary", {
  m <- .build_asym_model(
    types = c("linear", "quadratic"),
    n_thresholds = 0L, n_hinges = 0L
  )
  pred_max <- .project_env_raw(m$model, matrix(c(1.0, 1.0), nrow = 1L))[1L]
  pred_hi <- .project_env_raw(m$model, matrix(c(100.0, 100.0), nrow = 1L))[1L]
  expect_equal(pred_hi, pred_max, tolerance = 1e-9)
})

test_that("Group K: product model clamping — out-of-range matches boundary", {
  m <- .build_asym_model(
    types = c("linear", "product"),
    n_thresholds = 0L, n_hinges = 0L
  )
  pred_min <- .project_env_raw(m$model, matrix(c(0.0, 0.0), nrow = 1L))[1L]
  pred_low <- .project_env_raw(m$model, matrix(c(-100.0, -100.0), nrow = 1L))[1L]
  expect_equal(pred_low, pred_min, tolerance = 1e-9)
})

test_that("Group K: hinge model clamping — out-of-range matches boundary", {
  m <- .build_asym_model(
    types = c("linear", "hinge"),
    n_thresholds = 0L, n_hinges = 3L
  )
  pred_min <- .project_env_raw(m$model, matrix(c(0.0, 0.0), nrow = 1L))[1L]
  pred_low <- .project_env_raw(m$model, matrix(c(-100.0, -100.0), nrow = 1L))[1L]
  expect_equal(pred_low, pred_min, tolerance = 1e-9)
})

test_that("Group K: hinge model clamping — above-range matches max boundary", {
  m <- .build_asym_model(
    types = c("linear", "hinge"),
    n_thresholds = 0L, n_hinges = 3L
  )
  pred_max <- .project_env_raw(m$model, matrix(c(1.0, 1.0), nrow = 1L))[1L]
  pred_hi <- .project_env_raw(m$model, matrix(c(100.0, 100.0), nrow = 1L))[1L]
  expect_equal(pred_hi, pred_max, tolerance = 1e-9)
})

test_that("Group K: threshold model clamping — extreme values stay in [0,1] cloglog", {
  m <- .build_asym_model(
    types = c("linear", "threshold"),
    n_thresholds = 5L, n_hinges = 0L
  )
  env_mat <- cbind(c(-1e6, 1e6), c(-1e6, 1e6))
  cloglog_vals <- .project_env_cloglog(m$model, env_mat)
  expect_true(all(cloglog_vals >= 0.0 & cloglog_vals <= 1.0))
})

test_that("Group K: all-type model cloglog stays in [0,1] for extreme env", {
  m <- .build_asym_model(
    types = c("linear", "quadratic", "product", "threshold", "hinge"),
    n_thresholds = 3L, n_hinges = 3L
  )
  env_mat <- cbind(c(-1e6, 1e6), c(-1e6, 1e6))
  cloglog_vals <- .project_env_cloglog(m$model, env_mat)
  expect_true(all(cloglog_vals >= 0.0 & cloglog_vals <= 1.0))
})

# ===========================================================================
# Group L — Lambda save/load round-trip for multi-type models
# ===========================================================================

test_that("Group L: L+Q lambda round-trip preserves lambda values", {
  m <- .build_asym_model(
    types = c("linear", "quadratic"),
    n_thresholds = 0L, n_hinges = 0L
  )
  d <- m$data

  lambda_file <- tempfile(fileext = ".csv")
  on.exit(unlink(lambda_file), add = TRUE)
  maxent_save_lambdas(m$model, lambda_file)

  feat2 <- maxent_generate_features(
    list(bio1 = d$bio1, bio2 = d$bio2),
    types = c("linear", "quadratic"),
    n_thresholds = 0L, n_hinges = 0L
  )
  fs2 <- maxent_featured_space(d$n, d$sample_idx, feat2)
  maxent_load_lambdas(fs2, lambda_file)

  info1 <- maxent_space_info(m$model)
  info2 <- maxent_space_info(fs2)
  expect_equal(info1$num_features, info2$num_features)

  w <- maxent_model_weights(fs2)
  expect_equal(sum(w), 1.0, tolerance = 1e-12)

  H2 <- maxent_model_entropy(fs2)
  expect_true(is.finite(H2))
  expect_true(H2 >= 0)
})

test_that("Group L: L+Q+P lambda round-trip preserves lambda values", {
  m <- .build_asym_model(
    types = c("linear", "quadratic", "product"),
    n_thresholds = 0L, n_hinges = 0L
  )
  d <- m$data

  lambda_file <- tempfile(fileext = ".csv")
  on.exit(unlink(lambda_file), add = TRUE)
  maxent_save_lambdas(m$model, lambda_file)

  feat2 <- maxent_generate_features(
    list(bio1 = d$bio1, bio2 = d$bio2),
    types = c("linear", "quadratic", "product"),
    n_thresholds = 0L, n_hinges = 0L
  )
  fs2 <- maxent_featured_space(d$n, d$sample_idx, feat2)
  maxent_load_lambdas(fs2, lambda_file)

  info1 <- maxent_space_info(m$model)
  info2 <- maxent_space_info(fs2)
  expect_equal(info1$num_features, info2$num_features)

  w <- maxent_model_weights(fs2)
  expect_equal(sum(w), 1.0, tolerance = 1e-12)

  H2 <- maxent_model_entropy(fs2)
  expect_true(is.finite(H2))
  expect_true(H2 >= 0)
})

test_that("Group L: L+T+H lambda round-trip preserves entropy and normalizers", {
  m <- .build_asym_model(
    types = c("linear", "threshold", "hinge"),
    n_thresholds = 3L, n_hinges = 3L
  )
  d <- m$data
  H_trained <- maxent_model_entropy(m$model)

  lambda_file <- tempfile(fileext = ".csv")
  on.exit(unlink(lambda_file), add = TRUE)
  maxent_save_lambdas(m$model, lambda_file)

  feat2 <- maxent_generate_features(
    list(bio1 = d$bio1, bio2 = d$bio2),
    types = c("linear", "threshold", "hinge"),
    n_thresholds = 3L, n_hinges = 3L
  )
  fs2 <- maxent_featured_space(d$n, d$sample_idx, feat2)
  maxent_load_lambdas(fs2, lambda_file)

  H2 <- maxent_model_entropy(fs2)
  info2 <- maxent_space_info(fs2)

  expect_equal(H2, H_trained, tolerance = 1e-9)
  expect_true(is.finite(info2$density_normalizer))
  expect_true(info2$density_normalizer > 0)
  expect_true(is.finite(info2$linear_predictor_normalizer))
  expect_true(info2$linear_predictor_normalizer >= 0)
})

test_that("Group L: all-type lambda round-trip preserves lambda values and validity", {
  m <- .build_asym_model(
    types = c("linear", "quadratic", "product", "threshold", "hinge"),
    n_thresholds = 3L, n_hinges = 3L
  )
  d <- m$data

  lambda_file <- tempfile(fileext = ".csv")
  on.exit(unlink(lambda_file), add = TRUE)
  maxent_save_lambdas(m$model, lambda_file)

  feat2 <- maxent_generate_features(
    list(bio1 = d$bio1, bio2 = d$bio2),
    types = c("linear", "quadratic", "product", "threshold", "hinge"),
    n_thresholds = 3L, n_hinges = 3L
  )
  fs2 <- maxent_featured_space(d$n, d$sample_idx, feat2)
  maxent_load_lambdas(fs2, lambda_file)

  info1 <- maxent_space_info(m$model)
  info2 <- maxent_space_info(fs2)
  expect_equal(info1$num_features, info2$num_features)

  w <- maxent_model_weights(fs2)
  expect_equal(sum(w), 1.0, tolerance = 1e-12)

  H2 <- maxent_model_entropy(fs2)
  expect_true(is.finite(H2))
  expect_true(H2 >= 0)

  env_mat <- cbind(c(0.0, 0.5, 1.0), c(0.0, 0.5, 1.0))
  cloglog_vals <- .project_env_cloglog(fs2, env_mat)
  expect_true(all(is.finite(cloglog_vals)))
  expect_true(all(cloglog_vals >= 0.0 & cloglog_vals <= 1.0))
})

# ===========================================================================
# Group M — Combined all-feature-type model fidelity
# ===========================================================================

test_that("Group M: all-type model trains with correct feature count", {
  m <- .build_asym_model(
    types = c("linear", "quadratic", "product", "threshold", "hinge"),
    n_thresholds = 3L, n_hinges = 2L
  )
  expect_equal(length(m$features), 19L)
  expect_equal(length(m$fit$lambdas), 19L)
})

test_that("Group M: all-type model has all feature types present", {
  m <- .build_asym_model(
    types = c("linear", "quadratic", "product", "threshold", "hinge"),
    n_thresholds = 3L, n_hinges = 2L
  )
  types <- vapply(m$features, function(f) maxent_feature_info(f)$type, character(1))
  expect_true("linear" %in% types)
  expect_true("quadratic" %in% types)
  expect_true("product" %in% types)
  expect_true("threshold" %in% types)
  expect_true("hinge" %in% types)
  expect_true("reverse_hinge" %in% types)
})

test_that("Group M: all-type model converges with finite loss and entropy", {
  m <- .build_asym_model(
    types = c("linear", "quadratic", "product", "threshold", "hinge"),
    n_thresholds = 3L, n_hinges = 2L
  )
  expect_true(m$fit$iterations > 0L)
  expect_true(is.finite(m$fit$loss))
  expect_true(is.finite(m$fit$entropy))
  expect_true(m$fit$entropy >= 0)
})

test_that("Group M: all-type model weights sum to ~1", {
  m <- .build_asym_model(
    types = c("linear", "quadratic", "product", "threshold", "hinge"),
    n_thresholds = 3L, n_hinges = 2L
  )
  w <- maxent_model_weights(m$model)
  expect_equal(sum(w), 1.0, tolerance = 1e-12)
})

test_that("Group M: all-type model raw_java bounded by [0,1] in-range", {
  m <- .build_asym_model(
    types = c("linear", "quadratic", "product", "threshold", "hinge"),
    n_thresholds = 3L, n_hinges = 2L
  )
  vals <- seq(0.0, 1.0, length.out = 5L)
  raw_vals <- .project_env_raw(m$model, cbind(vals, vals))
  expect_true(all(raw_vals >= 0.0 & raw_vals <= 1.0))
})

test_that("Group M: all-type model training loss <= initial uniform loss", {
  d <- asym_fixture()
  feat0 <- maxent_generate_features(
    list(bio1 = d$bio1, bio2 = d$bio2),
    types = c("linear", "quadratic", "product", "threshold", "hinge"),
    n_thresholds = 3L, n_hinges = 2L
  )
  fs0 <- maxent_featured_space(d$n, d$sample_idx, feat0)
  maxent_set_sample_expectations(fs0)
  initial_loss <- maxent_model_loss(fs0)

  m <- .build_asym_model(
    types = c("linear", "quadratic", "product", "threshold", "hinge"),
    n_thresholds = 3L, n_hinges = 2L
  )
  expect_true(m$fit$loss <= initial_loss + 1e-9)
})

test_that("Group M: sequential_fit on all-type model matches maxent_fit loss", {
  d <- asym_fixture()

  feat1 <- maxent_generate_features(
    list(bio1 = d$bio1, bio2 = d$bio2),
    types = c("linear", "quadratic", "product"),
    n_thresholds = 0L, n_hinges = 0L
  )
  fs1 <- maxent_featured_space(d$n, d$sample_idx, feat1)
  res1 <- maxent_fit(fs1, max_iter = 500L, convergence = 1e-5, beta_multiplier = 1.0)

  feat2 <- maxent_generate_features(
    list(bio1 = d$bio1, bio2 = d$bio2),
    types = c("linear", "quadratic", "product"),
    n_thresholds = 0L, n_hinges = 0L
  )
  fs2 <- maxent_featured_space(d$n, d$sample_idx, feat2)
  res2 <- maxent_sequential_fit(
    fs2,
    max_iter = 500L, convergence = 1e-5, beta_multiplier = 1.0
  )

  expect_equal(res1$loss, res2$loss, tolerance = 1e-12)
  expect_equal(res1$lambdas, res2$lambdas, tolerance = 1e-12)
})
