# Fit a Warm-Started Beta-Multiplier Regularization Path

Fits a sequence of MaxEnt models across multiple \\\beta\\-multiplier
regularization strengths on an existing `MaxentFeaturedSpace`. When
`warm_start = TRUE` (default), models are evaluated in descending
`beta_multiplier` order (strongest L1 penalty first), reusing the
converged feature weights \\\hat{\lambda}(\beta\_{t-1})\\ as the
starting state for \\\beta_t \< \beta\_{t-1}\\ to converge to the same
convex optimum in substantially fewer total coordinate-ascent + secant
iterations. Output rows and matrix columns are always returned in the
caller's `beta_multipliers` order.

## Usage

``` r
maxent_regularization_path(
  featured_space,
  beta_multipliers = c(4, 2, 1.5, 1, 0.75, 0.5),
  max_iter = 500L,
  convergence = 1e-05,
  min_deviation = 0.001,
  warm_start = TRUE
)
```

## Arguments

- featured_space:

  External pointer to a `MaxentFeaturedSpace` object.

- beta_multipliers:

  Numeric vector of non-negative regularization multipliers (default
  `c(4.0, 2.0, 1.5, 1.0, 0.75, 0.5)`).

- max_iter:

  Integer maximum iterations per step (default `500L`).

- convergence:

  Numeric per-20-iteration convergence threshold (default `1e-5`).

- min_deviation:

  Minimum sample-deviation floor (default `0.001`).

- warm_start:

  Logical; when `TRUE` (default), warm-starts along descending
  `beta_multipliers`. When `FALSE`, cold-starts every step from
  \\\lambda = 0\\.

## Value

Named list with:

- summary:

  A `data.frame` with columns `beta_multiplier`, `loss`, `unreg_loss`,
  `entropy`, `iterations`, `converged`, and `n_active_features`.

- lambdas:

  Numeric matrix of dimension `[num_features x n_betas]` with `rownames`
  set to the feature names.

## Examples

``` r
env <- list(bio1 = seq(0, 1, length.out = 80), bio12 = sin(seq(0, 3, length.out = 80)))
feats <- maxent_generate_features(env, types = c("linear", "quadratic"))
fs <- maxent_featured_space(80L, 60:79, feats)
path <- maxent_regularization_path(fs, beta_multipliers = c(4.0, 2.0, 1.0))
path$summary
#>   beta_multiplier     loss unreg_loss  entropy iterations converged
#> 1               4 3.721315   3.386294 3.721315         61      TRUE
#> 2               2 3.535208   3.328403 3.535208         41      TRUE
#> 3               1 3.425630   3.309453 3.425630         41      TRUE
#>   n_active_features
#> 1                 1
#> 2                 1
#> 3                 1
```
