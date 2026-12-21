# Internal helper: extract a 2-column numeric (x, y) coordinate matrix from a
# matrix or data.frame, recognizing standard lon/lat column names when present.
.maxent_extract_xy_matrix <- function(xy) {
  if (is.matrix(xy)) {
    if (ncol(xy) < 2L) {
      stop("`xy` matrix must have at least 2 columns (x/lon, y/lat).", call. = FALSE)
    }
    out <- cbind(as.double(xy[, 1L]), as.double(xy[, 2L]))
    colnames(out) <- c("x", "y")
    return(out)
  }
  if (is.data.frame(xy)) {
    if (ncol(xy) < 2L) {
      stop("`xy` data.frame must have at least 2 columns (x/lon, y/lat).", call. = FALSE)
    }
    nms_low <- tolower(names(xy))
    pair_candidates <- list(
      c("x", "y"),
      c("lon", "lat"),
      c("longitude", "latitude"),
      c("long", "lat")
    )
    col_idx <- c(1L, 2L)
    for (pair in pair_candidates) {
      m1 <- match(pair[1L], nms_low)
      m2 <- match(pair[2L], nms_low)
      if (!is.na(m1) && !is.na(m2)) {
        col_idx <- c(m1, m2)
        break
      }
    }
    out <- cbind(as.double(xy[[col_idx[1L]]]), as.double(xy[[col_idx[2L]]]))
    colnames(out) <- c("x", "y")
    return(out)
  }
  stop("`xy` must be a 2-column numeric matrix or data.frame.", call. = FALSE)
}

