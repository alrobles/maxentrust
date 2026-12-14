# Train a MaxEnt Model

Runs the Java-equivalent sequential coordinate-ascent MaxEnt optimizer
(`density.Sequential`) on a `FeaturedSpace`.

## Usage

``` r
maxent_fit(
  featured_space,
  max_iter = 500L,
  convergence = 1e-05,
  beta_multiplier = 1,
  min_deviation = 0.001
)
```

## Arguments

- featured_space:

  External pointer to a `MaxentFeaturedSpace` object.

- max_iter:

  Maximum number of training iterations (default `500L`).

- convergence:

  Convergence threshold: stop when the per-20-iteration loss improvement
  is below this value (default `1e-5`).

- beta_multiplier:

  Regularization multiplier (default `1.0`).

- min_deviation:

  Minimum sample deviation floor used in regularization (default
  `0.001`).

## Value

Named list with `loss`, `entropy`, `iterations`, `converged`, `lambdas`,
and `trajectory`.
