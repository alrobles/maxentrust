# Compute Response Curve with Fixed Values

Like
[`maxent_response_curve()`](https://alrobles.github.io/maxentrust/reference/maxent_response_curve.md)
but the user supplies explicit fixed values for the non-target
variables. Applies the Java Maxent cloglog transform, matching the
output of Java Maxent and dismo: \$\$\mathrm{cloglog} = 1 -
\exp(-\exp(H) \cdot \mathrm{raw})\$\$

## Usage

``` r
maxent_response_curve_fixed(
  model,
  fixed_values,
  feature_names,
  var_index,
  var_min,
  var_max,
  n_steps = 100L
)
```

## Arguments

- model:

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

## See also

[`maxent_response_curve()`](https://alrobles.github.io/maxentrust/reference/maxent_response_curve.md)
