# Compute Permutation Importance

Measures how much each environmental variable contributes to model
prediction quality by permuting each variable separately across presence
and absence/background locations and measuring the drop in ROC AUC.
Results are normalised so that all importances sum to 100 percent (or
`0` if total drop is `0`).

## Usage

``` r
maxent_permutation_importance(
  model,
  env_grids,
  feature_names,
  presence_rows,
  presence_cols,
  absence_rows,
  absence_cols,
  seed = 42L
)
```

## Arguments

- model:

  External pointer to a `MaxentFeaturedSpace` object.

- env_grids:

  List of `GridFloat` objects or a `MaxentRaster` object.

- feature_names:

  Character vector of environmental variable names, matching the order
  of `env_grids`.

- presence_rows:

  Integer vector of presence site row indices (0-based).

- presence_cols:

  Integer vector of presence site column indices (0-based).

- absence_rows:

  Integer vector of absence/background site row indices (0-based).

- absence_cols:

  Integer vector of absence/background site column indices (0-based).

- seed:

  Random seed for reproducibility (default `42L`).

## Value

A `data.frame` with columns:

- name:

  Variable name

- permutation_importance:

  Normalised importance (percent)

## Examples

``` r
g1 <- maxent_grid_from_matrix(matrix(1:9, 3, 3), 0, 0, 1, name = "temp")
g2 <- maxent_grid_from_matrix(matrix(9:1, 3, 3), 0, 0, 1, name = "precip")
feats <- maxent_generate_features(list(temp = 1:9, precip = 9:1), "linear")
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
maxent_permutation_importance(
  fs, list(g1, g2), c("temp", "precip"),
  c(2L, 2L, 2L), c(0L, 1L, 2L), c(0L, 0L, 1L), c(0L, 1L, 0L)
)
#>     name permutation_importance
#> 1   temp                      0
#> 2 precip                      0
```
