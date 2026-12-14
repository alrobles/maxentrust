# Project Model onto Grids (Unnormalized Logistic Output, Deprecated Low-Level)

Applies `x / (1 + x)` to unnormalized Gibbs scores.

## Usage

``` r
project_logistic_deprecated(fs_ptr, grid_ptrs, feature_names)
```

## Arguments

- fs_ptr:

  External pointer to a `MaxentFeaturedSpace` object.

- grid_ptrs:

  List of `GridFloat` objects.

- feature_names:

  Character vector of environment variable names.

## Value

`GridFloat` object with unnormalized logistic scores in `[0, 1]`.
