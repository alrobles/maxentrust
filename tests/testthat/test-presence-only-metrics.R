# Tests for v0.2-B presence-only calibration & discrimination metrics:
# - maxent_ipp_loglik  (Fithian & Hastie 2013 IPP occurrence-event log-likelihood)
# - maxent_partial_roc (Peterson et al. 2008 bootstrap Partial ROC)
# - maxent_tss         (Allouche et al. 2006 True Skill Statistic)

test_that("maxent_ipp_loglik matches analytical IPP formula, weights, and scale invariance", {
  # Uniform predictions yield zero test gain and mean_loglik == -log(W)
  unif <- maxent_ipp_loglik(c(0.25, 0.25, 0.25, 0.25), rep(0.25, 20))
  expect_equal(unif$n_presence, 4L)
  expect_equal(unif$n_background, 20L)
  expect_equal(unif$mean_loglik, -log(20), tolerance = 1e-12)
  expect_equal(unif$loglik, -4 * log(20), tolerance = 1e-12)
  expect_equal(unif$test_gain, 0.0, tolerance = 1e-12)

  # Exact analytical comparison with quadrature weights
  pres <- c(0.6, 1.2, 2.4, 1.8)
  bg <- c(0.1, 0.3, 0.5, 1.0, 2.0)
  w <- c(2.0, 1.5, 1.0, 0.5, 3.0)
  res_w <- maxent_ipp_loglik(pres, bg, weights = w)

  z_ref <- sum(w * bg)
  w_tot <- sum(w)
  ll_ref <- sum(log(pres) - log(z_ref))
  expect_equal(res_w$loglik, ll_ref, tolerance = 1e-12)
  expect_equal(res_w$mean_loglik, ll_ref / length(pres), tolerance = 1e-12)
  expect_equal(res_w$test_gain, ll_ref / length(pres) + log(w_tot), tolerance = 1e-12)
  expect_equal(res_w$n_presence, 4L)
  expect_equal(res_w$n_background, 5L)

  # Positive multiplicative scale invariance (raw vs unnormalized intensity)
  res_scaled <- maxent_ipp_loglik(pres * 137.5, bg * 137.5, weights = w)
  expect_equal(res_scaled$loglik, res_w$loglik, tolerance = 1e-12)
  expect_equal(res_scaled$mean_loglik, res_w$mean_loglik, tolerance = 1e-12)
  expect_equal(res_scaled$test_gain, res_w$test_gain, tolerance = 1e-12)

  # Exact zero at held-out occurrence clamps to 1e-300 floor (finite, not -Inf)
  res_zero <- maxent_ipp_loglik(c(0.0, 1.0), c(0.5, 0.5))
  expect_true(is.finite(res_zero$loglik))
  expect_equal(res_zero$loglik, log(1e-300) + log(1.0) - 2 * log(1.0), tolerance = 1e-10)

  # NA / NaN NODATA entries are dropped cleanly and reflected in counts
  res_na <- maxent_ipp_loglik(c(pres, NA_real_), c(bg, NA_real_), weights = c(w, 1.0))
  expect_equal(res_na, res_w, tolerance = 1e-12)

  # Validation errors
  expect_error(maxent_ipp_loglik(c(-0.1, 0.5), c(0.2, 0.3)), "non-negative")
  expect_error(maxent_ipp_loglik(c(0.5), c(-0.2, 0.3)), "non-negative")
  expect_error(maxent_ipp_loglik(c(Inf), c(0.2, 0.3)), "finite")
  expect_error(maxent_ipp_loglik(c(0.5), c(0.2, 0.3), weights = c(1.0)), "weights length")
  expect_error(maxent_ipp_loglik(c(0.5), c(0.0, 0.0)), "Z must be > 0")
  expect_error(maxent_ipp_loglik(numeric(0), c(0.2, 0.3)), "at least one finite")
})

