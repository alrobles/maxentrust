# Extract Java-Compatible Raw Predictions at Sample Locations (Low-Level)

Gets Java Maxent raw scores (`min(1, exp(lp - lpNorm) / densityNorm)`)
at specific 0-based grid cell locations.

## Usage

``` r
extract_predictions_raw(fs_ptr, grid_ptrs, feature_names, rows, cols)
```

## Arguments

- fs_ptr:

  External pointer to a `MaxentFeaturedSpace` object.

- grid_ptrs:

  List of `GridFloat` objects.

- feature_names:

  Character vector of environment variable names.

- rows:

  Integer vector of 0-based row indices.

- cols:

  Integer vector of 0-based column indices.

## Value

Numeric vector of Java raw scores (`NaN` for NODATA cells).
