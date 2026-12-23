#' Train a FeaturedSpace with the Sequential Optimizer (Low-Level)
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param max_iter Maximum number of iterations (default `500L`).
#' @param convergence Convergence threshold on the per-20-iteration loss
#'   improvement (default `1e-5`).
#' @param beta_multiplier Regularization multiplier (default `1.0`).
#' @param min_deviation Minimum sample-deviation floor (default `0.001`).
#' @param parallel_update_frequency Iteration frequency for `doParallelUpdate`
#'   (default `10L`).
#' @param disable_convergence_test Logical; when `TRUE`, runs a fixed
#'   `max_iter` iterations without early stopping.
#' @param trajectory_iterations Integer vector of 1-based iteration indices at
#'   which to capture snapshots.
#' @param reg_schedule Character: regularization schedule, `"uniform"` (default)
#'   or `"java"` (Phillips & Dudik 2008 Table I sample-size-dependent schedule).
#' @return Named list with `loss`, `entropy`, `iterations`, `converged`,
#'   `lambdas`, and `trajectory`.
#' @keywords internal
maxent_sequential_train <- function(
    fs_ptr,
    max_iter = 500L,
    convergence = 1e-5,
    beta_multiplier = 1.0,
    min_deviation = 0.001,
    parallel_update_frequency = 10L,
    disable_convergence_test = FALSE,
    trajectory_iterations = integer(0),
    reg_schedule = getOption("maxentrust.reg_schedule", "uniform")) {
  reg_schedule <- match.arg(reg_schedule, c("uniform", "java"))
  ffi_sequential_train(
    fs_ptr,
    as.integer(max_iter)[1L],
    as.double(convergence)[1L],
    as.double(beta_multiplier)[1L],
    as.double(min_deviation)[1L],
    as.integer(parallel_update_frequency)[1L],
    isTRUE(disable_convergence_test),
    as.integer(trajectory_iterations),
    identical(reg_schedule, "java")
  )
}

#' Train a MaxEnt Model with the Java-Equivalent Sequential Optimizer
#'
#' Runs the full `density.Sequential` optimizer ported from original Java
#' Maxent 3.4.4 on a `FeaturedSpace`: feature selection via `deltaLossBound`,
#' 1-D Newton step with `searchAlpha` line-search fallback, every-10-iteration
#' `doParallelUpdate` secant direction step with undo on loss increase, and
#' optional per-iteration trajectory checkpoint capture.
#'
#' @param featured_space External pointer to a `MaxentFeaturedSpace` object.
#' @param max_iter Maximum number of iterations (default `500L`).
#' @param convergence Convergence threshold on the per-20-iteration loss
#'   improvement (default `1e-5`). Ignored when
#'   `disable_convergence_test = TRUE`.
#' @param beta_multiplier Regularization multiplier (default `1.0`).
#' @param min_deviation Minimum sample-deviation floor used in regularization
#'   (default `0.001`).
#' @param parallel_update_frequency Iteration frequency at which
#'   `doParallelUpdate` runs (default `10L`, matching Java).
#' @param disable_convergence_test Logical: when `TRUE`, runs a fixed
#'   `max_iter` iterations with no early stop (required for deterministic
#'   per-iteration trajectory comparisons against Java goldens). Default `FALSE`.
#' @param trajectory_iterations Integer vector of 1-based iteration indices at
#'   which to capture `(loss, entropy, lambdas)` snapshots. May be empty.
#' @param reg_schedule Character: regularization schedule, `"uniform"` (default)
#'   or `"java"` (Phillips & Dudik 2008 Table I sample-size-dependent schedule).
#' @return Named list with `loss`, `entropy`, `iterations`, `converged`,
#'   `lambdas`, and `trajectory` (a `data.frame` with columns
#'   `iteration, loss, entropy, lambda_0, ..., lambda_{J-1}`).
#' @seealso [maxent_fit()], [maxent_featured_space()].
#' @export
maxent_sequential_fit <- function(
    featured_space,
    max_iter = 500L,
    convergence = 1e-5,
    beta_multiplier = 1.0,
    min_deviation = 0.001,
    parallel_update_frequency = 10L,
    disable_convergence_test = FALSE,
    trajectory_iterations = integer(0),
    reg_schedule = getOption("maxentrust.reg_schedule", "uniform")) {
  reg_schedule <- match.arg(reg_schedule, c("uniform", "java"))
  maxent_sequential_train(
    featured_space,
    as.integer(max_iter),
    as.double(convergence),
    as.double(beta_multiplier),
    as.double(min_deviation),
    as.integer(parallel_update_frequency),
    isTRUE(disable_convergence_test),
    as.integer(trajectory_iterations),
    reg_schedule = reg_schedule
  )
}
