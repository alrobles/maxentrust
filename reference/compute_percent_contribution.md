# Compute Percent Contribution (Low-Level)

Computes variable contribution based on the sum of absolute `lambda`
values for features derived from each environmental variable (splitting
`Product` features 50/50 across both source variables).

## Usage

``` r
compute_percent_contribution(
  fs_ptr,
  feature_names,
  method = getOption("maxentrust.contrib_method", "java")
)
```

## Arguments

- fs_ptr:

  External pointer to a `MaxentFeaturedSpace` object.

- feature_names:

  Character vector of base environmental variable names.

- method:

  Character: `"java"` (default, accumulated training gain delta) or
  `"lambda"` (normalized absolute lambda magnitudes).

## Value

A `data.frame` with columns `name` and `contribution`.
