# Internal helpers shared across Phase 4 projection, clamping, and MESS wrappers.
.extract_grid_ptrs <- function(grid_ptrs) {
  if (!is.list(grid_ptrs)) {
    stop("Expected a list of GridFloat objects.", call. = FALSE)
  }
  lapply(grid_ptrs, function(g) {
    .savvy_extract_ptr(g, "maxentrust::GridFloat")
  })
}

.wrap_grid_ptr <- function(raw_ptr) {
  .tag_extptr(.savvy_wrap_GridFloat(raw_ptr))
}

.resolve_model_ptr <- function(model) {
  if (is.list(model) && "model" %in% names(model)) {
    return(model$model)
  }
  model
}

# ============================================================================
# Low-Level Model Evaluation Exports (1:1 maxentcpp parity)
# ============================================================================

#' Compute AUC (Area Under the ROC Curve) (Low-Level)
#'
#' Computes the tie-aware Wilcoxon-Mann-Whitney AUC statistic from prediction
#' scores at presence and absence sites, along with maximum Cohen's Kappa and
#' its optimal threshold.
#'
#' @param presence Numeric vector of prediction scores at presence sites.
#' @param absence Numeric vector of prediction scores at absence sites.
#' @return A named list with elements `auc`, `max_kappa`, and `max_kappa_thresh`.
#' @export
eval_auc <- function(presence, absence) {
  ffi_eval_auc(as.double(presence), as.double(absence))
}

#' Compute Pearson Correlation (Low-Level)
#'
#' Computes the Pearson correlation coefficient between two numeric vectors.
#'
#' @param x Numeric vector.
#' @param y Numeric vector (same length as `x`).
#' @return Correlation coefficient in `[-1, 1]`.
#' @export
eval_correlation <- function(x, y) {
  ffi_eval_correlation(as.double(x), as.double(y))
}

#' Compute Log-Loss (Low-Level)
#'
#' Computes average cross-entropy log-loss from predictions at presence and
#' absence sites (clamped to `[0, 1]` with `exp(-20)` probability floor).
#'
#' @param presence Numeric vector of prediction scores at presence sites.
#' @param absence Numeric vector of prediction scores at absence sites.
#' @return Average log-loss value.
#' @export
eval_logloss <- function(presence, absence) {
  ffi_eval_logloss(as.double(presence), as.double(absence))
}

#' Compute Mean Squared Error (Low-Level)
#'
#' Presence sites contribute `(1 - pred)^2` and absence sites contribute `pred^2`.
#'
#' @param presence Numeric vector of prediction scores at presence sites.
#' @param absence Numeric vector of prediction scores at absence sites.
#' @return Mean squared error.
#' @export
eval_square_error <- function(presence, absence) {
  ffi_eval_square_error(as.double(presence), as.double(absence))
}

#' Compute Misclassification Rate (Low-Level)
#'
#' Fraction of misclassified samples at fixed threshold `0.5`.
#'
#' @param presence Numeric vector of prediction scores at presence sites.
#' @param absence Numeric vector of prediction scores at absence sites.
#' @return Misclassification rate in `[0, 1]`.
#' @export
eval_misclassification <- function(presence, absence) {
  ffi_eval_misclassification(as.double(presence), as.double(absence))
}

#' Full Model Evaluation (Low-Level)
#'
#' Computes all evaluation metrics at once: AUC, correlation, log-loss,
#' squared error, misclassification, max Kappa, threshold, and prevalence.
#'
#' @param presence Numeric vector of prediction scores at presence sites.
#' @param absence Numeric vector of prediction scores at absence sites.
#' @return A named list with `auc`, `max_kappa`, `max_kappa_thresh`,
#'   `correlation`, `square_error`, `logloss`, `misclassification`, and
#'   `prevalence`.
#' @export
eval_model <- function(presence, absence) {
  ffi_eval_model(as.double(presence), as.double(absence))
}

