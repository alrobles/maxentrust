# Compute Variable Ranges from Grids (Low-Level)

Scans all valid cells to determine `min` and `max` of each environmental
variable grid.

## Usage

``` r
compute_variable_ranges(grid_ptrs)
```

## Arguments

- grid_ptrs:

  List of `GridFloat` objects.

## Value

A `data.frame` with columns `min` and `max`.
