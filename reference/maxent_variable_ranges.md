# Compute Variable Ranges from Grids

Scans all valid cells in the grids to determine the `[min, max]` range
of each environmental variable.

## Usage

``` r
maxent_variable_ranges(env_grids)
```

## Arguments

- env_grids:

  List of `GridFloat` objects.

## Value

A `data.frame` with columns `min` and `max` (one row per variable).