# ============================================================================
# Low-Level Spatial Projection Exports (1:1 maxentcpp parity)
# ============================================================================

#' Project Model onto Grids (Java-Compatible Raw Output, Low-Level)
#'
#' Applies a trained `FeaturedSpace` model to produce Java Maxent `"raw"` scores:
#' `min(1, exp(lp - lpNorm) / densityNorm)`.
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param grid_ptrs List of `GridFloat` objects.
#' @param feature_names Character vector of environment variable names.
#' @return `GridFloat` object with Java raw scores.
#' @export
project_raw <- function(fs_ptr, grid_ptrs, feature_names) {
  obj <- ffi_project_raw(
    .resolve_model_ptr(fs_ptr),
    .extract_grid_ptrs(grid_ptrs),
    as.character(feature_names)
  )
  .tag_extptr(obj)
}

#' Project Model onto Grids (Java-Compatible Cloglog Output, Low-Level)
#'
#' Applies the Java Maxent cloglog formula `1 - exp(-exp(H) * raw)`.
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param grid_ptrs List of `GridFloat` objects.
#' @param feature_names Character vector of environment variable names.
#' @return `GridFloat` object with Java cloglog scores in `[0, 1]`.
#' @export
project_cloglog <- function(fs_ptr, grid_ptrs, feature_names) {
  obj <- ffi_project_cloglog(
    .resolve_model_ptr(fs_ptr),
    .extract_grid_ptrs(grid_ptrs),
    as.character(feature_names)
  )
  .tag_extptr(obj)
}

#' Project Model onto Grids (Java-Compatible Logistic Output, Low-Level)
#'
#' Applies the Java Maxent logistic formula `(exp(H) * raw) / (1 + exp(H) * raw)`.
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param grid_ptrs List of `GridFloat` objects.
#' @param feature_names Character vector of environment variable names.
#' @return `GridFloat` object with Java logistic scores in `[0, 1]`.
#' @export
project_logistic <- function(fs_ptr, grid_ptrs, feature_names) {
  obj <- ffi_project_logistic(
    .resolve_model_ptr(fs_ptr),
    .extract_grid_ptrs(grid_ptrs),
    as.character(feature_names)
  )
  .tag_extptr(obj)
}

#' Extract Java-Compatible Raw Predictions at Sample Locations (Low-Level)
#'
#' Gets Java Maxent raw scores (`min(1, exp(lp - lpNorm) / densityNorm)`) at
#' specific 0-based grid cell locations.
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param grid_ptrs List of `GridFloat` objects.
#' @param feature_names Character vector of environment variable names.
#' @param rows Integer vector of 0-based row indices.
#' @param cols Integer vector of 0-based column indices.
#' @return Numeric vector of Java raw scores (`NaN` for NODATA cells).
#' @export
extract_predictions_raw <- function(fs_ptr, grid_ptrs, feature_names, rows, cols) {
  ffi_extract_predictions_raw(
    .resolve_model_ptr(fs_ptr),
    .extract_grid_ptrs(grid_ptrs),
    as.character(feature_names),
    as.integer(rows),
    as.integer(cols)
  )
}

#' Project Model onto Grids (Unnormalized Raw Output, Deprecated Low-Level)
#'
#' Applies a trained `FeaturedSpace` model to environmental grids to produce
#' unnormalized raw Gibbs scores `exp(lp - lpNorm)`.
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param grid_ptrs List of `GridFloat` objects.
#' @param feature_names Character vector of environment variable names.
#' @return `GridFloat` object with unnormalized raw prediction scores.
#' @export
project_raw_deprecated <- function(fs_ptr, grid_ptrs, feature_names) {
  obj <- ffi_project_raw_deprecated(
    .resolve_model_ptr(fs_ptr),
    .extract_grid_ptrs(grid_ptrs),
    as.character(feature_names)
  )
  .tag_extptr(obj)
}

