# Train a FeaturedSpace Model (`goodAlpha` Coordinate Sweep)

Runs the legacy sequential `goodAlpha` coordinate-ascent MaxEnt sweep
over all features. For full Java Maxent 3.4.4 `density.Sequential`
optimization, prefer
[`maxent_fit()`](https://alrobles.github.io/maxentrust/reference/maxent_fit.md)
or
[`maxent_sequential_fit()`](https://alrobles.github.io/maxentrust/reference/maxent_sequential_fit.md).

## Usage

``` r
maxent_train(
  fs_ptr,
  max_iter = 500L,
  convergence = 1e-05,
  beta_multiplier = 1,
  min_deviation = 0.001
)
```

## Arguments

- fs_ptr:

  External pointer to a `MaxentFeaturedSpace` object.

- max_iter:

  Maximum number of training iterations (default `500L`).

- convergence:

  Convergence threshold (default `1e-5`).

- beta_multiplier:

  Regularization multiplier (default `1.0`).

- min_deviation:

  Minimum sample deviation floor (default `0.001`).

## Value

Named list with elements: `loss`, `entropy`, `iterations`, `converged`,
and `lambdas`.
