# Project Model onto Grids (Logistic Output, Deprecated)

Project Model onto Grids (Logistic Output, Deprecated)

## Usage

``` r
maxent_project_logistic_deprecated(model, env_grids, feature_names)
```

## Arguments

- model:

  External pointer to a `MaxentFeaturedSpace` object.

- env_grids:

  List of `GridFloat` objects.

- feature_names:

  Character vector of environment variable names.

## Value

`GridFloat` object with unnormalized logistic scores.