#' Project Model onto Grids (Unnormalized Cloglog Output, Deprecated Low-Level)
#'
#' Applies `1 - exp(-x)` to unnormalized Gibbs scores.
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param grid_ptrs List of `GridFloat` objects.
#' @param feature_names Character vector of environment variable names.
#' @return `GridFloat` object with unnormalized cloglog scores in `[0, 1]`.
#' @export
project_cloglog_deprecated <- function(fs_ptr, grid_ptrs, feature_names) {
  obj <- ffi_project_cloglog_deprecated(
    .resolve_model_ptr(fs_ptr),
    .extract_grid_ptrs(grid_ptrs),
    as.character(feature_names)
  )
  .tag_extptr(obj)
}

#' Project Model onto Grids (Unnormalized Logistic Output, Deprecated Low-Level)
#'
#' Applies `x / (1 + x)` to unnormalized Gibbs scores.
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param grid_ptrs List of `GridFloat` objects.
#' @param feature_names Character vector of environment variable names.
#' @return `GridFloat` object with unnormalized logistic scores in `[0, 1]`.
#' @export
project_logistic_deprecated <- function(fs_ptr, grid_ptrs, feature_names) {
  obj <- ffi_project_logistic_deprecated(
    .resolve_model_ptr(fs_ptr),
    .extract_grid_ptrs(grid_ptrs),
    as.character(feature_names)
  )
  .tag_extptr(obj)
}

#' Extract Unnormalized Predictions at Sample Locations (Deprecated Low-Level)
#'
#' Gets unnormalized Gibbs model predictions at specific 0-based grid locations.
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param grid_ptrs List of `GridFloat` objects.
#' @param feature_names Character vector of environment variable names.
#' @param rows Integer vector of 0-based row indices.
#' @param cols Integer vector of 0-based column indices.
#' @return Numeric vector of unnormalized prediction scores (`NaN` for NODATA).
#' @export
extract_predictions_deprecated <- function(fs_ptr, grid_ptrs, feature_names, rows, cols) {
  ffi_extract_predictions_deprecated(
    .resolve_model_ptr(fs_ptr),
    .extract_grid_ptrs(grid_ptrs),
    as.character(feature_names),
    as.integer(rows),
    as.integer(cols)
  )
}

# ============================================================================
# High-Level Model Evaluation & Spatial Projection User API
# ============================================================================

#' Compute AUC (Area Under the ROC Curve)
#'
#' Computes the Wilcoxon-Mann-Whitney AUC statistic from prediction scores
#' at presence and absence sites. Also returns max-Kappa and its threshold.
#'
#' @param presence Numeric vector of prediction scores at presence sites.
#' @param absence Numeric vector of prediction scores at absence sites.
#' @return A named list with elements:
#'   \describe{
#'     \item{auc}{AUC value in `[0, 1]`}
#'     \item{max_kappa}{Best Cohen's Kappa found}
#'     \item{max_kappa_thresh}{Threshold at best Kappa}
#'   }
#' @export
#' @examples
#' result <- maxent_auc(c(0.8, 0.9, 1.0), c(0.1, 0.2, 0.3))
#' result$auc
maxent_auc <- function(presence, absence) {
  eval_auc(as.numeric(presence), as.numeric(absence))
}

#' Compute Pearson Correlation
#'
#' Computes the Pearson correlation coefficient between two numeric vectors.
#'
#' @param x Numeric vector.
#' @param y Numeric vector (same length as `x`).
#' @return Correlation coefficient in `[-1, 1]`.
#' @export
#' @examples
#' maxent_correlation(c(1, 2, 3), c(2, 4, 6))
maxent_correlation <- function(x, y) {
  eval_correlation(as.numeric(x), as.numeric(y))
}

#' Compute Log-Loss
#'
#' Computes the average cross-entropy log-loss from predictions at
#' presence and absence sites.
#'
#' @param presence Numeric vector of prediction scores at presence sites.
#' @param absence Numeric vector of prediction scores at absence sites.
#' @return Average log-loss value (lower is better).
#' @export
#' @examples
#' maxent_logloss(c(0.9, 0.8), c(0.1, 0.2))
maxent_logloss <- function(presence, absence) {
  eval_logloss(as.numeric(presence), as.numeric(absence))
}

