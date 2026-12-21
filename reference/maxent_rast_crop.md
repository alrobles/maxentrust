# Crop a `MaxentRaster` to a Bounding Box

Subsets a `MaxentRaster` (using streaming window reads for stream-backed
rasters) to `[xmin, xmax] x [ymin, ymax]`.

## Usage

``` r
maxent_rast_crop(r, ext)
```

## Arguments

- r:

  A `MaxentRaster` object (or input coercible via
  [`maxent_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_rast.md)).

- ext:

  Numeric vector `c(xmin, xmax, ymin, ymax)`, named list with `xmin`,
  `xmax`, `ymin`, `ymax`, a `MaxentRaster`, a `terrio_rast`, or a
  [`terra::SpatExtent`](https://rspatial.github.io/terra/reference/SpatExtent-class.html)
  /
  [`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html).

## Value

A cropped `MaxentRaster` object.

## Examples

``` r
r <- maxent_rast(matrix(1:16, 4, 4), xmin = 0, ymin = 0, res = 1)
rc <- maxent_rast_crop(r, c(1, 3, 1, 3))
maxent_rast_info(rc)$nrows
#> [1] 2
```
