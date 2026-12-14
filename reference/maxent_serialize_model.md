# Serialize a Fitted MaxEnt Model to a Raw Byte Vector

Encodes the fitted model parameters, feature specifications,
knots/bounds, normalizers, entropy, and feature contributions into a
compact deterministic little-endian `MXRS\x01` `raw` vector suitable for
cross-session persistence. Note that fitted `MaxentFeaturedSpace`
pointers also carry an embedded `"maxentrust_raw"` attribute so
[`base::saveRDS()`](https://rdrr.io/r/base/readRDS.html) and
[`base::readRDS()`](https://rdrr.io/r/base/readRDS.html) work
transparently without manual serialization calls.

## Usage

``` r
maxent_serialize_model(featured_space)
```

## Arguments

- featured_space:

  External pointer to a `MaxentFeaturedSpace` object (or a fit/run
  result list containing `$model`).

## Value

A `raw` vector containing the serialized `MXRS\x01` model state.

## See also

[`maxent_unserialize_model()`](https://alrobles.github.io/maxentrust/reference/maxent_unserialize_model.md)
