# Java Maxent 3.4.4 Sequential optimizer trajectory parity tests (< 1e-6).

.run_rust_asym_trajectory <- function() {
  d <- asym_fixture()
  feat <- maxent_generate_features(
    list(bio1 = d$bio1, bio2 = d$bio2),
    types = "linear",
    n_thresholds = 0L,
    n_hinges = 0L
  )
  fs <- maxent_featured_space(d$n, d$sample_idx, feat)

  maxent_sequential_fit(
    fs,
    max_iter = 500L,
    convergence = 0.0,
    disable_convergence_test = TRUE,
    trajectory_iterations = c(1L, 2L, 3L, 5L, 10L, 20L, 50L, 100L, 200L, 500L)
  )$trajectory
}

.run_rust_asym_lq_trajectory <- function() {
  d <- asym_fixture()
  feat <- maxent_generate_features(
    list(bio1 = d$bio1, bio2 = d$bio2),
    types = c("linear", "quadratic"),
    n_thresholds = 0L,
    n_hinges = 0L
  )
  fs <- maxent_featured_space(d$n, d$sample_idx, feat)

  maxent_sequential_fit(
    fs,
    max_iter = 500L,
    convergence = 0.0,
    beta_multiplier = 0.8,
    min_deviation = 0.001,
    disable_convergence_test = TRUE,
    trajectory_iterations = c(1L, 2L, 3L, 5L, 10L, 20L, 50L, 100L, 200L, 500L)
  )$trajectory
}

.run_rust_asym_lqp_trajectory <- function() {
  d <- asym_fixture()
  feat <- maxent_generate_features(
    list(bio1 = d$bio1, bio2 = d$bio2),
    types = c("linear", "quadratic", "product"),
    n_thresholds = 0L,
    n_hinges = 0L
  )
  fs <- maxent_featured_space(d$n, d$sample_idx, feat)

  maxent_sequential_fit(
    fs,
    max_iter = 500L,
    convergence = 0.0,
    beta_multiplier = 1.6,
    min_deviation = 0.001,
    disable_convergence_test = TRUE,
    trajectory_iterations = c(1L, 2L, 3L, 5L, 10L, 20L, 50L, 100L, 200L, 500L)
  )$trajectory
}

# ===========================================================================
# Group E — Full Rust Sequential trajectory vs. committed Java 3.4.4 golden (L)
# ===========================================================================

test_that("Group E: Rust trajectory row count matches Java golden (asym fixture)", {
  traj <- .run_rust_asym_trajectory()
  golden <- asym_java_golden()
  expect_equal(nrow(traj), nrow(golden))
})

test_that("Group E: Rust trajectory iteration labels match Java golden (asym fixture)", {
  traj <- .run_rust_asym_trajectory()
  golden <- asym_java_golden()
  expect_equal(traj$iteration, golden$iteration)
})

test_that("Group E: Rust loss trajectory matches Java golden to 1e-6 (asym fixture)", {
  traj <- .run_rust_asym_trajectory()
  golden <- asym_java_golden()
  expect_equal(traj$loss, golden$loss, tolerance = 1e-6)
})

test_that("Group E: Rust entropy trajectory matches Java golden to 1e-6 (asym fixture)", {
  traj <- .run_rust_asym_trajectory()
  golden <- asym_java_golden()
  expect_equal(traj$entropy, golden$entropy, tolerance = 1e-6)
})

test_that("Group E: Rust lambda_0 trajectory matches Java golden to 1e-6 (asym fixture)", {
  traj <- .run_rust_asym_trajectory()
  golden <- asym_java_golden()
  expect_equal(traj$lambda_0, golden$lambda_0, tolerance = 1e-6)
})

test_that("Group E: Rust lambda_1 trajectory matches Java golden to 1e-6 (asym fixture)", {
  traj <- .run_rust_asym_trajectory()
  golden <- asym_java_golden()
  expect_equal(traj$lambda_1, golden$lambda_1, tolerance = 1e-6)
})