#' Compute Mean Squared Error
#'
#' Presence sites contribute `(1 - pred)^2`, absence sites contribute `pred^2`.
#'
#' @param presence Numeric vector of prediction scores at presence sites.
#' @param absence Numeric vector of prediction scores at absence sites.
#' @return Mean squared error.
#' @export
#' @examples
#' maxent_square_error(c(1.0, 1.0), c(0.0, 0.0))
maxent_square_error <- function(presence, absence) {
  eval_square_error(as.numeric(presence), as.numeric(absence))
}

#' Compute Misclassification Rate
#'
#' Fraction of misclassified samples at threshold `0.5`.
#'
#' @param presence Numeric vector of prediction scores at presence sites.
#' @param absence Numeric vector of prediction scores at absence sites.
#' @return Misclassification rate in `[0, 1]`.
#' @export
#' @examples
#' maxent_misclassification(c(0.8, 0.9), c(0.1, 0.2))
maxent_misclassification <- function(presence, absence) {
  eval_misclassification(as.numeric(presence), as.numeric(absence))
}

#' Full Model Evaluation
#'
#' Computes all evaluation metrics at once: AUC, correlation, log-loss,
#' squared error, misclassification, max Kappa, and prevalence.
#'
#' @param presence Numeric vector of prediction scores at presence sites.
#' @param absence Numeric vector of prediction scores at absence sites.
#' @return A named list with:
#'   \describe{
#'     \item{auc}{AUC value}
#'     \item{max_kappa}{Best Cohen's Kappa}
#'     \item{max_kappa_thresh}{Threshold at best Kappa}
#'     \item{correlation}{Pearson correlation with labels}
#'     \item{square_error}{Mean squared error}
#'     \item{logloss}{Cross-entropy log-loss}
#'     \item{misclassification}{Misclassification rate}
#'     \item{prevalence}{Fraction of presence sites}
#'   }
#' @export
#' @examples
#' res <- maxent_evaluate(c(0.9, 0.85, 0.95), c(0.1, 0.15, 0.2))
#' res$auc
maxent_evaluate <- function(presence, absence) {
  eval_model(as.numeric(presence), as.numeric(absence))
}

#' Compute Held-Out IPP Occurrence-Event Log-Likelihood
#'
#' Computes the conditional inhomogeneous Poisson process (IPP) occurrence-event
#' log-likelihood at held-out test occurrences normalized over background
#' quadrature points (Fithian & Hastie 2013):
#' \deqn{\ell_{\mathrm{IPP}} = \sum_{s=1}^{m_{\mathrm{test}}} (\ln \hat{r}(x_s) - \ln Z), \quad Z = \sum_{i=1}^{N} w_i \hat{r}(x_i)}
#' along with the mean per-occurrence event log-likelihood
#' \eqn{\bar{\ell}_{\mathrm{IPP}} = \ell_{\mathrm{IPP}} / m_{\mathrm{test}}} and
#' held-out test gain \eqn{\bar{\ell}_{\mathrm{IPP}} + \ln W} (in nats over a
#' uniform intensity benchmark, where \eqn{W = \sum_i w_i}).
#'
#' Non-negative raw or unnormalized intensity predictions are recommended
#' (the statistic is invariant to any positive multiplicative constant).
#' Exact zeros at held-out presences are clamped to `1e-300` to avoid `-Inf`,
#' and `NA` / `NaN` entries are dropped before evaluation.
#'
#' @param presence Numeric vector of non-negative intensity or raw suitability
#'   predictions at held-out test occurrence sites.
#' @param background Numeric vector of non-negative intensity or raw suitability
#'   predictions at background quadrature points.
#' @param weights Optional numeric vector of non-negative quadrature weights for
#'   `background` (same length as `background`). Defaults to `NULL` (uniform
#'   weights `w_i = 1`).
#' @return A named list with elements:
#'   \describe{
#'     \item{loglik}{Total conditional IPP occurrence-event log-likelihood}
#'     \item{mean_loglik}{Mean per-occurrence event log-likelihood}
#'     \item{test_gain}{Held-out test gain in nats (`mean_loglik + log(sum(weights))`)}
#'     \item{n_presence}{Number of finite held-out presence points evaluated}
#'     \item{n_background}{Number of finite background quadrature points evaluated}
#'   }
#' @export
#' @examples
#' res <- maxent_ipp_loglik(c(0.8, 0.9, 1.2), c(0.1, 0.2, 0.3, 0.5, 0.9))
#' res$test_gain
maxent_ipp_loglik <- function(presence, background, weights = NULL) {
  w <- if (is.null(weights)) NULL else as.double(weights)
  ffi_eval_ipp_loglik(as.double(presence), as.double(background), w)
}

