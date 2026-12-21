# Compute MESS (Multivariate Environmental Similarity Surface)

Measures how similar each cell is to the training environment using the
full distribution of reference values (Elith, Kearney & Phillips, 2010).
Negative MESS values indicate novel (non-analog) environments.

## Usage

``` r
maxent_mess(env_grids, reference_values, feature_names)
```

## Arguments

- env_grids:

  List of `GridFloat` objects.

- reference_values:

  List of numeric vectors with reference values for each variable (e.g.
  values at training sites).

- feature_names:

  Character vector of variable names.

## Value

A named list with:

- mess_grid:

  `GridFloat` object with MESS values

- mod_grid:

  `GridFloat` object with Most Dissimilar Variable (`MoD`) index
  (1-based)

## Examples

``` r
g1 <- maxent_grid_from_matrix(matrix(c(5, 15, 25, 35), 2, 2), 0, 0, 1, name = "temp")
g2 <- maxent_grid_from_matrix(matrix(c(100, 150, 200, 250), 2, 2), 0, 0, 1, name = "precip")
result <- maxent_mess(
  list(g1, g2),
  list(c(10, 15, 20), c(120, 150, 180)),
  c("temp", "precip")
)
maxent_grid_to_matrix(result$mess_grid)
#>           [,1] [,2]
#> [1,] -50.00000  -50
#> [2,]  66.66666 -150
```
