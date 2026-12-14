# Compute Unnormalized Marginal Response Curve (Deprecated Low-Level)

Varies one environmental variable from its grid minimum to maximum while
holding others at their mean value, applying the unnormalized cloglog
transform `1 - exp(-exp(lp - lp_norm))`.

## Usage

``` r
compute_response_curve_deprecated(
  fs_ptr,
  grid_ptrs,
  feature_names,
  var_index,
  n_steps = 100L
)
```

## Arguments

- fs_ptr:

  External pointer to a `MaxentFeaturedSpace` object.

- grid_ptrs:

  List of `GridFloat` objects or a `MaxentRaster` object.

- feature_names:

  Character vector of environmental variable names.

- var_index:

  0-based index of the variable to vary.

- n_steps:

  Number of steps across the variable range (default `100L`).

## Value

A `data.frame` with columns `value` and `prediction`.
