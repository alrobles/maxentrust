# Run a Complete Maxent Species Distribution Modelling Workflow

Provides a single high-level entry point that mirrors running the Java
Maxent GUI with one click. Starting from raw environmental grids and
occurrence records, the function:

1.  Reads and validates occurrence records.

2.  Samples background points.

3.  Extracts environmental values and builds features.

4.  Trains the Maxent model.

5.  Projects the model onto the full landscape (cloglog output).

6.  Evaluates model performance (AUC).

7.  Computes percent contribution and permutation importance.

8.  Writes standard output files (lambdas, omission CSV,
    sample-predictions CSV, optional prediction PNG, optional response
    curve and variable-importance PNGs, and `maxentResults.csv`).

9.  Prints a performance summary to the console.

## Usage

``` r
maxent_run(
  species,
  env_grids,
  occ_df,
  output_dir,
  lon_col = "long",
  lat_col = "lat",
  n_background = 10000L,
  types = c("linear", "quadratic", "hinge"),
  n_hinges = 15L,
  max_iter = 500L,
  seed = 42L,
  bias_weights = NULL,
  categorical = NULL,
  nodata_value = -9999,
  response_curves = TRUE,
  pictures = TRUE,
  verbose = TRUE
)
```

## Arguments

- species:

  Character: species name (used in file names and the console report).

- env_grids:

  Environmental layers supplied as: (a) a named or unnamed `list` of
  `GridFloat` objects, (b) a pure-Rust `MaxentRaster`
  ([`maxent_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_rast.md)), (c)
  a `character` vector of `.tif` or `.asc` raster file paths (opened
  without GDAL via `terrio`), or (d) a
  [`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html).

- occ_df:

  A `data.frame` (or CSV path) with occurrence records.

- output_dir:

  Character: directory where all output files are written (created if it
  does not exist).

- lon_col:

  Character: longitude column name in `occ_df` (default `"long"`).

- lat_col:

  Character: latitude column name in `occ_df` (default `"lat"`).

- n_background:

  Integer: number of background points (default `10000L`).

- types:

  Character vector of feature types passed to
  [`maxent_generate_features()`](https://alrobles.github.io/maxentrust/reference/maxent_generate_features.md)
  (default `c("linear", "quadratic", "hinge")`).

- n_hinges:

  Integer: number of hinge knots (default `15L`).

- max_iter:

  Integer: maximum training iterations (default `500L`).

- seed:

  Integer or `NULL`: random seed for background sampling (default
  `42L`). When supplied, sampling uses a deterministic Rust PRNG so the
  caller's `.Random.seed` is left untouched.

- bias_weights:

  Optional numeric vector of per-background-point bias weights. Must
  have length equal to the sampled background count (excluding
  occurrences). Pass `NULL` (default) for uniform background.

- categorical:

  Character vector of variable names that should be treated as
  categorical. Pass `NULL` (default) for all continuous.

- nodata_value:

  Numeric: sentinel value treated as missing data (default `-9999`).
  Samples with this value (or `NA`) in any variable are removed before
  training.

- response_curves:

  Logical: write response curve and variable-importance PNGs (default
  `TRUE`).

- pictures:

  Logical: write prediction map PNG (default `TRUE`).

- verbose:

  Logical: print a performance summary to the console via
  [`maxent_print_results()`](https://alrobles.github.io/maxentrust/reference/maxent_print_results.md)
  (default `TRUE`).

## Value

A named list with:

- model:

  Trained `FeaturedSpace` external pointer.

- fit_result:

  List returned by
  [`maxent_fit()`](https://alrobles.github.io/maxentrust/reference/maxent_fit.md).

- evaluation:

  List returned by
  [`maxent_evaluate()`](https://alrobles.github.io/maxentrust/reference/maxent_evaluate.md).

- contributions:

  `data.frame` of percent contributions.

- permutation_importance:

  `data.frame` of permutation importances.

- output_dir:

  The output directory used.

## Examples

``` r
g1 <- maxent_grid_from_matrix(matrix(1:16, 4, 4), xll = 0, yll = 0, cellsize = 1, name = "bio1")
g2 <- maxent_grid_from_matrix(matrix(16:1, 4, 4), xll = 0, yll = 0, cellsize = 1, name = "bio12")
occ <- data.frame(long = c(0.5, 1.5, 2.5, 3.5, 2.5), lat = c(3.5, 2.5, 1.5, 0.5, 2.5))
out_dir <- tempfile("mx_run_")
result <- maxent_run(
  species = "Example_sp",
  env_grids = list(bio1 = g1, bio12 = g2),
  occ_df = occ,
  output_dir = out_dir,
  n_background = 16L,
  types = "linear",
  max_iter = 20L,
  response_curves = FALSE,
  pictures = FALSE,
  verbose = FALSE
)
result$evaluation$auc
#> [1] 0.5
unlink(out_dir, recursive = TRUE)
```
