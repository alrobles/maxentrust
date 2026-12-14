# Single-Configuration Spatial Cross-Validation for MaxEnt

Convenience wrapper around
[`maxent_enmeval()`](https://alrobles.github.io/maxentrust/reference/maxent_enmeval.md)
evaluating a single feature class set `types` and scalar
`beta_multiplier` across `k` spatial (or user-supplied / random) folds
on the CRAN-safe scoped Rayon engine.

## Usage

``` r
maxent_spatial_cv(
  data,
  sample_indices = NULL,
  xy = NULL,
  folds = NULL,
  k = 5L,
  types = c("linear", "quadratic", "hinge"),
  beta_multiplier = 1,
  n_hinges = 15L,
  n_thresholds = 10L,
  categorical = NULL,
  bias_weights = NULL,
  prior_offsets = NULL,
  max_iter = 500L,
  convergence = 1e-05,
  n_threads = 1L,
  seed = 42L
)
```

## Arguments

- data:

  Environmental dataset: a `data.frame`, `matrix`, or named `list` of
  numeric vectors (length `N`), OR a `MaxentRaster`, character vector of
  raster paths, or
  [`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html).

- sample_indices:

  Integer vector of 0-based occurrence indices into `data` (optional
  when `data` is a raster and `xy` is supplied).

- xy:

  Optional 2-column occurrence coordinate `matrix` or `data.frame`
  `(x/lon, y/lat)` used for automatic spatial block partitioning (and
  raster extraction when `data` is a raster).

- folds:

  Optional integer vector of pre-computed fold assignments in `1..k` of
  length `m` (overrides automatic spatial/random fold generation).

- k:

  Integer number of cross-validation folds (`>= 2`, default `5L`).

- types:

  Character vector of feature types (default
  `c("linear", "quadratic", "hinge")`).

- beta_multiplier:

  Scalar non-negative regularization multiplier (default `1.0`).

- n_hinges:

  Integer number of hinge knots per variable (default `15L`).

- n_thresholds:

  Integer number of threshold knots per variable (default `10L`).

- categorical:

  Optional character vector of categorical variable names.

- bias_weights:

  Optional numeric vector of non-negative background quadrature / bias
  weights (length `N`).

- prior_offsets:

  Optional numeric vector of per-point prior log-offsets (length `N`).

- max_iter:

  Integer maximum optimizer iterations (default `500L`).

- convergence:

  Numeric convergence threshold (default `1e-5`).

- n_threads:

  Integer thread count: `1L` (default) runs sequentially on the calling
  thread with zero pool creation; `<= 0L` uses available hardware
  parallelism; `> 1L` creates a scoped Rayon pool (automatically capped
  to `<= 2` under `_R_CHECK_LIMIT_CORES_`).

- seed:

  Integer PRNG seed for deterministic random folds and bootstrap Partial
  ROC (default `42L`).

## Value

Same list structure as
[`maxent_enmeval()`](https://alrobles.github.io/maxentrust/reference/maxent_enmeval.md)
(`results`, `fold_results`, `best`, `best_model`, `folds`,
`n_threads_used`).

## See also

[`maxent_enmeval()`](https://alrobles.github.io/maxentrust/reference/maxent_enmeval.md),
[`maxent_spatial_blocks()`](https://alrobles.github.io/maxentrust/reference/maxent_spatial_blocks.md),
[`maxent_regularization_path()`](https://alrobles.github.io/maxentrust/reference/maxent_regularization_path.md)

## Examples

``` r
set.seed(1)
xy_all <- cbind(runif(100, -100, -90), runif(100, 15, 25))
df <- data.frame(bio1 = xy_all[, 1] + 110, bio12 = xy_all[, 2] * 40)
cv <- maxent_spatial_cv(df, sample_indices = 80:99, xy = xy_all[81:100, ], k = 4L)
cv$results
#>          feature_classes fc_code beta_multiplier test_ipp_loglik
#> 1 linear+quadratic+hinge     LQH               1       -5.000587
#>   test_ipp_loglik_sd  test_gain test_gain_sd  test_auc test_auc_sd  test_tss
#> 1          0.5256549 -0.3954166    0.5256549 0.4119167   0.1350866 0.1508333
#>   test_tss_sd omission_10pct omission_10pct_sd omission_min omission_min_sd
#> 1  0.05927806           0.45         0.3584948         0.25       0.3191424
#>   n_active_features mean_fold_active_features full_loss full_entropy
#> 1                 5                       4.5  4.533267     4.533267
#>   full_iterations
#> 1              81
```
