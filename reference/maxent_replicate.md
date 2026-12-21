# Replicate Runs for Maxent Models

Trains multiple replicate models using either bootstrap sampling or
subsample splitting of occurrence data. Mirrors Java Maxent's
`SampleSet.replicate()` method. When `seed` is supplied, resampling uses
a deterministic Rust PRNG so the caller's `.Random.seed` is left
untouched.

## Usage

``` r
maxent_replicate(
  env_vals,
  sample_indices,
  num_points,
  n_replicates = 5L,
  replicate_type = "bootstrap",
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

  Integer: total number of points.

- n_replicates:

  Integer: number of replicates (default `5L`).

- replicate_type:

  Character: `"bootstrap"` (default) samples with replacement,
  `"subsample"` uses a 75% random subsample.

- types:

  Character vector of feature types (default
  `c("linear", "quadratic", "hinge")`).

- n_hinges:

  Integer: number of hinge knots (default `15L`).

- max_iter:

  Integer: maximum training iterations (default `500L`).

- seed:

  Integer or `NULL`: random seed (default `42L`). Pass `NULL` to use the
  active RNG stream without resetting seed.

- categorical:

  Character vector of variable names that are categorical (default
  `NULL`).

- bias_weights:

  Optional numeric vector of per-point bias weights.

## Value

A named list with:

- replicate_results:

  List of per-replicate result lists.

- summary:

  A `data.frame` with mean and sd statistics.

## Examples

``` r
env <- list(
  temp = seq(10, 25, length.out = 30),
  precip = seq(200, 800, length.out = 30)
)
reps <- maxent_replicate(
  env, sample_indices = 20:29,
  num_points = 30L, n_replicates = 2L, types = "linear", max_iter = 20L
)
reps$summary
#>   statistic train_gain
#> 1      mean 2.64025923
#> 2        sd 0.03125318
```
