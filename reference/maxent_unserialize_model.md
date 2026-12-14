# Unserialize a Fitted MaxEnt Model from a Raw Byte Vector

Reconstructs a live env-only `MaxentFeaturedSpace` external pointer from
a `raw` vector produced by
[`maxent_serialize_model()`](https://alrobles.github.io/maxentrust/reference/maxent_serialize_model.md),
ready immediately for spatial projection, `predict_from_env`, marginal
response curves, variable importance, `.lambdas` export, and model
metadata queries.

## Usage

``` r
maxent_unserialize_model(raw_bytes)
```

## Arguments

- raw_bytes:

  A `raw` vector produced by
  [`maxent_serialize_model()`](https://alrobles.github.io/maxentrust/reference/maxent_serialize_model.md).

## Value

External pointer to a live `MaxentFeaturedSpace` object.

## See also

[`maxent_serialize_model()`](https://alrobles.github.io/maxentrust/reference/maxent_serialize_model.md)
