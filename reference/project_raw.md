# Project Model onto Grids (Java-Compatible Raw Output, Low-Level)

Applies a trained `FeaturedSpace` model to produce Java Maxent `"raw"`
scores: `min(1, exp(lp - lpNorm) / densityNorm)`.

## Usage

``` r
project_raw(fs_ptr, grid_ptrs, feature_names)
```

## Arguments

- fs_ptr:

  External pointer to a `MaxentFeaturedSpace` object.

- grid_ptrs:

  List of `GridFloat` objects.

- feature_names:

  Character vector of environment variable names.

## Value

`GridFloat` object with Java raw scores.
