# Project Model onto Grids (Cloglog Output, Deprecated)

Project Model onto Grids (Cloglog Output, Deprecated)

## Usage

``` r
maxent_project_cloglog_deprecated(model, env_grids, feature_names)
```

## Arguments

- model:

  External pointer to a `MaxentFeaturedSpace` object.

- env_grids:

  List of `GridFloat` objects.

- feature_names:

  Character vector of environment variable names.

## Value

`GridFloat` object with unnormalized cloglog scores.
