# Project Model onto Grids (Java-Compatible Logistic Output, Low-Level)

Applies the Java Maxent logistic formula
`(exp(H) * raw) / (1 + exp(H) * raw)`.

## Usage

``` r
project_logistic(fs_ptr, grid_ptrs, feature_names)
```

## Arguments

- fs_ptr:

  External pointer to a `MaxentFeaturedSpace` object.

- grid_ptrs:

  List of `GridFloat` objects.

- feature_names:

  Character vector of environment variable names.

## Value

`GridFloat` object with Java logistic scores in `[0, 1]`.
