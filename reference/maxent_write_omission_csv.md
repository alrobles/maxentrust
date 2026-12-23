# Write an Omission / Threshold CSV

Computes cumulative predictions at all background + presence locations
and derives standard threshold statistics, writing the result to
`<output_dir>/<species>_omission.csv`. The output format mirrors
`density/Runner.java::writeCumulativeIndex()`.

## Usage

``` r
maxent_write_omission_csv(
  model,
  env_grids,
  feature_names,
  presence_rows,
  presence_cols,
  output_dir,
  species,
  test_rows = NULL,
  test_cols = NULL
)
```

## Arguments

- model:

  External pointer to a trained `FeaturedSpace` object.

- env_grids:

  List of external pointers to `GridFloat` objects.

- feature_names:

  Character vector of environmental variable names.

- presence_rows:

  Integer vector of presence row indices (0-based).

- presence_cols:

  Integer vector of presence column indices (0-based).

- output_dir:

  Character: directory for output files.

- species:

  Character: species name (used in the filename).

- test_rows:

  Integer vector of test row indices (0-based) or `NULL` (default).

- test_cols:

  Integer vector of test column indices (0-based) or `NULL` (default).

## Value

Invisibly returns the path to the written CSV file.

## Examples

``` r
g1 <- maxent_grid_from_matrix(matrix(1:9, 3, 3), 0, 0, 1, name = "bio1")
g2 <- maxent_grid_from_matrix(matrix(9:1, 3, 3), 0, 0, 1, name = "bio12")
feats <- maxent_generate_features(list(bio1 = 1:9, bio12 = 9:1), "linear")
fs <- maxent_featured_space(9L, c(6L, 7L, 8L), feats)
maxent_fit(fs, max_iter = 20L)
#> $loss
#> [1] 1.707971
#> 
#> $entropy
#> [1] 1.738947
#> 
#> $iterations
#> [1] 20
#> 
#> $converged
#> [1] FALSE
#> 
#> $lambdas
#> [1]  1.654495 -1.833400
#> 
#> $trajectory
#> [1] iteration loss      entropy   lambda_0  lambda_1 
#> <0 rows> (or 0-length row.names)
#> 
#> $gain
#> [1] 0.4892538
#> 
#> $unregularized_gain
#> [1] 0.740971
#> 
out_dir <- tempfile("mx_om_")
p <- maxent_write_omission_csv(
  fs, list(g1, g2), c("bio1", "bio12"),
  c(2L, 2L, 2L), c(0L, 1L, 2L), output_dir = out_dir, species = "Sp1"
)
file.exists(p)
#> [1] TRUE
unlink(out_dir, recursive = TRUE)
```