#' Compute Bootstrap Partial ROC (pROC)
#'
#' Computes the Peterson, Papes & Soberon (2008) presence-background bootstrap
#' partial ROC test. In each bootstrap replicate, `round(prop_sample * P)` test
#' presences are sampled with replacement using a deterministic seeded PRNG, and
#' the area under the ROC curve restricted to `sensitivity >= 1 - omission_threshold`
#' is divided by the area under the random diagonal (`y = x`) over the exact same
#' fractional-area domain (`> 1.0` indicates better-than-random performance).
#'
#' @param presence Numeric vector of prediction scores at test presence sites.
#' @param background Numeric vector of prediction scores at background sites.
#' @param omission_threshold Maximum allowed omission error `E` in `(0, 1]`
#'   (default `0.05`, evaluating `sensitivity >= 0.95`).
#' @param n_bootstrap Integer number of bootstrap replicates (`>= 1`, default `500L`).
#' @param prop_sample Numeric proportion of test presences sampled with
#'   replacement per bootstrap replicate in `(0, 1]` (default `0.5`).
#' @param seed Integer PRNG seed for deterministic reproducibility (default `42L`).
#' @return A named list with elements:
#'   \describe{
#'     \item{auc_ratio_mean}{Mean partial ROC AUC ratio across bootstrap replicates}
#'     \item{auc_ratio_sd}{Sample standard deviation of bootstrap AUC ratios}
#'     \item{p_value}{Empirical one-sided p-value (`mean(auc_ratios <= 1.0)`)}
#'     \item{auc_ratios}{Numeric vector of length `n_bootstrap` with per-replicate AUC ratios}
#'   }
#' @export
#' @examples
#' res <- maxent_partial_roc(
#'   presence = seq(0.7, 0.99, length.out = 40),
#'   background = seq(0.0, 1.0, length.out = 500)
#' )
#' res$auc_ratio_mean
maxent_partial_roc <- function(presence,
                               background,
                               omission_threshold = 0.05,
                               n_bootstrap = 500L,
                               prop_sample = 0.5,
                               seed = 42L) {
  if (length(omission_threshold) != 1L || is.na(omission_threshold)) {
    stop("partial_roc: omission_threshold must be in (0, 1]", call. = FALSE)
  }
  if (length(n_bootstrap) != 1L || is.na(n_bootstrap) || as.numeric(n_bootstrap) < 1) {
    stop("partial_roc: n_bootstrap must be >= 1", call. = FALSE)
  }
  if (length(prop_sample) != 1L || is.na(prop_sample)) {
    stop("partial_roc: prop_sample must be in (0, 1]", call. = FALSE)
  }
  if (length(seed) != 1L || is.na(seed)) {
    stop("partial_roc: seed must be a finite integer", call. = FALSE)
  }
  ffi_eval_partial_roc(
    as.double(presence),
    as.double(background),
    as.double(omission_threshold),
    as.integer(n_bootstrap),
    as.double(prop_sample),
    as.integer(seed)
  )
}

