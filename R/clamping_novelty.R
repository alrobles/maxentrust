# ============================================================================
# Low-Level Environmental Clamping & MESS / MoD Novelty Exports
# ============================================================================

#' Clamp Environmental Grids (Low-Level)
#'
#' Restricts environmental variable values to the training `[min, max]` range.
#' Returns clamped grids and a clamping indicator grid summing absolute deltas.
#'
#' @param grid_ptrs List of `GridFloat` objects.
#' @param var_mins Numeric vector of minimum training values per variable.
#' @param var_maxs Numeric vector of maximum training values per variable.
#' @return A named list with:
#'   \describe{
#'     \item{clamped_grids}{List of clamped `GridFloat` objects}
#'     \item{clamp_grid}{`GridFloat` object with total clamping magnitudes}
#'   }
#' @export
clamp_grids <- function(grid_ptrs, var_mins, var_maxs) {
  res <- ffi_clamp_grids(
    .extract_grid_ptrs(grid_ptrs),
    as.double(var_mins),
    as.double(var_maxs)
  )
  list(
    clamped_grids = lapply(res$clamped_grids, .wrap_grid_ptr),
    clamp_grid = .wrap_grid_ptr(res$clamp_grid)
  )
}

#' Compute Variable Ranges from Grids (Low-Level)
#'
#' Scans all valid cells to determine `min` and `max` of each environmental
#' variable grid.
#'
#' @param grid_ptrs List of `GridFloat` objects.
#' @return A `data.frame` with columns `min` and `max`.
#' @export
compute_variable_ranges <- function(grid_ptrs) {
  ffi_compute_variable_ranges(.extract_grid_ptrs(grid_ptrs))
}

#' Compute MESS (Multivariate Environmental Similarity Surface) (Low-Level)
#'
#' Measures how similar each cell is to the training environment using sorted
#' empirical CDF lookup (`upper_bound`). Negative values indicate novel
#' (non-analog) conditions.
#'
#' @param grid_ptrs List of `GridFloat` objects.
#' @param reference_values List of numeric vectors with reference values for
#'   each variable (e.g. values at training sites).
#' @param feature_names Character vector of variable names.
#' @return A named list with:
#'   \describe{
#'     \item{mess_grid}{`GridFloat` object with MESS values}
#'     \item{mod_grid}{`GridFloat` object with 1-based Most Dissimilar Variable (`MoD`) index}
#'   }
#' @export
compute_mess <- function(grid_ptrs, reference_values, feature_names) {
  if (!is.list(reference_values)) {
    stop("`reference_values` must be a list of numeric vectors.", call. = FALSE)
  }
  refs <- lapply(reference_values, as.double)
  res <- ffi_compute_mess(
    .extract_grid_ptrs(grid_ptrs),
    refs,
    as.character(feature_names)
  )
  list(
    mess_grid = .wrap_grid_ptr(res$mess_grid),
    mod_grid = .wrap_grid_ptr(res$mod_grid)
  )
}

#' Compute MESS from Min/Max Ranges (Low-Level)
#'
#' Simplified MESS using only `[var_mins, var_maxs]` of reference data.
#'
#' @param grid_ptrs List of `GridFloat` objects.
#' @param var_mins Numeric vector of minimum reference values.
#' @param var_maxs Numeric vector of maximum reference values.
#' @return A named list with `mess_grid` and `mod_grid` (`GridFloat` objects).
#' @export
compute_mess_range <- function(grid_ptrs, var_mins, var_maxs) {
  res <- ffi_compute_mess_range(
    .extract_grid_ptrs(grid_ptrs),
    as.double(var_mins),
    as.double(var_maxs)
  )
  list(
    mess_grid = .wrap_grid_ptr(res$mess_grid),
    mod_grid = .wrap_grid_ptr(res$mod_grid)
  )
}

# ============================================================================
# High-Level Environmental Clamping & MESS / MoD Novelty User API
# ============================================================================

#' Clamp Environmental Grids
#'
#' Restricts environmental variable values to the range observed during
#' training. Values below `min` are set to `min`, values above `max` are set to
#' `max`. A clamping grid records the total absolute clamping at each cell.
#'
#' @param env_grids List of `GridFloat` objects.
#' @param var_mins Numeric vector of minimum training values per variable.
#' @param var_maxs Numeric vector of maximum training values per variable.
#' @return A named list with:
#'   \describe{
#'     \item{clamped_grids}{List of clamped `GridFloat` objects}
#'     \item{clamp_grid}{`GridFloat` object recording clamping magnitudes}
#'   }
#' @export
#' @examples
#' g1 <- maxent_grid_from_matrix(matrix(c(0, 10, 20, 40), 2, 2), 0, 0, 1, name = "bio1")
#' g2 <- maxent_grid_from_matrix(matrix(c(10, 100, 150, 300), 2, 2), 0, 0, 1, name = "bio12")
#' result <- maxent_clamp(list(g1, g2), c(5, 50), c(30, 200))
#' maxent_grid_to_matrix(result$clamp_grid)
maxent_clamp <- function(env_grids, var_mins, var_maxs) {
  clamp_grids(env_grids, as.numeric(var_mins), as.numeric(var_maxs))
}

#' Compute Variable Ranges from Grids
#'
#' Scans all valid cells in the grids to determine the `[min, max]` range
#' of each environmental variable.
#'
#' @param env_grids List of `GridFloat` objects.
#' @return A `data.frame` with columns `min` and `max` (one row per variable).
#' @export
maxent_variable_ranges <- function(env_grids) {
  compute_variable_ranges(env_grids)
}

#' Compute MESS (Multivariate Environmental Similarity Surface)
#'
#' Measures how similar each cell is to the training environment using the
#' full distribution of reference values (Elith, Kearney & Phillips, 2010).
#' Negative MESS values indicate novel (non-analog) environments.
#'
#' @param env_grids List of `GridFloat` objects.
#' @param reference_values List of numeric vectors with reference values for
#'   each variable (e.g. values at training sites).
#' @param feature_names Character vector of variable names.
#' @return A named list with:
#'   \describe{
#'     \item{mess_grid}{`GridFloat` object with MESS values}
#'     \item{mod_grid}{`GridFloat` object with Most Dissimilar Variable (`MoD`)
#'       index (1-based)}
#'   }
#' @export
#' @examples
#' g1 <- maxent_grid_from_matrix(matrix(c(5, 15, 25, 35), 2, 2), 0, 0, 1, name = "temp")
#' g2 <- maxent_grid_from_matrix(matrix(c(100, 150, 200, 250), 2, 2), 0, 0, 1, name = "precip")
#' result <- maxent_mess(
#'   list(g1, g2),
#'   list(c(10, 15, 20), c(120, 150, 180)),
#'   c("temp", "precip")
#' )
#' maxent_grid_to_matrix(result$mess_grid)
maxent_mess <- function(env_grids, reference_values, feature_names) {
  compute_mess(env_grids, reference_values, as.character(feature_names))
}

#' Compute MESS from Min/Max Ranges
#'
#' Simplified MESS analysis using only the `min` and `max` of the reference data
#' rather than the full empirical distribution.
#'
#' @param env_grids List of `GridFloat` objects.
#' @param var_mins Numeric vector of minimum reference values per variable.
#' @param var_maxs Numeric vector of maximum reference values per variable.
#' @return A named list with `mess_grid` and `mod_grid` (`GridFloat` objects).
#' @export
maxent_mess_range <- function(env_grids, var_mins, var_maxs) {
  compute_mess_range(env_grids, as.numeric(var_mins), as.numeric(var_maxs))
}