# Internal helper: normalize tabular or raster `data` into validated environmental
# columns, 0-based `sample_indices`, categorical indices, and aligned `occ_xy`.
.maxent_prepare_cv_inputs <- function(data,
                                      sample_indices,
                                      xy,
                                      folds,
                                      categorical) {
  is_rast_input <- inherits(data, "MaxentRaster") ||
    inherits(data, "terrio_rast") ||
    is.character(data) ||
    inherits(data, "SpatRaster")

  if (is_rast_input) {
    if (is.null(xy) &&
        !is.null(sample_indices) &&
        (is.matrix(sample_indices) || is.data.frame(sample_indices))) {
      xy <- sample_indices
      sample_indices <- NULL
    }

    mr <- maxent_rast(data)
    inf <- mr$info()
    vc <- mr$valid_cells()
    if (length(vc) == 0L) {
      stop("`data` raster contains no finite background cells.", call. = FALSE)
    }

    vals_all <- maxent_rast_values(mr)
    vals <- vals_all[vc, , drop = FALSE]
    lyr_names <- colnames(vals)
    if (is.null(lyr_names) || any(!nzchar(lyr_names))) {
      lyr_names <- paste0("layer_", seq_len(ncol(vals)))
    }
    env_cols <- stats::setNames(
      lapply(seq_len(ncol(vals)), function(j) as.double(vals[, j])),
      lyr_names
    )
    n_bg <- nrow(vals)

    if (!is.null(sample_indices)) {
      samp_idx <- as.integer(sample_indices)
      if (length(samp_idx) == 0L || any(is.na(samp_idx) | samp_idx < 0L | samp_idx >= n_bg)) {
        stop(sprintf(
          "All `sample_indices` must be non-NA 0-based integers in [0, %d).",
          n_bg
        ), call. = FALSE)
      }
      if (!is.null(xy)) {
        xy_mat <- .maxent_extract_xy_matrix(xy)
        if (nrow(xy_mat) == length(samp_idx)) {
          occ_xy <- xy_mat
        } else if (nrow(xy_mat) == n_bg) {
          occ_xy <- xy_mat[samp_idx + 1L, , drop = FALSE]
        } else {
          stop(
            "`xy` must have nrow equal to length(sample_indices) or number of finite raster cells.",
            call. = FALSE
          )
        }
      } else {
        occ_cells <- vc[samp_idx + 1L]
        rows0 <- (occ_cells - 1L) %/% inf$ncols
        cols0 <- (occ_cells - 1L) %% inf$ncols
        occ_xy <- cbind(
          inf$xmin + (cols0 + 0.5) * inf$res[1L],
          inf$ymax - (rows0 + 0.5) * inf$res[2L]
        )
        colnames(occ_xy) <- c("x", "y")
      }
    } else {
      if (is.null(xy)) {
        stop(
          "When `data` is a raster, supply occurrence coordinates `xy` (or 0-based `sample_indices`).",
          call. = FALSE
        )
      }
      xy_mat <- .maxent_extract_xy_matrix(xy)
      cells <- ffi_raster_cells_from_xy_terrio(mr, xy_mat[, 1L], xy_mat[, 2L])
      matched_pos <- match(cells, vc)
      keep <- !is.na(matched_pos)
      if (any(!keep)) {
        warning(sprintf(
          "%d occurrence coordinate(s) fall outside raster extent or on NA cells; dropping them.",
          sum(!keep)
        ), call. = FALSE)
        if (!is.null(folds) && length(folds) == nrow(xy_mat)) {
          folds <- folds[keep]
        }
      }
      if (!any(keep)) {
        stop("No valid occurrence coordinates remain on finite raster cells.", call. = FALSE)
      }
      samp_idx <- as.integer(matched_pos[keep] - 1L)
      occ_xy <- xy_mat[keep, , drop = FALSE]
    }

    cat_names <- if (is.null(categorical)) character(0) else as.character(categorical)
  } else {
    if (is.null(sample_indices)) {
      stop(
        "`sample_indices` (0-based integer vector) is required when `data` is a data.frame, matrix, or list.",
        call. = FALSE
      )
    }
    samp_idx <- as.integer(sample_indices)
    cat_names <- if (is.null(categorical)) character(0) else as.character(categorical)

    if (is.matrix(data)) {
      if (ncol(data) == 0L || nrow(data) == 0L) {
        stop("`data` matrix must have >= 1 row and >= 1 column.", call. = FALSE)
      }
      nms <- colnames(data)
      if (is.null(nms) || any(!nzchar(nms))) {
        nms <- paste0("var", seq_len(ncol(data)))
      }
      env_cols <- stats::setNames(
        lapply(seq_len(ncol(data)), function(j) as.double(data[, j])),
        nms
      )
    } else if (is.data.frame(data)) {
      if (ncol(data) == 0L || nrow(data) == 0L) {
        stop("`data` data.frame must have >= 1 row and >= 1 column.", call. = FALSE)
      }
      nms <- names(data)
      env_cols <- vector("list", ncol(data))
      names(env_cols) <- nms
      for (j in seq_len(ncol(data))) {
        col_j <- data[[j]]
        if (is.factor(col_j)) {
          cat_names <- unique(c(cat_names, nms[j]))
          env_cols[[j]] <- as.double(as.integer(col_j))
        } else {
          env_cols[[j]] <- as.double(col_j)
        }
      }
    } else if (is.list(data) && !is.null(names(data)) && all(nzchar(names(data)))) {
      if (length(data) == 0L) {
        stop("`data` list must contain at least one variable.", call. = FALSE)
      }
      env_cols <- lapply(data, as.double)
    } else {
      stop(
        "`data` must be a data.frame, matrix, named list of numeric vectors, MaxentRaster, raster path(s), or SpatRaster.",
        call. = FALSE
      )
    }

    n_bg <- length(env_cols[[1L]])
    for (nm in names(env_cols)) {
      if (length(env_cols[[nm]]) != n_bg) {
        stop("All environmental columns in `data` must have identical length.", call. = FALSE)
      }
    }
    if (length(samp_idx) == 0L || any(is.na(samp_idx) | samp_idx < 0L | samp_idx >= n_bg)) {
      stop(sprintf(
        "All `sample_indices` must be non-NA 0-based integers in [0, %d).",
        n_bg
      ), call. = FALSE)
    }

    if (!is.null(xy)) {
      xy_mat <- .maxent_extract_xy_matrix(xy)
      if (nrow(xy_mat) == length(samp_idx)) {
        occ_xy <- xy_mat
      } else if (nrow(xy_mat) == n_bg) {
        occ_xy <- xy_mat[samp_idx + 1L, , drop = FALSE]
      } else {
        stop(
          "`xy` must have nrow equal to length(sample_indices) or nrow(data).",
          call. = FALSE
        )
      }
    } else {
      occ_xy <- NULL
    }
  }

  cat_idx0 <- integer(0)
  if (length(cat_names) > 0L) {
    m_cat <- match(cat_names, names(env_cols))
    if (any(is.na(m_cat))) {
      bad <- cat_names[is.na(m_cat)]
      stop(sprintf(
        "Unknown `categorical` variable name(s): %s",
        paste(bad, collapse = ", ")
      ), call. = FALSE)
    }
    cat_idx0 <- as.integer(sort(unique(m_cat - 1L)))
  }

  list(
    env_cols = env_cols,
    env_names = names(env_cols),
    cat_idx0 = cat_idx0,
    sample_indices = samp_idx,
    occ_xy = occ_xy,
    folds = folds,
    num_points = length(env_cols[[1L]])
  )
}

