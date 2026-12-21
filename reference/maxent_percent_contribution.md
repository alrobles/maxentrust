# Compute Percent Contribution

Computes variable contribution based on the sum of absolute `lambda`
values for features derived from each variable (`Product` features split
equally across their two source variables). Results sum to 100 percent
(or `0` when all active lambdas are `0`).

## Usage

``` r
maxent_percent_contribution(model, feature_names)
```

## Arguments

- model:

  External pointer to a `MaxentFeaturedSpace` object.

- feature_names:

  Character vector of base variable names.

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
#> [1]  2.7567080 -0.7311878
#> 
#> $trajectory
#> [1] iteration loss      entropy   lambda_0  lambda_1 
#> <0 rows> (or 0-length row.names)
#> 
maxent_percent_contribution(fs, c("temp", "precip"))
#>     name contribution
#> 1   temp     79.03642
#> 2 precip     20.96358
```
