# Train a FeaturedSpace with the Sequential Optimizer (Low-Level)

Train a FeaturedSpace with the Sequential Optimizer (Low-Level)

## Usage

``` r
maxent_sequential_train(
  fs_ptr,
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

- fs_ptr:

  External pointer to a `MaxentFeaturedSpace` object.

- max_iter:

  Maximum number of iterations (default `500L`).

- convergence:

  Convergence threshold on the per-20-iteration loss improvement
  (default `1e-5`).

- beta_multiplier:

  Regularization multiplier (default `1.0`).

- min_deviation:

  Minimum sample-deviation floor (default `0.001`).

- parallel_update_frequency:

  Iteration frequency for `doParallelUpdate` (default `10L`).

- disable_convergence_test:

  Logical; when `TRUE`, runs a fixed `max_iter` iterations without early
  stopping.

- trajectory_iterations:

  Integer vector of 1-based iteration indices at which to capture
  snapshots.

- reg_schedule:

  Character: regularization schedule, `"uniform"` (default) or `"java"`
  (Phillips & Dudik 2008 Table I sample-size-dependent schedule).

## Value

Named list with `loss`, `entropy`, `iterations`, `converged`, `lambdas`,
and `trajectory`.
