# Compute MESS (Multivariate Environmental Similarity Surface) (Low-Level)

Measures how similar each cell is to the training environment using
sorted empirical CDF lookup (`upper_bound`). Negative values indicate
novel (non-analog) conditions.

## Usage

``` r
compute_mess(grid_ptrs, reference_values, feature_names)
```

## Arguments

- grid_ptrs:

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

  `GridFloat` object with 1-based Most Dissimilar Variable (`MoD`) index
