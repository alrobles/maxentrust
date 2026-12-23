# ============================================================================
# Phase 5: Model Diagnostics — Variable Importance & Response Curves
# ============================================================================

.extract_diagnostic_grid_ptrs <- function(grid_ptrs) {
  if (!is.list(grid_ptrs)) {
    stop(
      "Expected a list of GridFloat objects or a MaxentRaster.",
      call. = FALSE
    )
  }
  lapply(grid_ptrs, function(g) {
    if (inherits(g, "maxentrust::GridFloat")) {
      .savvy_extract_ptr(g, "maxentrust::GridFloat")
    } else if (typeof(g) == "externalptr") {
      g
    } else {
      stop("Expected GridFloat object in env_grids / grid_ptrs.", call. = FALSE)
    }
  })
}

# ============================================================================
# Low-level FFI exports (1:1 maxentcpp parity)
# ============================================================================

#' Compute Permutation Importance (Low-Level)
#'
#' Measures how much each environmental variable contributes to model
#' prediction quality by permuting each variable and measuring the drop in
#' Wilcoxon--Mann--Whitney ROC AUC.
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param grid_ptrs List of `GridFloat` objects or a `MaxentRaster` object.
#' @param feature_names Character vector of environmental variable names.
#' @param presence_rows Integer vector of 0-based presence site row indices.
#' @param presence_cols Integer vector of 0-based presence site column indices.
#' @param absence_rows Integer vector of 0-based absence site row indices.
#' @param absence_cols Integer vector of 0-based absence site column indices.
#' @param seed Random seed for reproducibility (default `42L`).
#' @return A `data.frame` with columns `name` and `permutation_importance`.
#' @export
compute_permutation_importance <- function(
    fs_ptr,
    grid_ptrs,
    feature_names,
    presence_rows,
    presence_cols,
    absence_rows,
    absence_cols,
    seed = 42L) {
  if (inherits(grid_ptrs, "MaxentRaster") || inherits(grid_ptrs, "terrio_rast") || inherits(grid_ptrs, "SpatRaster")) {
    rast <- maxent_rast(grid_ptrs)
    return(ffi_compute_permutation_importance_rast(
      fs_ptr,
      rast,
      as.character(feature_names),
      as.integer(presence_rows),
      as.integer(presence_cols),
      as.integer(absence_rows),
      as.integer(absence_cols),
      as.integer(seed)[1L]
    ))
  }
  ptrs <- .extract_diagnostic_grid_ptrs(grid_ptrs)
  ffi_compute_permutation_importance(
    fs_ptr,
    ptrs,
    as.character(feature_names),
    as.integer(presence_rows),
    as.integer(presence_cols),
    as.integer(absence_rows),
    as.integer(absence_cols),
    as.integer(seed)[1L]
  )
}

#' Compute Percent Contribution (Low-Level)
#'
#' Computes variable contribution based on the sum of absolute `lambda` values
#' for features derived from each environmental variable (splitting `Product`
#' features 50/50 across both source variables).
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param feature_names Character vector of base environmental variable names.
#' @param method Character: `"java"` (default, accumulated training gain delta)
#'   or `"lambda"` (normalized absolute lambda magnitudes).
#' @return A `data.frame` with columns `name` and `contribution`.
#' @export
compute_percent_contribution <- function(
    fs_ptr,
    feature_names,
    method = getOption("maxentrust.contrib_method", "java")) {
  method <- match.arg(method, c("java", "lambda"))
  ffi_compute_percent_contribution(
    fs_ptr,
    as.character(feature_names),
    identical(method, "java")
  )
}