test_that("maxent_partial_roc satisfies null ~1.0, strong discrimination >1.5, and determinism", {
  set.seed(2026)
  pres_null <- stats::runif(300)
  bg_null <- stats::runif(3000)

  null_res <- maxent_partial_roc(
    pres_null,
    bg_null,
    omission_threshold = 0.05,
    n_bootstrap = 500L,
    prop_sample = 0.5,
    seed = 42L
  )
  expect_length(null_res$auc_ratios, 500L)
  expect_equal(null_res$auc_ratio_mean, mean(null_res$auc_ratios), tolerance = 1e-12)
  expect_equal(null_res$auc_ratio_sd, stats::sd(null_res$auc_ratios), tolerance = 1e-12)
  expect_equal(null_res$p_value, mean(null_res$auc_ratios <= 1.0), tolerance = 1e-12)
  expect_lt(abs(null_res$auc_ratio_mean - 1.0), 0.05)

  # Deterministic PRNG reproducibility
  null_res_2 <- maxent_partial_roc(
    pres_null,
    bg_null,
    omission_threshold = 0.05,
    n_bootstrap = 500L,
    prop_sample = 0.5,
    seed = 42L
  )
  expect_identical(null_res$auc_ratios, null_res_2$auc_ratios)

  null_res_diff_seed <- maxent_partial_roc(
    pres_null,
    bg_null,
    omission_threshold = 0.05,
    n_bootstrap = 50L,
    prop_sample = 0.5,
    seed = 99L
  )
  expect_false(identical(null_res$auc_ratios[1:50], null_res_diff_seed$auc_ratios))

  # Strong discrimination -> auc_ratio_mean > 1.5 and p_value == 0
  pres_sep <- stats::runif(200, min = 0.72, max = 1.0)
  sep_res <- maxent_partial_roc(
    pres_sep,
    bg_null,
    omission_threshold = 0.05,
    n_bootstrap = 500L,
    prop_sample = 0.5,
    seed = 42L
  )
  expect_gt(sep_res$auc_ratio_mean, 1.5)
  expect_equal(sep_res$p_value, 0.0)

  # Poor / overlapping low-suitability model -> auc_ratio_mean < 1.0 and non-significant p_value
  pres_low <- stats::runif(100, min = 0.0, max = 0.15)
  low_res <- maxent_partial_roc(pres_low, bg_null, omission_threshold = 0.05, n_bootstrap = 100L)
  expect_lt(low_res$auc_ratio_mean, 1.0)
  expect_gt(low_res$p_value, 0.5)

  # Strictly inverted model (all presences < all background) -> p_value == 1.0
  inv_res <- maxent_partial_roc(
    seq(0.01, 0.15, length.out = 50),
    seq(0.25, 1.00, length.out = 500),
    omission_threshold = 0.05,
    n_bootstrap = 100L
  )
  expect_lt(inv_res$auc_ratio_mean, 1.0)
  expect_equal(inv_res$p_value, 1.0)

  # Validation errors
  expect_error(maxent_partial_roc(pres_sep, bg_null, omission_threshold = 0.0), "omission_threshold")
  expect_error(maxent_partial_roc(pres_sep, bg_null, omission_threshold = 1.2), "omission_threshold")
  expect_error(maxent_partial_roc(pres_sep, bg_null, n_bootstrap = 0L), "n_bootstrap")
  expect_error(maxent_partial_roc(pres_sep, bg_null, prop_sample = 0.0), "prop_sample")
})

test_that("maxent_tss matches exact brute-force threshold sweep across ties and extremes", {
  # Perfect separation
  perf <- maxent_tss(c(0.8, 0.9, 1.0), c(0.1, 0.2, 0.3))
  expect_equal(perf$max_tss, 1.0, tolerance = 1e-12)
  expect_equal(perf$max_tss_thresh, 0.8, tolerance = 1e-12)
  expect_equal(perf$sensitivity, 1.0, tolerance = 1e-12)
  expect_equal(perf$specificity, 1.0, tolerance = 1e-12)

  # Random overlapping scores + ties compared against brute-force R sweep
  set.seed(77)
  pres <- round(stats::runif(60, 0.25, 0.95), 1)
  abs_vals <- round(stats::runif(120, 0.05, 0.80), 1)

  res <- maxent_tss(pres, abs_vals)
  candidates <- sort(unique(c(pres, abs_vals)))
  tss_grid <- vapply(candidates, function(th) {
    mean(pres >= th) + mean(abs_vals < th) - 1.0
  }, numeric(1))

  expect_equal(res$max_tss, max(tss_grid), tolerance = 1e-12)
  expect_equal(res$sensitivity, mean(pres >= res$max_tss_thresh), tolerance = 1e-12)
  expect_equal(res$specificity, mean(abs_vals < res$max_tss_thresh), tolerance = 1e-12)
  expect_equal(res$sensitivity + res$specificity - 1.0, res$max_tss, tolerance = 1e-12)

  # Constant / completely tied predictions -> max_tss == 0
  tied <- maxent_tss(c(0.5, 0.5, 0.5), c(0.5, 0.5, 0.5))
  expect_equal(tied$max_tss, 0.0, tolerance = 1e-12)

  # NA filtering and empty input error
  res_na <- maxent_tss(c(0.8, 0.9, NA_real_), c(0.1, 0.2, NA_real_))
  expect_equal(res_na$max_tss, 1.0, tolerance = 1e-12)
  expect_error(maxent_tss(numeric(0), c(0.1, 0.2)), "at least one finite")
})
