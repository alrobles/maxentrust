# Train a MaxEnt Model with the Java-Equivalent Sequential Optimizer

Runs the full `density.Sequential` optimizer ported from original Java
Maxent 3.4.4 on a `FeaturedSpace`: feature selection via
`deltaLossBound`, 1-D Newton step with `searchAlpha` line-search
fallback, every-10-iteration `doParallelUpdate` secant direction step
with undo on loss increase, and optional per-iteration trajectory
checkpoint capture.

## Usage

``` r
maxent_sequential_fit(
  featured_space,
  max_iter = 500L,
  convergence = 1e-05,
  beta_multiplier = 1,
  min_deviation = 0.001,
  parallel_update_frequency = 10L,
  disable_convergence_test = FALSE,
  trajectory_iterations = integer(0),
  reg_schedule = getOption("maxentrust.reg_schedule", "uniform")
)
```

## Arguments

- featured_space:

  External pointer to a `MaxentFeaturedSpace` object.

- max_iter:

  Maximum number of iterations (default `500L`).

- convergence:

  Convergence threshold on the per-20-iteration loss improvement
  (default `1e-5`). Ignored when `disable_convergence_test = TRUE`.

- beta_multiplier:

  Regularization multiplier (default `1.0`).

- min_deviation:

  Minimum sample-deviation floor used in regularization (default
  `0.001`).

- parallel_update_frequency:

  Iteration frequency at which `doParallelUpdate` runs (default `10L`,
  matching Java).

- disable_convergence_test:

  Logical: when `TRUE`, runs a fixed `max_iter` iterations with no early
  stop (required for deterministic per-iteration trajectory comparisons
  against Java goldens). Default `FALSE`.

- trajectory_iterations:

  Integer vector of 1-based iteration indices at which to capture
  `(loss, entropy, lambdas)` snapshots. May be empty.

- reg_schedule:

  Character: regularization schedule, `"uniform"` (default) or `"java"`
  (Phillips & Dudik 2008 Table I sample-size-dependent schedule).

## Value

Named list with `loss`, `entropy`, `iterations`, `converged`, `lambdas`,
and `trajectory` (a `data.frame` with columns
`iteration, loss, entropy, lambda_0, ..., lambda_{J-1}`).

## See also

[`maxent_fit()`](https://alrobles.github.io/maxentrust/reference/maxent_fit.md),
[`maxent_featured_space()`](https://alrobles.github.io/maxentrust/reference/maxent_featured_space.md).