#' Compute Threshold-Optimized True Skill Statistic (TSS)
#'
#' Performs an exact \eqn{O((P + A) \log(P + A))} tie-aware threshold sweep to
#' maximize the True Skill Statistic (`TSS = sensitivity + specificity - 1.0`;
#' Allouche, Tsoar & Kadmon 2006), classifying scores `>= threshold` as present.
#'
#' @param presence Numeric vector of prediction scores at presence sites.
#' @param absence Numeric vector of prediction scores at absence/background sites.
#' @return A named list with elements:
#'   \describe{
#'     \item{max_tss}{Maximum True Skill Statistic in `[-1, 1]`}
#'     \item{max_tss_thresh}{Optimal classification threshold achieving `max_tss`}
#'     \item{sensitivity}{Sensitivity (`TP / P`) at `max_tss_thresh`}
#'     \item{specificity}{Specificity (`TN / A`) at `max_tss_thresh`}
#'   }
#' @export
#' @examples
#' res <- maxent_tss(c(0.8, 0.9, 1.0), c(0.1, 0.2, 0.3))
#' res$max_tss
maxent_tss <- function(presence, absence) {
  ffi_eval_tss(as.numeric(presence), as.numeric(absence))
}

#' Project Model onto Grids (Raw Output)
#'
#' Produces Java Maxent `"raw"` scores for every grid cell:
#' \deqn{raw = \min\left(1, \frac{\exp(lp - lpNorm)}{densityNorm}\right)}
#'
#' Matches the raw output of Java Maxent 3.4.4 and \pkg{dismo}.
#'
#' @param model External pointer to a `MaxentFeaturedSpace` object (or result
#'   list containing `$model`).
#' @param env_grids List of `GridFloat` objects.
#' @param feature_names Character vector of environment variable names.
#' @return `GridFloat` object with Java raw scores.
#' @export
#' @seealso [maxent_project_cloglog()], [maxent_project_logistic()],
#'   [maxent_project_rast()]
maxent_project_raw <- function(model, env_grids, feature_names) {
  project_raw(model, env_grids, as.character(feature_names))
}

#' Project Model onto Grids (Cloglog Output)
#'
#' Applies the Java Maxent cloglog transform to grid predictions:
#' \deqn{cloglog = 1 - \exp(-\exp(H) \cdot raw)}
#'
#' where \eqn{H} is the model entropy and \eqn{raw} is the normalized
#' probability. Matches Java Maxent 3.4.4 and \pkg{dismo}.
#'
#' @param model External pointer to a `MaxentFeaturedSpace` object (or result
#'   list containing `$model`).
#' @param env_grids List of `GridFloat` objects.
#' @param feature_names Character vector of environment variable names.
#' @return `GridFloat` object with cloglog scores in `[0, 1]`.
#' @export
#' @seealso [maxent_project_raw()], [maxent_project_logistic()],
#'   [maxent_project_rast()]
maxent_project_cloglog <- function(model, env_grids, feature_names) {
  project_cloglog(model, env_grids, as.character(feature_names))
}

#' Project Model onto Grids (Logistic Output)
#'
#' Applies the Java Maxent logistic transform to grid predictions:
#' \deqn{logistic = \frac{\exp(H) \cdot raw}{1 + \exp(H) \cdot raw}}
#'
#' where \eqn{H} is the model entropy and \eqn{raw} is the normalized
#' probability. Matches Java Maxent 3.4.4 and \pkg{dismo}.
#'
#' @param model External pointer to a `MaxentFeaturedSpace` object (or result
#'   list containing `$model`).
#' @param env_grids List of `GridFloat` objects.
#' @param feature_names Character vector of environment variable names.
#' @return `GridFloat` object with logistic scores in `[0, 1]`.
#' @export
#' @seealso [maxent_project_raw()], [maxent_project_cloglog()],
#'   [maxent_project_rast()]
maxent_project_logistic <- function(model, env_grids, feature_names) {
  project_logistic(model, env_grids, as.character(feature_names))
}