#' Fit a Warm-Started Beta-Multiplier Regularization Path
#'
#' Fits a sequence of MaxEnt models across multiple \eqn{\beta}-multiplier
#' regularization strengths on an existing `MaxentFeaturedSpace`. When
#' `warm_start = TRUE` (default), models are evaluated in descending
#' `beta_multiplier` order (strongest L1 penalty first), reusing the converged
#' feature weights \eqn{\hat{\lambda}(\beta_{t-1})} as the starting state for
#' \eqn{\beta_t < \beta_{t-1}} to converge to the same convex optimum in
#' substantially fewer total coordinate-ascent + secant iterations. Output rows
#' and matrix columns are always returned in the caller's `beta_multipliers`
#' order.
#'
#' @param featured_space External pointer to a `MaxentFeaturedSpace` object.
#' @param beta_multipliers Numeric vector of non-negative regularization
#'   multipliers (default `c(4.0, 2.0, 1.5, 1.0, 0.75, 0.5)`).
#' @param max_iter Integer maximum iterations per step (default `500L`).
#' @param convergence Numeric per-20-iteration convergence threshold
#'   (default `1e-5`).
#' @param min_deviation Minimum sample-deviation floor (default `0.001`).
#' @param warm_start Logical; when `TRUE` (default), warm-starts along
#'   descending `beta_multipliers`. When `FALSE`, cold-starts every step from
#'   \eqn{\lambda = 0}.
#' @return Named list with:
#'   \describe{
#'     \item{summary}{A `data.frame` with columns `beta_multiplier`, `loss`,
#'       `unreg_loss`, `entropy`, `iterations`, `converged`, and
#'       `n_active_features`.}
#'     \item{lambdas}{Numeric matrix of dimension `[num_features x n_betas]`
#'       with `rownames` set to the feature names.}
#'   }
#' @export
#' @examples
#' env <- list(bio1 = seq(0, 1, length.out = 80), bio12 = sin(seq(0, 3, length.out = 80)))
#' feats <- maxent_generate_features(env, types = c("linear", "quadratic"))
#' fs <- maxent_featured_space(80L, 60:79, feats)
#' path <- maxent_regularization_path(fs, beta_multipliers = c(4.0, 2.0, 1.0))
#' path$summary
maxent_regularization_path <- function(
    featured_space,
    beta_multipliers = c(4.0, 2.0, 1.5, 1.0, 0.75, 0.5),
    max_iter = 500L,
    convergence = 1e-5,
    min_deviation = 0.001,
    warm_start = TRUE) {
  if (!is.numeric(beta_multipliers) || length(beta_multipliers) == 0L) {
    stop("`beta_multipliers` must be a non-empty numeric vector.", call. = FALSE)
  }
  betas <- as.double(beta_multipliers)
  if (any(!is.finite(betas) | betas < 0.0)) {
    stop("All `beta_multipliers` must be finite and >= 0.", call. = FALSE)
  }

  raw <- ffi_regularization_path(
    featured_space,
    betas,
    as.integer(max_iter)[1L],
    as.double(convergence)[1L],
    as.double(min_deviation)[1L],
    isTRUE(warm_start)
  )

  nf <- length(raw$feature_names)
  nb <- length(betas)
  lam_mat <- matrix(
    raw$lambdas,
    nrow = nf,
    ncol = nb,
    dimnames = list(
      raw$feature_names,
      paste0("beta_", format(betas, trim = TRUE, scientific = FALSE))
    )
  )

  list(
    summary = raw$summary,
    lambdas = lam_mat
  )
}

