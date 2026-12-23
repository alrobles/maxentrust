#' Cross-Validation for Maxent Models
#'
#' Splits occurrence data into `k` folds and trains one model per fold using
#' the remaining folds for training and the held-out fold for testing. Mirrors
#' Java Maxent's `SampleSet.splitForCV()`. When `seed` is supplied, fold
#' permutation uses a deterministic Rust PRNG so the caller's `.Random.seed` is
#' left untouched.
#'
#' @param env_vals Named list of numeric vectors (one per environmental
#'   variable, length = total points: background + occurrences).
#' @param sample_indices Integer vector: 0-based indices of occurrence samples
#'   within `env_vals`.
#' @param num_points Integer: total number of points (background +
#'   occurrences).
#' @param k Integer: number of folds (default `5L`).
#' @param types Character vector of feature types (default
#'   `c("linear", "quadratic", "hinge")`).
#' @param n_hinges Integer: number of hinge knots (default `15L`).
#' @param max_iter Integer: maximum training iterations (default `500L`).
#' @param seed Integer or `NULL`: random seed for fold assignment (default
#'   `42L`). Pass `NULL` to use the active RNG stream without resetting seed.
#' @param categorical Character vector of variable names that are categorical
#'   (default `NULL`).
#' @param bias_weights Optional numeric vector of per-point bias weights
#'   (default `NULL`).
#' @return A named list with:
#'   \describe{
#'     \item{fold_results}{A list of per-fold result lists, each containing
#'       `fold`, `train_gain`, `n_train`, `n_test`, and `lambdas`.}
#'     \item{summary}{A `data.frame` with per-fold and overall mean statistics.}
#'   }
#' @export
#' @examples
#' env <- list(
#'   temp = seq(10, 25, length.out = 30),
#'   precip = seq(200, 800, length.out = 30)
#' )
#' cv <- maxent_cross_validate(
#'   env, sample_indices = 20:29,
#'   num_points = 30L, k = 3L, types = "linear", max_iter = 20L
#' )
#' cv$summary
maxent_cross_validate <- function(env_vals,
                                  sample_indices,
                                  num_points,
                                  k = 5L,
                                  types = c("linear", "quadratic", "hinge"),
                                  n_hinges = 15L,
                                  max_iter = 500L,
                                  seed = 42L,
                                  categorical = NULL,
                                  bias_weights = NULL) {
  if (!is.list(env_vals) || is.null(names(env_vals))) {
    stop("env_vals must be a named list of numeric vectors")
  }
  k <- as.integer(k)
  n_occ <- length(sample_indices)
  if (k < 2L) stop("k must be >= 2")
  if (n_occ < k) stop("fewer occurrence samples than folds")

  perm <- if (is.null(seed)) {
    sample.int(n_occ)
  } else {
    ffi_seeded_sample_int(
      as.integer(n_occ),
      as.integer(n_occ),
      FALSE,
      as.integer(seed)[1L]
    )
  }
  fold_assign <- ((perm - 1L) %% k) + 1L

  bw <- if (is.null(bias_weights)) numeric(0) else as.numeric(bias_weights)

  fold_results <- vector("list", k)

  for (fold in seq_len(k)) {
    train_occ_pos <- which(fold_assign != fold)
    test_occ_pos <- which(fold_assign == fold)
    train_occ_idx <- sample_indices[train_occ_pos]
    test_occ_idx <- sample_indices[test_occ_pos]

    features <- maxent_generate_features(
      env_vals,
      types = types,
      n_hinges = n_hinges,
      categorical = categorical,
      n_samples = length(train_occ_idx)
    )

    train_fs <- maxent_featured_space(
      as.integer(num_points),
      as.integer(train_occ_idx),
      features,
      bias_weights = if (length(bw) > 0) bw else NULL
    )
    train_fit <- maxent_fit(train_fs, max_iter = as.integer(max_iter))

    env_mat <- as.matrix(do.call(cbind, env_vals))
    storage.mode(env_mat) <- "double"
    test_scores <- ffi_predict_env_raw_java(train_fs, env_mat)
    bg_mask <- rep(TRUE, num_points)
    bg_mask[sample_indices + 1L] <- FALSE
    test_eval <- maxent_evaluate(
      test_scores[test_occ_idx + 1L],
      test_scores[bg_mask]
    )
    test_ipp <- maxent_ipp_loglik(
      test_scores[test_occ_idx + 1L],
      test_scores,
      weights = if (length(bw) > 0) bw else NULL
    )

    fold_results[[fold]] <- list(
      fold = fold,
      train_gain = train_fit$gain,
      test_gain = test_ipp$test_gain,
      test_auc = test_eval$auc,
      n_train = length(train_occ_idx),
      n_test = length(test_occ_idx),
      lambdas = train_fit$lambdas
    )
  }

  train_gains <- vapply(fold_results, `[[`, numeric(1), "train_gain")
  test_gains <- vapply(fold_results, `[[`, numeric(1), "test_gain")
  test_aucs <- vapply(fold_results, `[[`, numeric(1), "test_auc")

  summary_df <- data.frame(
    fold = c(seq_len(k), NA),
    train_gain = c(train_gains, mean(train_gains, na.rm = TRUE)),
    test_gain = c(test_gains, mean(test_gains, na.rm = TRUE)),
    test_auc = c(test_aucs, mean(test_aucs, na.rm = TRUE)),
    statistic = c(rep("fold", k), "mean"),
    stringsAsFactors = FALSE
  )

  list(
    fold_results = fold_results,
    summary = summary_df
  )
}