#' Extract Raw Predictions at Sample Locations
#'
#' Gets Java Maxent raw scores at specific 0-based grid cell locations:
#' \deqn{raw = \min\left(1, \frac{\exp(lp - lpNorm)}{densityNorm}\right)}
#'
#' @param model External pointer to a `MaxentFeaturedSpace` object (or result
#'   list containing `$model`).
#' @param env_grids List of `GridFloat` objects.
#' @param feature_names Character vector of environment variable names.
#' @param rows Integer vector of 0-based row indices.
#' @param cols Integer vector of 0-based column indices.
#' @return Numeric vector of Java raw scores (`NaN` for NODATA cells).
#' @export
#' @seealso [maxent_project_raw()]
maxent_extract_predictions_raw <- function(model, env_grids, feature_names, rows, cols) {
  extract_predictions_raw(
    model,
    env_grids,
    as.character(feature_names),
    as.integer(rows),
    as.integer(cols)
  )
}

#' Extract Cloglog Predictions at Sample Locations
#'
#' Gets Java Maxent cloglog scores at specific 0-based grid cell locations:
#' \deqn{cloglog = 1 - \exp(-\exp(H) \cdot raw)}
#'
#' @param model External pointer to a `MaxentFeaturedSpace` object (or result
#'   list containing `$model`).
#' @param env_grids List of `GridFloat` objects.
#' @param feature_names Character vector of environment variable names.
#' @param rows Integer vector of 0-based row indices.
#' @param cols Integer vector of 0-based column indices.
#' @return Numeric vector of cloglog scores in `[0, 1]` (`NaN` for NODATA cells).
#' @export
#' @seealso [maxent_extract_predictions_raw()], [maxent_project_cloglog()]
maxent_extract_predictions_cloglog <- function(model, env_grids, feature_names, rows, cols) {
  fs_ptr <- .resolve_model_ptr(model)
  raw <- maxent_extract_predictions_raw(fs_ptr, env_grids, feature_names, rows, cols)
  h <- maxent_model_entropy(fs_ptr)
  exp_h <- exp(h)
  1.0 - exp(-exp_h * raw)
}

#' Extract Logistic Predictions at Sample Locations
#'
#' Gets Java Maxent logistic scores at specific 0-based grid cell locations:
#' \deqn{logistic = \frac{\exp(H) \cdot raw}{1 + \exp(H) \cdot raw}}
#'
#' @param model External pointer to a `MaxentFeaturedSpace` object (or result
#'   list containing `$model`).
#' @param env_grids List of `GridFloat` objects.
#' @param feature_names Character vector of environment variable names.
#' @param rows Integer vector of 0-based row indices.
#' @param cols Integer vector of 0-based column indices.
#' @return Numeric vector of logistic scores in `[0, 1]` (`NaN` for NODATA cells).
#' @export
#' @seealso [maxent_extract_predictions_raw()], [maxent_project_logistic()]
maxent_extract_predictions_logistic <- function(model, env_grids, feature_names, rows, cols) {
  fs_ptr <- .resolve_model_ptr(model)
  raw <- maxent_extract_predictions_raw(fs_ptr, env_grids, feature_names, rows, cols)
  h <- maxent_model_entropy(fs_ptr)
  exp_h <- exp(h)
  scaled <- exp_h * raw
  scaled / (1.0 + scaled)
}