#' Deterministic Spatial-Block Fold Assignment
#'
#' Partitions 2D occurrence coordinates `(x, y)` deterministically into `k`
#' spatial cross-validation folds (`1..k`) to mitigate spatial autocorrelation
#' inflation during model selection and evaluation:
#' \itemize{
#'   \item `"checkerboard"`: Generalized `k`-color Latin/checkerboard assignment
#'     over an `nx x ny` grid ensuring adjacent grid cells fall into distinct
#'     folds.
#'   \item `"grid"`: Groups occurrences into intact `nx x ny` rectangular
#'     spatial blocks and assigns entire spatial blocks across `1..k`.
#'   \item `"lat_bands"`: Partitions occurrences into contiguous,
#'     non-overlapping latitudinal (`y`) bands keeping identical latitudes
#'     together.
#' }
#'
#' @param xy A 2-column numeric `matrix` or `data.frame` of occurrence
#'   coordinates `(x/lon, y/lat)`.
#' @param k Integer number of folds (`>= 2`, default `5L`).
#' @param nx Integer number of spatial grid columns along X (default `5L`).
#' @param ny Integer number of spatial grid rows / bands along Y (default `5L`).
#' @param method Spatial partitioning method: `"checkerboard"` (default),
#'   `"grid"`, or `"lat_bands"`.
#' @return Integer vector of 1-based fold assignments in `1..k` of length
#'   `nrow(xy)`.
#' @export
#' @examples
#' xy <- cbind(runif(50, -100, -90), runif(50, 15, 25))
#' folds <- maxent_spatial_blocks(xy, k = 5L, method = "checkerboard")
#' table(folds)
maxent_spatial_blocks <- function(
    xy,
    k = 5L,
    nx = 5L,
    ny = 5L,
    method = c("checkerboard", "grid", "lat_bands")) {
  method <- match.arg(method)
  xy_mat <- .maxent_extract_xy_matrix(xy)
  k_int <- as.integer(k)[1L]
  nx_int <- as.integer(nx)[1L]
  ny_int <- as.integer(ny)[1L]
  if (is.na(k_int) || k_int < 2L) {
    stop("`k` must be an integer >= 2.", call. = FALSE)
  }
  if (is.na(nx_int) || nx_int < 1L || is.na(ny_int) || ny_int < 1L) {
    stop("`nx` and `ny` must be integers >= 1.", call. = FALSE)
  }
  if (nrow(xy_mat) < k_int) {
    stop(sprintf(
      "Number of coordinate rows (%d) must be >= k (%d).",
      nrow(xy_mat), k_int
    ), call. = FALSE)
  }
  if (any(!is.finite(xy_mat))) {
    stop("`xy` coordinates must be finite and non-NA.", call. = FALSE)
  }

  res <- ffi_spatial_blocks(
    xy_mat[, 1L],
    xy_mat[, 2L],
    k_int,
    nx_int,
    ny_int,
    method
  )

  if (isTRUE(res$fallback_used)) {
    warning(sprintf(
      "Spatial clumping left only %d occupied spatial block(s) for k = %d; deterministically redistributed points so all 1..%d folds are populated.",
      res$occupied_blocks, k_int, k_int
    ), call. = FALSE)
  }

  res$folds
}

