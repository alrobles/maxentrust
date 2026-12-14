# Extract Unnormalized Predictions at Sample Locations (Deprecated Low-Level)

Gets unnormalized Gibbs model predictions at specific 0-based grid
locations.

## Usage

``` r
extract_predictions_deprecated(fs_ptr, grid_ptrs, feature_names, rows, cols)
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

Numeric vector of unnormalized prediction scores (`NaN` for NODATA).
