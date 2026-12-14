# Compute Marginal Response Curve

Generates a response curve by varying one environmental variable from
its minimum to maximum value while holding all other variables at their
mean. Applies the Java Maxent cloglog transform, matching the output of
Java Maxent and dismo: \$\$\mathrm{cloglog} = 1 - \exp(-\exp(H) \cdot
\mathrm{raw})\$\$

## Usage

``` r
maxent_response_curve(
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

A `data.frame` with columns:

- value:

  Environmental variable value

- prediction:

  Cloglog-transformed prediction

## See also

[`maxent_response_curve_fixed()`](https://alrobles.github.io/maxentrust/reference/maxent_response_curve_fixed.md)

## Examples

``` r
if (FALSE) { # \dontrun{
curve <- maxent_response_curve(
  model, list(g1, g2), c("temp", "precip"), var_index = 0
)
} # }
```
