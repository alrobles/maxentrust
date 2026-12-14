# Project Model onto Grids (Unnormalized Raw Output, Deprecated Low-Level)

Applies a trained `FeaturedSpace` model to environmental grids to
produce unnormalized raw Gibbs scores `exp(lp - lpNorm)`.

## Usage

``` r
project_raw_deprecated(fs_ptr, grid_ptrs, feature_names)
```

## Arguments

- fs_ptr:

  External pointer to a `MaxentFeaturedSpace` object.

- grid_ptrs:

  List of `GridFloat` objects.

- feature_names:

  Character vector of environment variable names.

## Value

`GridFloat` object with unnormalized raw prediction scores.