#' Compute Java-Compatible Marginal Response Curve (Low-Level)
#'
#' Varies one environmental variable from its grid minimum to maximum across
#' `n_steps` increments while holding all other variables at their valid-cell
#' grid means, applying the Java Maxent cloglog transform:
#' \deqn{\mathrm{cloglog}_{\mathrm{java}} = 1 - \exp(-\exp(H) \cdot \mathrm{raw}_{\mathrm{java}})}
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param grid_ptrs List of `GridFloat` objects or a `MaxentRaster` object.
#' @param feature_names Character vector of environmental variable names.
#' @param var_index 0-based index of the variable to vary.
#' @param n_steps Number of steps across the variable range (default `100L`).
#' @return A `data.frame` with columns `value` and `prediction`.
#' @export
compute_response_curve <- function(
    fs_ptr,
    grid_ptrs,
    feature_names,
    var_index,
    n_steps = 100L) {
  if (inherits(grid_ptrs, "MaxentRaster") || inherits(grid_ptrs, "terrio_rast") || inherits(grid_ptrs, "SpatRaster")) {
    rast <- maxent_rast(grid_ptrs)
    return(ffi_compute_response_curve_rast(
      fs_ptr,
      rast,
      as.character(feature_names),
      as.integer(var_index)[1L],
      as.integer(n_steps)[1L]
    ))
  }
  ptrs <- .extract_diagnostic_grid_ptrs(grid_ptrs)
  ffi_compute_response_curve(
    fs_ptr,
    ptrs,
    as.character(feature_names),
    as.integer(var_index)[1L],
    as.integer(n_steps)[1L]
  )
}

#' Compute Java-Compatible Response Curve with Fixed Values (Low-Level)
#'
#' Varies one environmental variable from `var_min` to `var_max` across
#' `n_steps` increments while holding non-target variables at `fixed_values`,
#' applying the Java Maxent cloglog transform:
#' \deqn{\mathrm{cloglog}_{\mathrm{java}} = 1 - \exp(-\exp(H) \cdot \mathrm{raw}_{\mathrm{java}})}
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param fixed_values Numeric vector of fixed values for each variable.
#' @param feature_names Character vector of environmental variable names.
#' @param var_index 0-based index of the variable to vary.
#' @param var_min Minimum value of the target variable.
#' @param var_max Maximum value of the target variable.
#' @param n_steps Number of steps (default `100L`).
#' @return A `data.frame` with columns `value` and `prediction`.
#' @export
compute_response_curve_fixed <- function(
    fs_ptr,
    fixed_values,
    feature_names,
    var_index,
    var_min,
    var_max,
    n_steps = 100L) {
  ffi_compute_response_curve_fixed(
    fs_ptr,
    as.double(fixed_values),
    as.character(feature_names),
    as.integer(var_index)[1L],
    as.double(var_min)[1L],
    as.double(var_max)[1L],
    as.integer(n_steps)[1L]
  )
}

#' Compute Unnormalized Marginal Response Curve (Deprecated Low-Level)
#'
#' Varies one environmental variable from its grid minimum to maximum while
#' holding others at their mean value, applying the unnormalized cloglog
#' transform `1 - exp(-exp(lp - lp_norm))`.
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param grid_ptrs List of `GridFloat` objects or a `MaxentRaster` object.
#' @param feature_names Character vector of environmental variable names.
#' @param var_index 0-based index of the variable to vary.
#' @param n_steps Number of steps across the variable range (default `100L`).
#' @return A `data.frame` with columns `value` and `prediction`.
#' @export
compute_response_curve_deprecated <- function(
    fs_ptr,
    grid_ptrs,
    feature_names,
    var_index,
    n_steps = 100L) {
  if (inherits(grid_ptrs, "MaxentRaster") || inherits(grid_ptrs, "terrio_rast") || inherits(grid_ptrs, "SpatRaster")) {
    rast <- maxent_rast(grid_ptrs)
    return(ffi_compute_response_curve_deprecated_rast(
      fs_ptr,
      rast,
      as.character(feature_names),
      as.integer(var_index)[1L],
      as.integer(n_steps)[1L]
    ))
  }
  ptrs <- .extract_diagnostic_grid_ptrs(grid_ptrs)
  ffi_compute_response_curve_deprecated(
    fs_ptr,
    ptrs,
    as.character(feature_names),
    as.integer(var_index)[1L],
    as.integer(n_steps)[1L]
  )
}

