# Predict with a Trained MaxEnt Model

Computes raw Gibbs distribution scores for new environmental data using
the feature lambdas stored in the trained `FeaturedSpace`.

## Usage

``` r
maxent_predict_model(featured_space, newdata)
```

## Arguments

- featured_space:

  External pointer to a trained `MaxentFeaturedSpace` object.

- newdata:

  Numeric matrix: one row per new point, one column per feature
  (already-evaluated feature values).

## Value

Numeric vector of raw (unnormalized) prediction scores.