#' Stream-Project a Trained Maxent Model onto a `MaxentRaster` via Pure-Rust `terrio`
#'
#' Projects a trained `FeaturedSpace` model row-strip by row-strip across a
#' multi-layer `MaxentRaster` (or file paths / `terra::SpatRaster` coercible
#' via [maxent_rast()]) without `GDAL` or `PROJ`. Automatically aligns raster
#' layers by variable name (supporting reordered or superset raster stacks) and
#' optionally writes the single-band prediction directly to GeoTIFF (`.tif`) or
#' ESRI ASCII Grid (`.asc`) via `terrio`.
#'
#' @param model External pointer to a trained `MaxentFeaturedSpace` object (or a
#'   fit result list containing `$model`, e.g. from [maxent_train_terra()]).
#' @param rast A `MaxentRaster`, character vector of raster file paths, numeric
#'   matrix, or `terra::SpatRaster`.
#' @param scale Character prediction scale: `"cloglog"` (default), `"logistic"`,
#'   or `"raw"` (Java Maxent 3.4.4 normalized scales).
#' @param filename Optional output raster path (`.tif` / `.tiff` or `.asc`). If
#'   `NULL` (default), returns an in-memory `MaxentRaster`; otherwise writes to
#'   `filename` via `terrio` and returns a `MaxentRaster` backed by `filename`.
#' @return A single-layer `MaxentRaster` object named after `scale`.
#' @export
maxent_project_rast <- function(model,
                                rast,
                                scale = c("cloglog", "logistic", "raw"),
                                filename = NULL) {
  scale <- match.arg(scale)
  fs_ptr <- .resolve_model_ptr(model)
  mr <- maxent_rast(rast)
  if (is.null(filename) || !nzchar(trimws(as.character(filename)[1L]))) {
    return(ffi_project_rast_memory(fs_ptr, mr, scale))
  }
  out_path <- path.expand(as.character(filename)[1L])
  if (grepl("\\.asc$", out_path, ignore.case = TRUE)) {
    out_mem <- ffi_project_rast_memory(fs_ptr, mr, scale)
    out_mem$write_asc(out_path)
    return(maxent_rast(out_path)$with_names(scale))
  }
  .maxent_project_rast_to_disk(fs_ptr, mr, scale, out_path)$with_names(scale)
}

#' Project Model onto Grids (Raw Output, Deprecated)
#'
#' @param model External pointer to a `MaxentFeaturedSpace` object.
#' @param env_grids List of `GridFloat` objects.
#' @param feature_names Character vector of environment variable names.
#' @return `GridFloat` object with unnormalized raw prediction scores.
#' @keywords internal
maxent_project_raw_deprecated <- function(model, env_grids, feature_names) {
  project_raw_deprecated(model, env_grids, as.character(feature_names))
}

#' Project Model onto Grids (Cloglog Output, Deprecated)
#'
#' @param model External pointer to a `MaxentFeaturedSpace` object.
#' @param env_grids List of `GridFloat` objects.
#' @param feature_names Character vector of environment variable names.
#' @return `GridFloat` object with unnormalized cloglog scores.
#' @keywords internal
maxent_project_cloglog_deprecated <- function(model, env_grids, feature_names) {
  project_cloglog_deprecated(model, env_grids, as.character(feature_names))
}

#' Project Model onto Grids (Logistic Output, Deprecated)
#'
#' @param model External pointer to a `MaxentFeaturedSpace` object.
#' @param env_grids List of `GridFloat` objects.
#' @param feature_names Character vector of environment variable names.
#' @return `GridFloat` object with unnormalized logistic scores.
#' @keywords internal
maxent_project_logistic_deprecated <- function(model, env_grids, feature_names) {
  project_logistic_deprecated(model, env_grids, as.character(feature_names))
}

#' Extract Predictions at Sample Locations (Deprecated)
#'
#' @param model External pointer to a `MaxentFeaturedSpace` object.
#' @param env_grids List of `GridFloat` objects.
#' @param feature_names Character vector of environment variable names.
#' @param rows Integer vector of 0-based row indices.
#' @param cols Integer vector of 0-based column indices.
#' @return Numeric vector of unnormalized prediction scores.
#' @keywords internal
maxent_extract_predictions_deprecated <- function(model, env_grids, feature_names, rows, cols) {
  extract_predictions_deprecated(
    model,
    env_grids,
    as.character(feature_names),
    as.integer(rows),
    as.integer(cols)
  )
}
