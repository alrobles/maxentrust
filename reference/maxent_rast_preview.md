# Generate a Downsampled Overview / Thumbnail Preview of a `MaxentRaster`

Produces a low-resolution preview `MaxentRaster` whose longest dimension
is at most `max_dim` pixels using `terrio::LazyRaster::read_resampled`
(automatically reading Cloud Optimized GeoTIFF internal overview levels
when available without decoding the full-resolution raster).

## Usage

``` r
maxent_rast_preview(r, max_dim = 256L, method = "bilinear")
```

## Arguments

- r:

  A `MaxentRaster` object (or input coercible via
  [`maxent_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_rast.md)).

- max_dim:

  Positive integer maximum width or height in pixels (default `256L`).
  Rasters already smaller than `max_dim` in both dimensions keep their
  native dimensions.

- method:

  Resampling kernel: `"bilinear"` (default), `"nearest"` / `"near"`,
  `"cubic"`, `"cubicspline"`, `"lanczos"`, `"average"`, `"rms"`, or
  `"mode"`.

## Value

A downsampled `MaxentRaster` object preserving extent, CRS, and layer
names.