#' Compute Unnormalized Response Curve with Fixed Values (Deprecated Low-Level)
#'
#' Varies one variable while holding others at user-specified `fixed_values`,
#' applying the unnormalized cloglog transform `1 - exp(-exp(lp - lp_norm))`.
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param fixed_values Numeric vector of fixed values for each variable.
#' @param feature_names Character vector of environmental variable names.
#' @param var_index 0-based index of the variable to vary.
#' @param var_min Minimum value of the target variable.
#' @param var_max Maximum value of the target variable.
#' @param n_steps Number of steps (default `100L`).
#' @return A `data.frame` with columns `value` and `prediction`.
#' @export
compute_response_curve_fixed_deprecated <- function(
    fs_ptr,
    fixed_values,
    feature_names,
    var_index,
    var_min,
    var_max,
    n_steps = 100L) {
  ffi_compute_response_curve_fixed_deprecated(
    fs_ptr,
    as.double(fixed_values),
    as.character(feature_names),
    as.integer(var_index)[1L],
    as.double(var_min)[1L],
    as.double(var_max)[1L],
    as.integer(n_steps)[1L]
  )
}

# ============================================================================
# High-level R user API (1:1 maxentcpp parity + MaxentRaster support)
# ============================================================================

#' Compute Permutation Importance
#'
#' Measures how much each environmental variable contributes to model
#' prediction quality by permuting each variable separately across presence and
#' absence/background locations and measuring the drop in ROC AUC. Results are
#' normalised so that all importances sum to 100 percent (or `0` if total drop is `0`).
#'
#' @param model External pointer to a `MaxentFeaturedSpace` object.
#' @param env_grids List of `GridFloat` objects or a `MaxentRaster` object.
#' @param feature_names Character vector of environmental variable names,
#'   matching the order of `env_grids`.
#' @param presence_rows Integer vector of presence site row indices (0-based).
#' @param presence_cols Integer vector of presence site column indices (0-based).
#' @param absence_rows Integer vector of absence/background site row indices (0-based).
#' @param absence_cols Integer vector of absence/background site column indices (0-based).
#' @param seed Random seed for reproducibility (default `42L`).
#' @return A `data.frame` with columns:
#'   \describe{
#'     \item{name}{Variable name}
#'     \item{permutation_importance}{Normalised importance (percent)}
#'   }
#' @export
#' @examples
#' g1 <- maxent_grid_from_matrix(matrix(1:9, 3, 3), 0, 0, 1, name = "temp")
#' g2 <- maxent_grid_from_matrix(matrix(9:1, 3, 3), 0, 0, 1, name = "precip")
#' feats <- maxent_generate_features(list(temp = 1:9, precip = 9:1), "linear")
#' fs <- maxent_featured_space(9L, c(6L, 7L, 8L), feats)
#' maxent_fit(fs, max_iter = 20L)
#' maxent_permutation_importance(
#'   fs, list(g1, g2), c("temp", "precip"),
#'   c(2L, 2L, 2L), c(0L, 1L, 2L), c(0L, 0L, 1L), c(0L, 1L, 0L)
#' )
maxent_permutation_importance <- function(
    model,
    env_grids,
    feature_names,
    presence_rows,
    presence_cols,
    absence_rows,
    absence_cols,
    seed = 42L) {
  compute_permutation_importance(
    model,
    env_grids,
    as.character(feature_names),
    as.integer(presence_rows),
    as.integer(presence_cols),
    as.integer(absence_rows),
    as.integer(absence_cols),
    as.integer(seed)
  )
}

#' Compute Percent Contribution
#'
#' Computes variable contribution based on the sum of absolute `lambda` values
#' for features derived from each variable (`Product` features split equally
#' across their two source variables). Results sum to 100 percent (or `0` when all
#' active lambdas are `0`).
#'
#' @param model External pointer to a `MaxentFeaturedSpace` object.
#' @param feature_names Character vector of base variable names.
#' @param method Character: `"java"` (default, accumulated training gain delta)
#'   or `"lambda"` (normalized absolute lambda magnitudes).
#' @return A `data.frame` with columns:
#'   \describe{
#'     \item{name}{Variable name}
#'     \item{contribution}{Percent contribution}
#'   }
#' @export
#' @examples
#' feats <- maxent_generate_features(list(temp = 1:9, precip = 9:1), "linear")
#' fs <- maxent_featured_space(9L, c(6L, 7L, 8L), feats)
#' maxent_fit(fs, max_iter = 20L)
#' maxent_percent_contribution(fs, c("temp", "precip"))
maxent_percent_contribution <- function(
    model,
    feature_names,
    method = getOption("maxentrust.contrib_method", "java")) {
  compute_percent_contribution(model, as.character(feature_names), method = method)
}

