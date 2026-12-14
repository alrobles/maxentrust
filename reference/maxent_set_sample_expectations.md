# Set Sample Expectations for a FeaturedSpace

Computes empirical occurrence sample expectations and regularization
deviation bounds for each feature.

## Usage

``` r
maxent_set_sample_expectations(
  fs_ptr,
  beta_multiplier = 1,
  min_deviation = 0.001
)
```

## Arguments

- fs_ptr:

  External pointer to a `MaxentFeaturedSpace` object.

- beta_multiplier:

  Regularization multiplier (default `1.0`).

- min_deviation:

  Minimum sample deviation floor (default `0.001`).

## Value

Invisibly returns `NULL`.