test_that("Group E: worst ||delta_lambda||_inf < 1e-6 across all checkpoints (asym fixture)", {
  traj <- .run_rust_asym_trajectory()
  golden <- asym_java_golden()
  worst <- max(
    abs(traj$lambda_0 - golden$lambda_0),
    abs(traj$lambda_1 - golden$lambda_1)
  )
  expect_lt(worst, 1e-6)
})

# ===========================================================================
# Group G — Rust Sequential L+Q trajectory vs. committed Java 3.4.4 golden
# ===========================================================================

test_that("Group G: Rust L+Q trajectory row count matches golden (asym fixture)", {
  traj <- .run_rust_asym_lq_trajectory()
  golden <- asym_java_golden_lq()
  expect_equal(nrow(traj), nrow(golden))
})

test_that("Group G: Rust L+Q iteration labels match golden (asym fixture)", {
  traj <- .run_rust_asym_lq_trajectory()
  golden <- asym_java_golden_lq()
  expect_equal(traj$iteration, golden$iteration)
})

test_that("Group G: Rust L+Q loss trajectory matches golden to 1e-6 (asym fixture)", {
  traj <- .run_rust_asym_lq_trajectory()
  golden <- asym_java_golden_lq()
  expect_equal(traj$loss, golden$loss, tolerance = 1e-6)
})

test_that("Group G: Rust L+Q entropy trajectory matches golden to 1e-6 (asym fixture)", {
  traj <- .run_rust_asym_lq_trajectory()
  golden <- asym_java_golden_lq()
  expect_equal(traj$entropy, golden$entropy, tolerance = 1e-6)
})

test_that("Group G: Rust L+Q lambda trajectories match golden to 1e-6 (asym fixture)", {
  traj <- .run_rust_asym_lq_trajectory()
  golden <- asym_java_golden_lq()
  worst <- max(
    abs(traj$lambda_0 - golden$lambda_0),
    abs(traj$lambda_1 - golden$lambda_1),
    abs(traj$lambda_2 - golden$lambda_2),
    abs(traj$lambda_3 - golden$lambda_3)
  )
  expect_lt(worst, 1e-6)
})

# ===========================================================================
# Group H — Rust Sequential L+Q+P trajectory vs. committed Java 3.4.4 golden
# ===========================================================================

test_that("Group H: Rust L+Q+P trajectory row count matches golden (asym fixture)", {
  traj <- .run_rust_asym_lqp_trajectory()
  golden <- asym_java_golden_lqp()
  expect_equal(nrow(traj), nrow(golden))
})

test_that("Group H: Rust L+Q+P iteration labels match golden (asym fixture)", {
  traj <- .run_rust_asym_lqp_trajectory()
  golden <- asym_java_golden_lqp()
  expect_equal(traj$iteration, golden$iteration)
})

test_that("Group H: Rust L+Q+P loss trajectory matches golden to 1e-6 (asym fixture)", {
  traj <- .run_rust_asym_lqp_trajectory()
  golden <- asym_java_golden_lqp()
  expect_equal(traj$loss, golden$loss, tolerance = 1e-6)
})

test_that("Group H: Rust L+Q+P entropy trajectory matches golden to 1e-6 (asym fixture)", {
  traj <- .run_rust_asym_lqp_trajectory()
  golden <- asym_java_golden_lqp()
  expect_equal(traj$entropy, golden$entropy, tolerance = 1e-6)
})

test_that("Group H: Rust L+Q+P lambda trajectories match golden to 1e-6 (asym fixture)", {
  traj <- .run_rust_asym_lqp_trajectory()
  golden <- asym_java_golden_lqp()
  worst <- max(
    abs(traj$lambda_0 - golden$lambda_0),
    abs(traj$lambda_1 - golden$lambda_1),
    abs(traj$lambda_2 - golden$lambda_2),
    abs(traj$lambda_3 - golden$lambda_3),
    abs(traj$lambda_4 - golden$lambda_4)
  )
  expect_lt(worst, 1e-6)
})
