# Project Model onto Grids (Raw Output)

Produces Java Maxent `"raw"` scores for every grid cell: \$\$raw =
\min\left(1, \frac{\exp(lp - lpNorm)}{densityNorm}\right)\$\$

## Usage

``` r
maxent_project_raw(model, env_grids, feature_names)
```

## Arguments

- model:

  External pointer to a `MaxentFeaturedSpace` object (or result list
  containing `$model`).

- env_grids:

  List of `GridFloat` objects.

- feature_names:

  Character vector of environment variable names.

## Value

`GridFloat` object with Java raw scores.

## Details

Matches the raw output of Java Maxent 3.4.4 and dismo.

## See also

[`maxent_project_cloglog()`](https://alrobles.github.io/maxentrust/reference/maxent_project_cloglog.md),
[`maxent_project_logistic()`](https://alrobles.github.io/maxentrust/reference/maxent_project_logistic.md),
[`maxent_project_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_project_rast.md)
