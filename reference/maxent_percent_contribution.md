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
if (FALSE) { # \dontrun{
contrib <- maxent_percent_contribution(model, c("temp", "precip"))
} # }
```
