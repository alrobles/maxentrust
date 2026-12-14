# Compute Java-Compatible Response Curve with Fixed Values (Low-Level)

Varies one environmental variable from `var_min` to `var_max` across
`n_steps` increments while holding non-target variables at
`fixed_values`, applying the Java Maxent cloglog transform:
\$\$\mathrm{cloglog}\_{\mathrm{java}} = 1 - \exp(-\exp(H) \cdot
\mathrm{raw}\_{\mathrm{java}})\$\$

## Usage

``` r
compute_response_curve_fixed(
  fs_ptr,
  fixed_values,
  feature_names,
  var_index,
  var_min,
  var_max,
  n_steps = 100L
)
```

## Arguments

- fs_ptr:

  External pointer to a `MaxentFeaturedSpace` object.

- fixed_values:

  Numeric vector of fixed values for each variable.

- feature_names:

  Character vector of environmental variable names.

- var_index:

  0-based index of the variable to vary.

- var_min:

  Minimum value of the target variable.

- var_max:

  Maximum value of the target variable.

- n_steps:

  Number of steps (default `100L`).

## Value

A `data.frame` with columns `value` and `prediction`.
