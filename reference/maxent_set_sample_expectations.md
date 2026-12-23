# Set Sample Expectations for a FeaturedSpace

Computes empirical occurrence sample expectations and regularization
deviation bounds for each feature.

## Usage

``` r
maxent_set_sample_expectations(
  fs_ptr,
  beta_multiplier = 1,
  min_deviation = 0.001,
  reg_schedule = getOption("maxentrust.reg_schedule", "uniform")
)
```

## Arguments

- fs_ptr:

  External pointer to a `MaxentFeaturedSpace` object.

- beta_multiplier:

  Regularization multiplier (default `1.0`).

- min_deviation:

  Minimum sample deviation floor (default `0.001`).

- reg_schedule:

  Character: regularization schedule, `"uniform"` (default) or `"java"`
  (Phillips & Dudik 2008 Table I sample-size-dependent schedule).

## Value

Invisibly returns `NULL`.
