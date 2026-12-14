# Extract Raw Predictions at Sample Locations

Gets Java Maxent raw scores at specific 0-based grid cell locations:
\$\$raw = \min\left(1, \frac{\exp(lp - lpNorm)}{densityNorm}\right)\$\$

## Usage

``` r
maxent_extract_predictions_raw(model, env_grids, feature_names, rows, cols)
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

Numeric vector of Java raw scores (`NaN` for NODATA cells).

## See also

[`maxent_project_raw()`](https://alrobles.github.io/maxentrust/reference/maxent_project_raw.md)
