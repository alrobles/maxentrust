# Project Model onto Grids (Java-Compatible Cloglog Output, Low-Level)

Applies the Java Maxent cloglog formula `1 - exp(-exp(H) * raw)`.

## Usage

``` r
project_cloglog(fs_ptr, grid_ptrs, feature_names)
```

## Arguments

- fs_ptr:

  External pointer to a `MaxentFeaturedSpace` object.

- grid_ptrs:

  List of `GridFloat` objects.

- feature_names:

  Character vector of environment variable names.

## Value

`GridFloat` object with Java cloglog scores in `[0, 1]`.
