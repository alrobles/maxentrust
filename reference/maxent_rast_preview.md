# Generate a Downsampled Overview / Thumbnail Preview of a `MaxentRaster`

Produces a low-resolution preview `MaxentRaster` whose longest dimension
is at most `max_dim` pixels.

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

- method:

  Resampling kernel: `"bilinear"` (default), `"nearest"` / `"near"`,
  `"cubic"`, `"cubicspline"`, `"lanczos"`, `"average"`, `"rms"`, or
  `"mode"`.

## Value

A downsampled `MaxentRaster` object preserving extent, CRS, and layer
names.

## Examples

``` r
r <- maxent_rast(matrix(1:16, 4, 4), xmin = 0, ymin = 0, res = 1)
maxent_rast_info(maxent_rast_preview(r, max_dim = 2L))$ncols
#> [1] 2
```