#' Parallel Spatial-Block Cross-Validation & Leakage-Free Nested ENMeval
#'
#' Tunes and evaluates MaxEnt models over a grid of `feature_classes` and
#' `beta_multipliers` using a zero-copy shared feature matrix, warm-started
#' descending \eqn{\beta}-regularization paths per fold, and a CRAN-safe scoped
#' Rayon thread pool (`_R_CHECK_LIMIT_CORES_` and `OMP_THREAD_LIMIT` compliant).
#'
#' Accepts `data` either as a `data.frame`, `matrix`, or named `list` of
#' environmental vectors (with 0-based `sample_indices`), or directly as a
#' pure-Rust `MaxentRaster`, raster file paths (`.tif`/`.asc`), or
#' `terra::SpatRaster` with occurrence coordinates `xy` (zero `terra` or `GDAL`
#' required for `MaxentRaster` / file paths).
#'
#' When `nested = TRUE`, performs leakage-free nested spatial cross-validation:
#' for each outer fold \eqn{f \in \{1..k\}}, an inner fold split on the outer
#' training occurrences selects the winning `(feature_classes, beta_multiplier)`
#' strictly by inner-fold `test_ipp_loglik` (with zero outer-fold leakage),
#' refits on the outer training occurrences, and scores the untouched outer
#' held-out test occurrences (including bootstrap Partial ROC).
#'
#' @param data Environmental dataset: a `data.frame`, `matrix`, or named `list`
#'   of numeric vectors (length `N`), OR a `MaxentRaster`, character vector of
#'   raster paths, or `terra::SpatRaster`.
#' @param sample_indices Integer vector of 0-based occurrence indices into
#'   `data` (optional when `data` is a raster and `xy` is supplied).
#' @param xy Optional 2-column occurrence coordinate `matrix` or `data.frame`
#'   `(x/lon, y/lat)` used for automatic spatial block partitioning (and raster
#'   extraction when `data` is a raster).
#' @param folds Optional integer vector of pre-computed fold assignments in
#'   `1..k` of length `m` (overrides automatic spatial/random fold generation).
#' @param k Integer number of cross-validation folds (`>= 2`, default `5L`).
#' @param feature_classes List of character vectors specifying candidate feature
#'   class combinations (e.g. `list("linear", c("linear", "quadratic"),
#'   c("linear", "quadratic", "hinge"))` or compact codes `list("L", "LQ", "LQH")`).
#' @param beta_multipliers Numeric vector of candidate regularization
#'   multipliers (default `c(0.5, 1.0, 2.0, 4.0)`).
#' @param n_hinges Integer number of hinge knots per variable (default `15L`).
#' @param n_thresholds Integer number of threshold knots per variable
#'   (default `10L`).
#' @param categorical Optional character vector of categorical variable names.
#' @param bias_weights Optional numeric vector of non-negative background
#'   quadrature / bias weights (length `N`).
#' @param prior_offsets Optional numeric vector of per-point prior log-offsets
#'   (length `N`).
#' @param max_iter Integer maximum optimizer iterations (default `500L`).
#' @param convergence Numeric convergence threshold (default `1e-5`).
#' @param nested Logical; when `TRUE`, runs leakage-free nested spatial CV
#'   alongside the outer grid search (default `FALSE`).
#' @param n_threads Integer thread count: `1L` (default) runs sequentially on
#'   the calling thread with zero pool creation; `<= 0L` uses available hardware
#'   parallelism; `> 1L` creates a scoped Rayon pool (automatically capped to
#'   `<= 2` under `_R_CHECK_LIMIT_CORES_`).
#' @param seed Integer PRNG seed for deterministic random folds and bootstrap
#'   Partial ROC (default `42L`).
#' @return A named list containing:
#'   \describe{
#'     \item{results}{Ranked `data.frame` of candidate configurations ordered by
#'       highest mean `test_ipp_loglik` (tie-broken by highest mean `test_auc`,
#'       then lowest `n_active_features`).}
#'     \item{fold_results}{Per-fold `data.frame` across all candidates and folds.}
#'     \item{best}{Named list with winning `feature_classes`, `fc_code`,
#'       `beta_multiplier`, summary metrics, and `best_model`.}
#'     \item{best_model}{Refitted full `MaxentFeaturedSpace` model for the
#'       winning configuration (with `"maxentrust_raw"` `saveRDS` attribute).}
#'     \item{folds}{Integer vector of `1..k` fold assignments.}
#'     \item{n_threads_used}{Effective CRAN-safe thread count used.}
#'     \item{nested_outer_folds}{When `nested = TRUE`, per-outer-fold
#'       `data.frame` of inner-selected models and held-out metrics including
#'       `p_roc` and `tss` (`NULL` when `nested = FALSE`).}
#'     \item{nested_summary}{When `nested = TRUE`, 2-row (`"mean"`, `"sd"`)
#'       summary `data.frame` across outer folds (`NULL` when `nested = FALSE`).}
#'   }
#' @export
#' @examples
#' set.seed(1)
#' xy_all <- cbind(runif(120, -100, -90), runif(120, 15, 25))
#' df <- data.frame(bio1 = xy_all[, 1] + 110, bio12 = xy_all[, 2] * 40)
#' occ_idx <- 90:119
#' ev <- maxent_enmeval(
#'   df, sample_indices = occ_idx, xy = xy_all[occ_idx + 1L, ],
#'   k = 3L, feature_classes = list("linear", c("linear", "quadratic")),
#'   beta_multipliers = c(1.0, 2.0)
#' )
#' ev$results[, c("fc_code", "beta_multiplier", "test_ipp_loglik", "test_auc")]
maxent_enmeval <- function(
    data,
    sample_indices = NULL,
    xy = NULL,
    folds = NULL,
    k = 5L,
    feature_classes = list(
      "linear",
      c("linear", "quadratic"),
      c("linear", "quadratic", "hinge")
    ),
    beta_multipliers = c(0.5, 1.0, 2.0, 4.0),
    n_hinges = 15L,
    n_thresholds = 10L,
    categorical = NULL,
    bias_weights = NULL,
    prior_offsets = NULL,
    max_iter = 500L,
    convergence = 1e-5,
    nested = FALSE,
    n_threads = 1L,
    seed = 42L) {
  prep <- .maxent_prepare_cv_inputs(
    data = data,
    sample_indices = sample_indices,
    xy = xy,
    folds = folds,
    categorical = categorical
  )

  m <- length(prep$sample_indices)
  k_int <- as.integer(k)[1L]
  if (is.na(k_int) || k_int < 2L) {
    stop("`k` must be an integer >= 2.", call. = FALSE)
  }
  if (m < k_int && is.null(prep$folds)) {
    stop(sprintf(
      "Number of occurrences (%d) must be >= k (%d).",
      m, k_int
    ), call. = FALSE)
  }

  seed_int <- if (is.null(seed)) 42L else as.integer(seed)[1L]

  if (!is.null(prep$folds)) {
    folds_int <- as.integer(prep$folds)
    if (length(folds_int) != m || any(is.na(folds_int))) {
      stop("`folds` must be a non-NA integer vector of length equal to occurrences.", call. = FALSE)
    }
    u_folds <- sort(unique(folds_int))
    if (length(u_folds) < 2L) {
      stop("`folds` must contain at least 2 distinct fold IDs.", call. = FALSE)
    }
    if (!identical(u_folds, seq_len(length(u_folds)))) {
      folds_int <- match(folds_int, u_folds)
    }
    k_int <- length(u_folds)
  } else if (!is.null(prep$occ_xy)) {
    folds_int <- maxent_spatial_blocks(
      prep$occ_xy,
      k = k_int,
      nx = k_int,
      ny = k_int,
      method = "checkerboard"
    )
  } else {
    perm <- if (is.null(seed)) {
      sample.int(m)
    } else {
      ffi_seeded_sample_int(as.integer(m), as.integer(m), FALSE, seed_int)
    }
    folds_int <- ((perm - 1L) %% k_int) + 1L
  }

  if (is.character(feature_classes)) {
    fc_list <- as.list(feature_classes)
  } else if (is.list(feature_classes) && length(feature_classes) > 0L) {
    fc_list <- lapply(feature_classes, as.character)
  } else {
    stop("`feature_classes` must be a non-empty list of character vectors.", call. = FALSE)
  }

  if (!is.numeric(beta_multipliers) || length(beta_multipliers) == 0L) {
    stop("`beta_multipliers` must be a non-empty numeric vector.", call. = FALSE)
  }
  betas <- as.double(beta_multipliers)
  if (any(!is.finite(betas) | betas < 0.0)) {
    stop("All `beta_multipliers` must be finite and >= 0.", call. = FALSE)
  }

  bw <- if (is.null(bias_weights)) numeric(0) else as.double(bias_weights)
  po <- if (is.null(prior_offsets)) numeric(0) else as.double(prior_offsets)
  occ_xs <- if (is.null(prep$occ_xy)) numeric(0) else as.double(prep$occ_xy[, 1L])
  occ_ys <- if (is.null(prep$occ_xy)) numeric(0) else as.double(prep$occ_xy[, 2L])

  raw <- ffi_enmeval(
    prep$env_cols,
    as.character(prep$env_names),
    as.integer(prep$cat_idx0),
    as.integer(prep$sample_indices),
    as.integer(folds_int),
    as.integer(k_int)[1L],
    occ_xs,
    occ_ys,
    fc_list,
    betas,
    as.integer(n_thresholds)[1L],
    as.integer(n_hinges)[1L],
    bw,
    po,
    as.integer(max_iter)[1L],
    as.double(convergence)[1L],
    0.001,
    isTRUE(nested),
    as.integer(n_threads)[1L],
    as.integer(seed_int)[1L]
  )

  top_row <- raw$results[1L, , drop = FALSE]
  best_fc_vec <- fc_list[[raw$best_fc_idx]]

  best_info <- list(
    feature_classes = best_fc_vec,
    feature_classes_label = top_row$feature_classes[1L],
    fc_code = top_row$fc_code[1L],
    beta_multiplier = top_row$beta_multiplier[1L],
    test_ipp_loglik = top_row$test_ipp_loglik[1L],
    test_gain = top_row$test_gain[1L],
    test_auc = top_row$test_auc[1L],
    test_tss = top_row$test_tss[1L],
    omission_10pct = top_row$omission_10pct[1L],
    omission_min = top_row$omission_min[1L],
    n_active_features = top_row$n_active_features[1L],
    best_model = raw$best_model
  )

  nested_summary <- NULL
  if (!is.null(raw$nested_outer_folds)) {
    nf_df <- raw$nested_outer_folds
    metric_cols <- c(
      "test_ipp_loglik", "test_gain", "test_auc",
      "p_roc", "p_roc_p_value", "test_tss", "tss",
      "omission_10pct", "omission_min", "n_active_features"
    )
    means <- vapply(metric_cols, function(cl) mean(nf_df[[cl]], na.rm = TRUE), numeric(1))
    sds <- vapply(metric_cols, function(cl) stats::sd(nf_df[[cl]], na.rm = TRUE), numeric(1))
    mat_sum <- rbind(means, sds)
    nested_summary <- data.frame(
      statistic = c("mean", "sd"),
      as.data.frame(mat_sum, stringsAsFactors = FALSE),
      row.names = NULL,
      stringsAsFactors = FALSE
    )
  }

  list(
    results = raw$results,
    fold_results = raw$fold_results,
    best = best_info,
    best_model = raw$best_model,
    folds = raw$folds,
    n_threads_used = raw$n_threads_used,
    nested_outer_folds = raw$nested_outer_folds,
    nested_summary = nested_summary
  )
}

