# Clamp Environmental Grids (Low-Level)

Restricts environmental variable values to the training `[min, max]`
range. Returns clamped grids and a clamping indicator grid summing
absolute deltas.

## Usage

``` r
clamp_grids(grid_ptrs, var_mins, var_maxs)
```

## Arguments

- grid_ptrs:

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

  `GridFloat` object with total clamping magnitudes
