# Project Model onto Grids (Unnormalized Cloglog Output, Deprecated Low-Level)

Applies `1 - exp(-x)` to unnormalized Gibbs scores.

## Usage

``` r
project_cloglog_deprecated(fs_ptr, grid_ptrs, feature_names)
```

## Arguments

- fs_ptr:

  External pointer to a `MaxentFeaturedSpace` object.

- grid_ptrs:

  List of `GridFloat` objects.

- feature_names:

  Character vector of environment variable names.

## Value

`GridFloat` object with unnormalized cloglog scores in `[0, 1]`.
