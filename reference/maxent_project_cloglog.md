# Project Model onto Grids (Cloglog Output)

Applies the Java Maxent cloglog transform to grid predictions:
\$\$cloglog = 1 - \exp(-\exp(H) \cdot raw)\$\$

## Usage

``` r
maxent_project_cloglog(model, env_grids, feature_names)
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

`GridFloat` object with cloglog scores in `[0, 1]`.

## Details

where \\H\\ is the model entropy and \\raw\\ is the normalized
probability. Matches Java Maxent 3.4.4 and dismo.

## See also

[`maxent_project_raw()`](https://alrobles.github.io/maxentrust/reference/maxent_project_raw.md),
[`maxent_project_logistic()`](https://alrobles.github.io/maxentrust/reference/maxent_project_logistic.md),
[`maxent_project_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_project_rast.md)