#' Single-Configuration Spatial Cross-Validation for MaxEnt
#'
#' Convenience wrapper around [maxent_enmeval()] evaluating a single feature
#' class set `types` and scalar `beta_multiplier` across `k` spatial (or
#' user-supplied / random) folds on the CRAN-safe scoped Rayon engine.
#'
#' @inheritParams maxent_enmeval
#' @param types Character vector of feature types (default
#'   `c("linear", "quadratic", "hinge")`).
#' @param beta_multiplier Scalar non-negative regularization multiplier
#'   (default `1.0`).
#' @return Same list structure as [maxent_enmeval()] (`results`, `fold_results`,
#'   `best`, `best_model`, `folds`, `n_threads_used`).
#' @seealso [maxent_enmeval()], [maxent_spatial_blocks()],
#'   [maxent_regularization_path()]
#' @export
#' @examples
#' set.seed(1)
#' xy_all <- cbind(runif(100, -100, -90), runif(100, 15, 25))
#' df <- data.frame(bio1 = xy_all[, 1] + 110, bio12 = xy_all[, 2] * 40)
#' cv <- maxent_spatial_cv(df, sample_indices = 80:99, xy = xy_all[81:100, ], k = 4L)
#' cv$results
maxent_spatial_cv <- function(
    data,
    sample_indices = NULL,
    xy = NULL,
    folds = NULL,
    k = 5L,
    types = c("linear", "quadratic", "hinge"),
    beta_multiplier = 1.0,
    n_hinges = 15L,
    n_thresholds = 10L,
    categorical = NULL,
    bias_weights = NULL,
    prior_offsets = NULL,
    max_iter = 500L,
    convergence = 1e-5,
    n_threads = 1L,
    seed = 42L) {
  if (!is.numeric(beta_multiplier) || length(beta_multiplier) != 1L ||
      !is.finite(beta_multiplier) || beta_multiplier < 0.0) {
    stop("`beta_multiplier` in `maxent_spatial_cv()` must be a single finite number >= 0.", call. = FALSE)
  }
  maxent_enmeval(
    data = data,
    sample_indices = sample_indices,
    xy = xy,
    folds = folds,
    k = k,
    feature_classes = list(as.character(types)),
    beta_multipliers = as.double(beta_multiplier)[1L],
    n_hinges = n_hinges,
    n_thresholds = n_thresholds,
    categorical = categorical,
    bias_weights = bias_weights,
    prior_offsets = prior_offsets,
    max_iter = max_iter,
    convergence = convergence,
    nested = FALSE,
    n_threads = n_threads,
    seed = seed
  )
}
