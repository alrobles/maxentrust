# Extract Cloglog Predictions at Sample Locations

Gets Java Maxent cloglog scores at specific 0-based grid cell locations:
\$\$cloglog = 1 - \exp(-\exp(H) \cdot raw)\$\$

## Usage

``` r
maxent_extract_predictions_cloglog(model, env_grids, feature_names, rows, cols)
```

## Arguments

- model:

  External pointer to a `MaxentFeaturedSpace` object (or result list
  containing `$model`).

- env_grids:

  List of `GridFloat` objects.

- feature_names:

  Character vector of environment variable names.

- rows:

  Integer vector of 0-based row indices.

- cols:

  Integer vector of 0-based column indices.

## Value

Numeric vector of cloglog scores in `[0, 1]` (`NaN` for NODATA cells).

## See also

[`maxent_extract_predictions_raw()`](https://alrobles.github.io/maxentrust/reference/maxent_extract_predictions_raw.md),
[`maxent_project_cloglog()`](https://alrobles.github.io/maxentrust/reference/maxent_project_cloglog.md)
