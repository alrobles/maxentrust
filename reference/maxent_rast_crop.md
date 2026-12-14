# Crop a `MaxentRaster` to a Bounding Box via Pure-Rust `terrio`

Subsets a `MaxentRaster` (using streaming window reads for file-backed
rasters) to `[xmin, xmax] x [ymin, ymax]` without `GDAL` or `terra`.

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
  `xmax`, `ymin`, `ymax`, a `MaxentRaster`, or a
  [`terra::SpatExtent`](https://rspatial.github.io/terra/reference/SpatExtent-class.html)
  /
  [`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html).

## Value

A cropped `MaxentRaster` object.
