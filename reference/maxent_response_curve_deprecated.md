# Compute Marginal Response Curve (Deprecated Internal)

Compute Marginal Response Curve (Deprecated Internal)

## Usage

``` r
maxent_response_curve_deprecated(
  model,
  env_grids,
  feature_names,
  var_index,
  n_steps = 100L
)
```

## Arguments

- model:

  External pointer to a `MaxentFeaturedSpace` object.

- env_grids:

  List of `GridFloat` objects or a `MaxentRaster` object.

- feature_names:

  Character vector of environmental variable names.

- var_index:

  0-based index of the variable to vary.

- n_steps:

  Number of steps across the variable range (default `100L`).

## Value

A `data.frame` with columns `value` and `prediction`.
