# Clamp Environmental Grids

Restricts environmental variable values to the range observed during
training. Values below `min` are set to `min`, values above `max` are
set to `max`. A clamping grid records the total absolute clamping at
each cell.

## Usage

``` r
maxent_clamp(env_grids, var_mins, var_maxs)
```

## Arguments

- env_grids:

  List of `GridFloat` objects.

- var_mins:

  Numeric vector of minimum training values per variable.

- var_maxs:

  Numeric vector of maximum training values per variable.

## Value

A named list with:

- clamped_grids:

  List of clamped `GridFloat` objects

- clamp_grid:

  `GridFloat` object recording clamping magnitudes

## Examples

``` r
g1 <- maxent_grid_from_matrix(matrix(c(0, 10, 20, 40), 2, 2), 0, 0, 1, name = "bio1")
g2 <- maxent_grid_from_matrix(matrix(c(10, 100, 150, 300), 2, 2), 0, 0, 1, name = "bio12")
result <- maxent_clamp(list(g1, g2), c(5, 50), c(30, 200))
maxent_grid_to_matrix(result$clamp_grid)
#>      [,1] [,2]
#> [1,]   45    0
#> [2,]    0  110
```