#' Replicate Runs for Maxent Models
#'
#' Trains multiple replicate models using either bootstrap sampling or
#' subsample splitting of occurrence data. Mirrors Java Maxent's
#' `SampleSet.replicate()` method. When `seed` is supplied, resampling uses a
#' deterministic Rust PRNG so the caller's `.Random.seed` is left untouched.
#'
#' @param env_vals Named list of numeric vectors (one per environmental
#'   variable, length = total points: background + occurrences).
#' @param sample_indices Integer vector: 0-based indices of occurrence samples
#'   within `env_vals`.
#' @param num_points Integer: total number of points.
#' @param n_replicates Integer: number of replicates (default `5L`).
#' @param replicate_type Character: `"bootstrap"` (default) samples with
#'   replacement, `"subsample"` uses a 75% random subsample.
#' @param types Character vector of feature types (default
#'   `c("linear", "quadratic", "hinge")`).
#' @param n_hinges Integer: number of hinge knots (default `15L`).
#' @param max_iter Integer: maximum training iterations (default `500L`).
#' @param seed Integer or `NULL`: random seed (default `42L`). Pass `NULL` to
#'   use the active RNG stream without resetting seed.
#' @param categorical Character vector of variable names that are categorical
#'   (default `NULL`).
#' @param bias_weights Optional numeric vector of per-point bias weights.
#' @return A named list with:
#'   \describe{
#'     \item{replicate_results}{List of per-replicate result lists.}
#'     \item{summary}{A `data.frame` with mean and sd statistics.}
#'   }
#' @export
#' @examples
#' env <- list(
#'   temp = seq(10, 25, length.out = 30),
#'   precip = seq(200, 800, length.out = 30)
#' )
#' reps <- maxent_replicate(
#'   env, sample_indices = 20:29,
#'   num_points = 30L, n_replicates = 2L, types = "linear", max_iter = 20L
#' )
#' reps$summary
maxent_replicate <- function(env_vals,
                             sample_indices,
                             num_points,
                             n_replicates = 5L,
                             replicate_type = "bootstrap",
                             types = c("linear", "quadratic", "hinge"),
                             n_hinges = 15L,
                             max_iter = 500L,
                             seed = 42L,
                             categorical = NULL,
                             bias_weights = NULL) {
  if (!is.list(env_vals) || is.null(names(env_vals))) {
    stop("env_vals must be a named list of numeric vectors")
  }
  replicate_type <- match.arg(replicate_type, c("bootstrap", "subsample"))
  n_replicates <- as.integer(n_replicates)
  n_occ <- length(sample_indices)

  seed_base <- if (is.null(seed)) NULL else as.integer(seed)[1L]

  bw <- if (is.null(bias_weights)) numeric(0) else as.numeric(bias_weights)

  replicate_results <- vector("list", n_replicates)

  for (rep_i in seq_len(n_replicates)) {
    rep_seed <- if (is.null(seed_base)) {
      NULL
    } else if (seed_base <= .Machine$integer.max - rep_i) {
      as.integer(seed_base + rep_i - 1L)
    } else {
      as.integer(seed_base - rep_i + 1L)
    }
    if (replicate_type == "bootstrap") {
      sel <- if (is.null(rep_seed)) {
        sample.int(n_occ, n_occ, replace = TRUE)
      } else {
        ffi_seeded_sample_int(as.integer(n_occ), as.integer(n_occ), TRUE, rep_seed)
      }
    } else {
      n_sub <- max(1L, as.integer(0.75 * n_occ))
      sel <- if (is.null(rep_seed)) {
        sample.int(n_occ, n_sub, replace = FALSE)
      } else {
        ffi_seeded_sample_int(as.integer(n_occ), as.integer(n_sub), FALSE, rep_seed)
      }
    }
    rep_occ_idx <- sample_indices[sel]

    features <- maxent_generate_features(
      env_vals,
      types = types,
      n_hinges = n_hinges,
      categorical = categorical,
      n_samples = length(rep_occ_idx)
    )

    fs <- maxent_featured_space(
      as.integer(num_points),
      as.integer(rep_occ_idx),
      features,
      bias_weights = if (length(bw) > 0) bw else NULL
    )
    fit <- maxent_fit(fs, max_iter = as.integer(max_iter))

    replicate_results[[rep_i]] <- list(
      replicate = rep_i,
      train_gain = fit$gain,
      lambdas = fit$lambdas
    )
  }

  train_gains <- vapply(replicate_results, `[[`, numeric(1), "train_gain")

  summary_df <- data.frame(
    statistic = c("mean", "sd"),
    train_gain = c(mean(train_gains), stats::sd(train_gains)),
    stringsAsFactors = FALSE
  )

  list(
    replicate_results = replicate_results,
    summary = summary_df
  )
}
