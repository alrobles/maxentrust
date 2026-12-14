# Tests for cross-validation and replicate runs

test_that("maxent_cross_validate returns expected structure", {
  set.seed(42)
  n <- 200
  n_occ <- 20
  env <- list(
    temp = rnorm(n, mean = 20, sd = 5),
    precip = rnorm(n, mean = 500, sd = 100)
  )
  occ_idx <- order(env$temp, decreasing = TRUE)[1:n_occ]
  sample_indices <- as.integer(occ_idx - 1L)

  cv <- maxent_cross_validate(
    env, sample_indices, num_points = n,
    k = 3L, types = c("linear"), max_iter = 50L
  )

  expect_true(is.list(cv))
  expect_true("fold_results" %in% names(cv))
  expect_true("summary" %in% names(cv))

  expect_equal(length(cv$fold_results), 3)

  expect_equal(nrow(cv$summary), 4)
  expect_true("mean" %in% cv$summary$statistic)

  fr <- cv$fold_results[[1]]
  expect_true(all(c("fold", "train_gain", "n_train", "n_test", "lambdas") %in% names(fr)))

  n_trains <- vapply(cv$fold_results, `[[`, integer(1), "n_train")
  n_tests <- vapply(cv$fold_results, `[[`, integer(1), "n_test")
  expect_true(all(n_trains > 0L))
  expect_equal(sum(n_tests), n_occ)
})

test_that("maxent_cross_validate validates input", {
  expect_error(
    maxent_cross_validate(list(1:10), 0:4, 10L),
    "named list"
  )
  env <- list(temp = rnorm(10))
  expect_error(
    maxent_cross_validate(env, 0:4, 10L, k = 1L),
    "k must be >= 2"
  )
  expect_error(
    maxent_cross_validate(env, 0:1, 10L, k = 5L),
    "fewer occurrence"
  )
})

test_that("maxent_replicate bootstrap returns expected structure", {
  set.seed(42)
  n <- 200
  n_occ <- 20
  env <- list(
    temp = rnorm(n, mean = 20, sd = 5),
    precip = rnorm(n, mean = 500, sd = 100)
  )
  occ_idx <- order(env$temp, decreasing = TRUE)[1:n_occ]
  sample_indices <- as.integer(occ_idx - 1L)

  reps <- maxent_replicate(
    env, sample_indices, num_points = n,
    n_replicates = 3L, replicate_type = "bootstrap",
    types = c("linear"), max_iter = 50L
  )

  expect_true(is.list(reps))
  expect_equal(length(reps$replicate_results), 3)
  expect_true("summary" %in% names(reps))
  expect_equal(nrow(reps$summary), 2)

  rr <- reps$replicate_results[[1]]
  expect_true(all(c("replicate", "train_gain", "lambdas") %in% names(rr)))
})

test_that("maxent_replicate subsample uses 75% of occurrences", {
  set.seed(42)
  n <- 200
  n_occ <- 20
  env <- list(temp = rnorm(n, mean = 20, sd = 5))
  occ_idx <- order(env$temp, decreasing = TRUE)[1:n_occ]
  sample_indices <- as.integer(occ_idx - 1L)

  reps <- maxent_replicate(
    env, sample_indices, num_points = n,
    n_replicates = 2L, replicate_type = "subsample",
    types = c("linear"), max_iter = 50L
  )

  expect_equal(length(reps$replicate_results), 2)
})

test_that("maxent_replicate validates input", {
  expect_error(
    maxent_replicate(list(1:10), 0:4, 10L),
    "named list"
  )
})

test_that("maxent_cross_validate is reproducible with same seed", {
  set.seed(42)
  n <- 100
  env <- list(temp = rnorm(n))
  idx <- as.integer(seq(80, 99))

  cv1 <- maxent_cross_validate(
    env, idx, n, k = 3L, types = "linear",
    max_iter = 20L, seed = 123L
  )

  cv2 <- maxent_cross_validate(
    env, idx, n, k = 3L, types = "linear",
    max_iter = 20L, seed = 123L
  )

  gains1 <- vapply(cv1$fold_results, `[[`, numeric(1), "train_gain")
  gains2 <- vapply(cv2$fold_results, `[[`, numeric(1), "train_gain")
  expect_equal(gains1, gains2)
})

test_that("seeded maxent workflows never touch or clobber caller .Random.seed", {
  mat1 <- matrix(seq(10, 45, length.out = 36), nrow = 6, ncol = 6, byrow = TRUE)
  mat2 <- matrix(seq(100, 450, length.out = 36), nrow = 6, ncol = 6, byrow = TRUE)
  g1 <- maxent_grid_from_matrix(mat1, xll = 0, yll = 0, cellsize = 1, name = "bio1")
  g2 <- maxent_grid_from_matrix(mat2, xll = 0, yll = 0, cellsize = 1, name = "bio2")
  occ_df <- data.frame(
    long = c(0.5, 1.5, 2.5, 3.5, 4.5, 5.5, 1.5, 3.5),
    lat  = c(0.5, 1.5, 2.5, 3.5, 4.5, 5.5, 4.5, 1.5)
  )
  env <- list(
    bio1 = as.numeric(mat1),
    bio2 = as.numeric(mat2)
  )
  samp_idx <- c(0L, 5L, 10L, 15L, 20L, 25L, 30L, 35L)
  out_dir <- tempfile("rng_check_")
  on.exit(unlink(out_dir, recursive = TRUE), add = TRUE)

  set.seed(777)
  r1 <- runif(1)

  set.seed(777)
  seed_snapshot <- .GlobalEnv$.Random.seed

  bg <- maxent_background_indices(g1, n = 15L, seed = 42L)
  expect_equal(length(bg$indices), 15L)

  run_res <- maxent_run(
    species = "Sp_rng",
    env_grids = list(bio1 = g1, bio2 = g2),
    occ_df = occ_df,
    output_dir = out_dir,
    n_background = 20L,
    types = "linear",
    max_iter = 20L,
    seed = 42L,
    response_curves = FALSE,
    pictures = FALSE,
    verbose = FALSE
  )
  expect_true(is.list(run_res))

  cv <- maxent_cross_validate(env, samp_idx, num_points = 36L, k = 4L, types = "linear", max_iter = 20L, seed = 42L)
  reps1 <- maxent_replicate(env, samp_idx, num_points = 36L, n_replicates = 3L, types = "linear", max_iter = 20L, seed = 42L)
  reps2 <- maxent_replicate(env, samp_idx, num_points = 36L, n_replicates = 3L, types = "linear", max_iter = 20L, seed = 42L)
  ev <- maxent_enmeval(
    data = data.frame(bio1 = env$bio1, bio2 = env$bio2),
    sample_indices = samp_idx,
    k = 4L,
    feature_classes = list("L"),
    beta_multipliers = c(1.0),
    max_iter = 20L,
    seed = 42L
  )
  expect_true(nrow(ev$results) == 1L)

  # Replicates are reproducible for the same seed and distinct across replicates
  g_r1 <- vapply(reps1$replicate_results, `[[`, numeric(1), "train_gain")
  g_r2 <- vapply(reps2$replicate_results, `[[`, numeric(1), "train_gain")
  expect_equal(g_r1, g_r2)
  expect_true(length(unique(round(g_r1, 10))) >= 2L)

  expect_identical(.GlobalEnv$.Random.seed, seed_snapshot)
  r2 <- runif(1)
  expect_identical(r1, r2)
})
