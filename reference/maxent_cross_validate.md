# Cross-Validation for Maxent Models

Splits occurrence data into `k` folds and trains one model per fold
using the remaining folds for training and the held-out fold for
testing. Mirrors Java Maxent's `SampleSet.splitForCV()`. When `seed` is
supplied, fold permutation uses a deterministic Rust PRNG so the
caller's `.Random.seed` is left untouched.

## Usage

``` r
maxent_cross_validate(
  env_vals,
  sample_indices,
  num_points,
  k = 5L,
  types = c("linear", "quadratic", "hinge"),
  n_hinges = 15L,
  max_iter = 500L,
  seed = 42L,
  categorical = NULL,
  bias_weights = NULL
)
```

## Arguments

- env_vals:

  Named list of numeric vectors (one per environmental variable, length
  = total points: background + occurrences).

- sample_indices:

  Integer vector: 0-based indices of occurrence samples within
  `env_vals`.

- num_points:

  Integer: total number of points (background + occurrences).

- k:

  Integer: number of folds (default `5L`).

- types:

  Character vector of feature types (default
  `c("linear", "quadratic", "hinge")`).

- n_hinges:

  Integer: number of hinge knots (default `15L`).

- max_iter:

  Integer: maximum training iterations (default `500L`).

- seed:

  Integer or `NULL`: random seed for fold assignment (default `42L`).
  Pass `NULL` to use the active RNG stream without resetting seed.

- categorical:

  Character vector of variable names that are categorical (default
  `NULL`).

- bias_weights:

  Optional numeric vector of per-point bias weights (default `NULL`).

## Value

A named list with:

- fold_results:

  A list of per-fold result lists, each containing `fold`, `train_gain`,
  `n_train`, `n_test`, and `lambdas`.

- summary:

  A `data.frame` with per-fold and overall mean statistics.

## Examples

``` r
env <- list(
  temp = seq(10, 25, length.out = 30),
  precip = seq(200, 800, length.out = 30)
)
cv <- maxent_cross_validate(
  env, sample_indices = 20:29,
  num_points = 30L, k = 3L, types = "linear", max_iter = 20L
)
cv$summary
#>   fold train_gain test_gain test_auc statistic
#> 1    1  0.4686330 0.8433842        1      fold
#> 2    2  0.6580757 0.5916076        1      fold
#> 3    3  0.6269750 0.7399876        1      fold
#> 4   NA  0.5845612 0.7249931        1      mean
```