#' Compute Marginal Response Curve
#'
#' Generates a response curve by varying one environmental variable from its
#' minimum to maximum value while holding all other variables at their mean.
#' Applies the Java Maxent cloglog transform, matching the output of Java
#' Maxent and \pkg{dismo}:
#' \deqn{\mathrm{cloglog} = 1 - \exp(-\exp(H) \cdot \mathrm{raw})}
#'
#' @param model External pointer to a `MaxentFeaturedSpace` object.
#' @param env_grids List of `GridFloat` objects or a `MaxentRaster` object.
#' @param feature_names Character vector of environmental variable names.
#' @param var_index 0-based index of the variable to vary.
#' @param n_steps Number of steps across the variable range (default `100L`).
#' @return A `data.frame` with columns:
#'   \describe{
#'     \item{value}{Environmental variable value}
#'     \item{prediction}{Cloglog-transformed prediction}
#'   }
#' @export
#' @examples
#' g1 <- maxent_grid_from_matrix(matrix(1:9, 3, 3), 0, 0, 1, name = "temp")
#' g2 <- maxent_grid_from_matrix(matrix(9:1, 3, 3), 0, 0, 1, name = "precip")
#' feats <- maxent_generate_features(list(temp = 1:9, precip = 9:1), "linear")
#' fs <- maxent_featured_space(9L, c(6L, 7L, 8L), feats)
#' maxent_fit(fs, max_iter = 20L)
#' maxent_response_curve(
#'   fs, list(g1, g2), c("temp", "precip"), var_index = 0L, n_steps = 10L
#' )
#' @seealso [maxent_response_curve_fixed()]
maxent_response_curve <- function(
    model,
    env_grids,
    feature_names,
    var_index,
    n_steps = 100L) {
  compute_response_curve(
    model,
    env_grids,
    as.character(feature_names),
    as.integer(var_index),
    as.integer(n_steps)
  )
}

#' Compute Response Curve with Fixed Values
#'
#' Like [maxent_response_curve()] but the user supplies explicit fixed values
#' for the non-target variables. Applies the Java Maxent cloglog transform,
#' matching the output of Java Maxent and \pkg{dismo}:
#' \deqn{\mathrm{cloglog} = 1 - \exp(-\exp(H) \cdot \mathrm{raw})}
#'
#' @param model External pointer to a `MaxentFeaturedSpace` object.
#' @param fixed_values Numeric vector of fixed values for each variable.
#' @param feature_names Character vector of environmental variable names.
#' @param var_index 0-based index of the variable to vary.
#' @param var_min Minimum value of the target variable.
#' @param var_max Maximum value of the target variable.
#' @param n_steps Number of steps (default `100L`).
#' @return A `data.frame` with columns `value` and `prediction`.
#' @export
#' @seealso [maxent_response_curve()]
maxent_response_curve_fixed <- function(
    model,
    fixed_values,
    feature_names,
    var_index,
    var_min,
    var_max,
    n_steps = 100L) {
  compute_response_curve_fixed(
    model,
    as.numeric(fixed_values),
    as.character(feature_names),
    as.integer(var_index),
    as.numeric(var_min),
    as.numeric(var_max),
    as.integer(n_steps)
  )
}

#' Compute Marginal Response Curve (Deprecated Internal)
#'
#' @inheritParams maxent_response_curve
#' @return A `data.frame` with columns `value` and `prediction`.
#' @keywords internal
maxent_response_curve_deprecated <- function(
    model,
    env_grids,
    feature_names,
    var_index,
    n_steps = 100L) {
  compute_response_curve_deprecated(
    model,
    env_grids,
    as.character(feature_names),
    as.integer(var_index),
    as.integer(n_steps)
  )
}

#' Compute Response Curve with Fixed Values (Deprecated Internal)
#'
#' @inheritParams maxent_response_curve_fixed
#' @return A `data.frame` with columns `value` and `prediction`.
#' @keywords internal
maxent_response_curve_fixed_deprecated <- function(
    model,
    fixed_values,
    feature_names,
    var_index,
    var_min,
    var_max,
    n_steps = 100L) {
  compute_response_curve_fixed_deprecated(
    model,
    as.numeric(fixed_values),
    as.character(feature_names),
    as.integer(var_index),
    as.numeric(var_min),
    as.numeric(var_max),
    as.integer(n_steps)
  )
}
