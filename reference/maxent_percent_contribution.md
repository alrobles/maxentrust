# Compute Percent Contribution

Computes variable contribution based on the sum of absolute `lambda`
values for features derived from each variable (`Product` features split
equally across their two source variables). Results sum to 100 percent
(or `0` when all active lambdas are `0`).

## Usage

``` r
maxent_percent_contribution(
  model,
  feature_names,
  method = getOption("maxentrust.contrib_method", "java")
)
```

## Arguments

- model:

  External pointer to a `MaxentFeaturedSpace` object.

- feature_names:

  Character vector of base variable names.

- method:

  Character: `"java"` (default, accumulated training gain delta) or
  `"lambda"` (normalized absolute lambda magnitudes).

## Value

A `data.frame` with columns:

- name:

  Variable name

- contribution:

  Percent contribution

## Examples

``` r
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
maxent_percent_contribution(fs, c("temp", "precip"))
#>     name contribution
#> 1   temp     46.72572
#> 2 precip     53.27428
```
