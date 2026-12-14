# Parallel Spatial-Block Cross-Validation & Leakage-Free Nested ENMeval

Tunes and evaluates MaxEnt models over a grid of `feature_classes` and
`beta_multipliers` using a zero-copy shared feature matrix, warm-started
descending \\\beta\\-regularization paths per fold, and a CRAN-safe
scoped Rayon thread pool (`_R_CHECK_LIMIT_CORES_` and `OMP_THREAD_LIMIT`
compliant).

## Usage

``` r
maxent_enmeval(
  data,
  sample_indices = NULL,
  xy = NULL,
  folds = NULL,
  k = 5L,
  feature_classes = list("linear", c("linear", "quadratic"), c("linear", "quadratic",
    "hinge")),
  beta_multipliers = c(0.5, 1, 2, 4),
  n_hinges = 15L,
  n_thresholds = 10L,
  categorical = NULL,
  bias_weights = NULL,
  prior_offsets = NULL,
  max_iter = 500L,
  convergence = 1e-05,
  nested = FALSE,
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

- feature_classes:

  List of character vectors specifying candidate feature class
  combinations (e.g.
  `list("linear", c("linear", "quadratic"), c("linear", "quadratic", "hinge"))`
  or compact codes `list("L", "LQ", "LQH")`).

- beta_multipliers:

  Numeric vector of candidate regularization multipliers (default
  `c(0.5, 1.0, 2.0, 4.0)`).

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

- nested:

  Logical; when `TRUE`, runs leakage-free nested spatial CV alongside
  the outer grid search (default `FALSE`).

- n_threads:

  Integer thread count: `1L` (default) runs sequentially on the calling
  thread with zero pool creation; `<= 0L` uses available hardware
  parallelism; `> 1L` creates a scoped Rayon pool (automatically capped
  to `<= 2` under `_R_CHECK_LIMIT_CORES_`).

- seed:

  Integer PRNG seed for deterministic random folds and bootstrap Partial
  ROC (default `42L`).

## Value

A named list containing:

- results:

  Ranked `data.frame` of candidate configurations ordered by highest
  mean `test_ipp_loglik` (tie-broken by highest mean `test_auc`, then
  lowest `n_active_features`).

- fold_results:

  Per-fold `data.frame` across all candidates and folds.

- best:

  Named list with winning `feature_classes`, `fc_code`,
  `beta_multiplier`, summary metrics, and `best_model`.

- best_model:

  Refitted full `MaxentFeaturedSpace` model for the winning
  configuration (with `"maxentrust_raw"` `saveRDS` attribute).

- folds:

  Integer vector of `1..k` fold assignments.

- n_threads_used:

  Effective CRAN-safe thread count used.

- nested_outer_folds:

  When `nested = TRUE`, per-outer-fold `data.frame` of inner-selected
  models and held-out metrics including `p_roc` and `tss` (`NULL` when
  `nested = FALSE`).

- nested_summary:

  When `nested = TRUE`, 2-row (`"mean"`, `"sd"`) summary `data.frame`
  across outer folds (`NULL` when `nested = FALSE`).

## Details

Accepts `data` either as a `data.frame`, `matrix`, or named `list` of
environmental vectors (with 0-based `sample_indices`), or directly as a
pure-Rust `MaxentRaster`, raster file paths (`.tif`/`.asc`), or
[`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html)
with occurrence coordinates `xy` (zero `terra` or `GDAL` required for
`MaxentRaster` / file paths).

When `nested = TRUE`, performs leakage-free nested spatial
cross-validation: for each outer fold \\f \in \\1..k\\\\, an inner fold
split on the outer training occurrences selects the winning
`(feature_classes, beta_multiplier)` strictly by inner-fold
`test_ipp_loglik` (with zero outer-fold leakage), refits on the outer
training occurrences, and scores the untouched outer held-out test
occurrences (including bootstrap Partial ROC).

## Examples

``` r
set.seed(1)
xy_all <- cbind(runif(120, -100, -90), runif(120, 15, 25))
df <- data.frame(bio1 = xy_all[, 1] + 110, bio12 = xy_all[, 2] * 40)
occ_idx <- 90:119
ev <- maxent_enmeval(
  df, sample_indices = occ_idx, xy = xy_all[occ_idx + 1L, ],
  k = 3L, feature_classes = list("linear", c("linear", "quadratic")),
  beta_multipliers = c(1.0, 2.0)
)
ev$results[, c("fc_code", "beta_multiplier", "test_ipp_loglik", "test_auc")]
#>   fc_code beta_multiplier test_ipp_loglik test_auc
#> 1       L               1       -4.787492      0.5
#> 2       L               2       -4.787492      0.5
#> 3      LQ               1       -4.787492      0.5
#> 4      LQ               2       -4.787492      0.5
```
