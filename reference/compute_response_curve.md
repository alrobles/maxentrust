# Compute Java-Compatible Marginal Response Curve (Low-Level)

Varies one environmental variable from its grid minimum to maximum
across `n_steps` increments while holding all other variables at their
valid-cell grid means, applying the Java Maxent cloglog transform:
\$\$\mathrm{cloglog}\_{\mathrm{java}} = 1 - \exp(-\exp(H) \cdot
\mathrm{raw}\_{\mathrm{java}})\$\$

## Usage

``` r
compute_response_curve(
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
