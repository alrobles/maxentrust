# Tests for ModelEvaluation statistical metrics (AUC, Cohen's Kappa, correlation,
# log-loss, squared error, misclassification, prevalence, and full evaluate).

test_that("AUC gives 1.0 for perfect separation", {
  res <- maxent_auc(c(0.8, 0.9, 1.0), c(0.1, 0.2, 0.3))
  expect_equal(res$auc, 1.0, tolerance = 1e-9)
  expect_equal(res$max_kappa, 1.0, tolerance = 1e-9)
  expect_equal(res$max_kappa_thresh, 0.8, tolerance = 1e-9)

  # Low-level symbol parity
  expect_equal(eval_auc(c(0.8, 0.9, 1.0), c(0.1, 0.2, 0.3)), res)
})

test_that("AUC gives 0.5 for tied predictions and empty inputs", {
  res <- maxent_auc(c(0.5, 0.5, 0.5), c(0.5, 0.5, 0.5))
  expect_equal(res$auc, 0.5, tolerance = 1e-9)

  res_empty <- maxent_auc(numeric(0), c(0.2, 0.4))
  expect_equal(res_empty$auc, 0.5, tolerance = 1e-9)
  expect_equal(res_empty$max_kappa, 0.0, tolerance = 1e-9)
})

test_that("AUC handles partial overlap and exact Wilcoxon-Mann-Whitney ties", {
  res <- maxent_auc(c(0.6, 0.7, 0.8), c(0.3, 0.5, 0.65))
  expect_gt(res$auc, 0.5)
  expect_lt(res$auc, 1.0)
  # Pairs: 0.6 beats (0.3, 0.5)=2; 0.7 beats all 3; 0.8 beats all 3 -> 8/9
  expect_equal(res$auc, 8.0 / 9.0, tolerance = 1e-12)

  # Exact tie check: pres = c(0.5, 0.9), abs = c(0.1, 0.5)
  # 0.5 vs (0.1, 0.5) = 1.5; 0.9 vs (0.1, 0.5) = 2.0 -> 3.5 / 4 = 0.875
  res_tie <- maxent_auc(c(0.5, 0.9), c(0.1, 0.5))
  expect_equal(res_tie$auc, 0.875, tolerance = 1e-12)
})

test_that("Pearson correlation works correctly including edge cases", {
  r <- maxent_correlation(c(1, 2, 3, 4, 5), c(2, 4, 6, 8, 10))
  expect_equal(r, 1.0, tolerance = 1e-9)

  r2 <- maxent_correlation(c(1, 2, 3, 4, 5), c(10, 8, 6, 4, 2))
  expect_equal(r2, -1.0, tolerance = 1e-9)

  # Constant vector -> 0.0
  expect_equal(maxent_correlation(c(3, 3, 3), c(1, 2, 3)), 0.0)
  expect_equal(eval_correlation(numeric(0), numeric(0)), 0.0)

  # Mismatched lengths -> error
  expect_error(maxent_correlation(c(1, 2), c(1, 2, 3)), "different lengths")
})

test_that("Log-loss is 0 for perfect predictions and uses exp(-20) floor", {
  ll <- maxent_logloss(c(1.0, 1.0), c(0.0, 0.0))
  expect_equal(ll, 0.0, tolerance = 1e-9)

  # Worst possible predictions hit exp(-20) floor -> average log-loss = 20
  ll_floor <- eval_logloss(c(0.0), c(1.0))
  expect_equal(ll_floor, 20.0, tolerance = 1e-9)
})

test_that("Log-loss clamps finite predictions outside [0, 1]", {
  ll <- maxent_logloss(c(-0.2, 1.2), c(1.4, -0.3))
  expect_true(is.finite(ll))
  expect_gte(ll, 0)
})

test_that("Log-loss rejects non-finite predictions", {
  expect_error(maxent_logloss(c(0.5, NA_real_), c(0.2)), "must be finite")
  expect_error(maxent_logloss(c(0.5), c(Inf)), "must be finite")
  expect_error(maxent_logloss(c(NaN), c(0.2)), "must be finite")
})

test_that("Squared error and misclassification work correctly", {
  expect_equal(maxent_square_error(c(1.0, 1.0), c(0.0, 0.0)), 0.0, tolerance = 1e-9)
  expect_equal(eval_square_error(c(0.5), c(0.5)), 0.25, tolerance = 1e-9)

  expect_equal(maxent_misclassification(c(0.8, 0.9), c(0.1, 0.2)), 0.0, tolerance = 1e-9)
  expect_equal(maxent_misclassification(c(0.1, 0.2), c(0.8, 0.9)), 1.0, tolerance = 1e-9)
  # Threshold 0.5 boundary: presence == 0.5 is classified positive (not < 0.5),
  # absence == 0.5 is classified positive (>= 0.5 -> misclassified)
  expect_equal(eval_misclassification(c(0.5), c(0.5)), 0.5, tolerance = 1e-9)
})

test_that("Full evaluate returns all 8 metrics with exact parity", {
  res <- maxent_evaluate(c(0.9, 0.85, 0.95), c(0.1, 0.15, 0.2))
  expected_fields <- c(
    "auc", "max_kappa", "max_kappa_thresh", "correlation",
    "square_error", "logloss", "misclassification", "prevalence"
  )
  expect_true(all(expected_fields %in% names(res)))

  expect_equal(res$auc, 1.0, tolerance = 1e-9)
  expect_equal(res$prevalence, 0.5, tolerance = 1e-9)
  expect_equal(res$misclassification, 0.0, tolerance = 1e-9)
  expect_gt(res$correlation, 0.95)

  expect_equal(eval_model(c(0.9, 0.85, 0.95), c(0.1, 0.15, 0.2)), res)
})
