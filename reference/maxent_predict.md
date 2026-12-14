# Predict with a Trained FeaturedSpace Model (Low-Level)

Computes unnormalized raw Gibbs distribution scores `exp(lp - lpNorm)`
for pre-evaluated feature values.

## Usage

``` r
maxent_predict(fs_ptr, new_data)
```

## Arguments

- fs_ptr:

  External pointer to a trained `MaxentFeaturedSpace` object.

- new_data:

  Numeric matrix with one row per new point and one column per feature
  (values must be pre-evaluated).

## Value

Numeric vector of unnormalized raw Gibbs scores.
