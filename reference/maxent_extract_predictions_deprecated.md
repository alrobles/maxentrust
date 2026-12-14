# Extract Predictions at Sample Locations (Deprecated)

Extract Predictions at Sample Locations (Deprecated)

## Usage

``` r
maxent_extract_predictions_deprecated(
  model,
  env_grids,
  feature_names,
  rows,
  cols
)
```

## Arguments

- model:

  External pointer to a `MaxentFeaturedSpace` object.

- env_grids:

  List of `GridFloat` objects.

- feature_names:

  Character vector of environment variable names.

- rows:

  Integer vector of 0-based row indices.

- cols:

  Integer vector of 0-based column indices.

## Value

Numeric vector of unnormalized prediction scores.
