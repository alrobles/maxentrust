# Compute MESS from Min/Max Ranges (Low-Level)

Simplified MESS using only `[var_mins, var_maxs]` of reference data.

## Usage

``` r
compute_mess_range(grid_ptrs, var_mins, var_maxs)
```

## Arguments

- grid_ptrs:

  List of `GridFloat` objects.

- var_mins:

  Numeric vector of minimum reference values.

- var_maxs:

  Numeric vector of maximum reference values.

## Value

A named list with `mess_grid` and `mod_grid` (`GridFloat` objects).
