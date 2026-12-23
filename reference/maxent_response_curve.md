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
g1 <- maxent_grid_from_matrix(matrix(1:9, 3, 3), 0, 0, 1, name = "temp")
g2 <- maxent_grid_from_matrix(matrix(9:1, 3, 3), 0, 0, 1, name = "precip")
feats <- maxent_generate_features(list(temp = 1:9, precip = 9:1), "linear")
fs <- maxent_featured_space(9L, c(6L, 7L, 8L), feats)
maxent_fit(fs, max_iter = 20L)
#> $loss
#> [1] 1.707971
#> 
#> $entropy
#> [1] 1.738947
#> 
#> $iterations
#> [1] 20
#> 
#> $converged
#> [1] FALSE
#> 
#> $lambdas
#> [1]  1.654495 -1.833400
#> 
#> $trajectory
#> [1] iteration loss      entropy   lambda_0  lambda_1 
#> <0 rows> (or 0-length row.names)
#> 
#> $gain
#> [1] 0.4892538
#> 
#> $unregularized_gain
#> [1] 0.740971
#> 
maxent_response_curve(
  fs, list(g1, g2), c("temp", "precip"), var_index = 0L, n_steps = 10L
)
#>       value prediction
#> 1  1.000000  0.1451611
#> 2  1.888889  0.1717956
#> 3  2.777778  0.2027098
#> 4  3.666667  0.2383400
#> 5  4.555556  0.2790605
#> 6  5.444444  0.3251291
#> 7  6.333333  0.3766171
#> 8  7.222222  0.4333259
#> 9  8.111111  0.4946964
#> 10 9.000000  0.5597242
```
