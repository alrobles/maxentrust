# Reproject and Resample a `MaxentRaster`

Warps a `MaxentRaster` to a target coordinate reference system (`crs`)
and optional output resolution (`res`) using `terrio::tr_warp()` (or
[`terra::project()`](https://rspatial.github.io/terra/reference/project.html)
fallback).

## Usage

``` r
maxent_rast_warp(r, crs, res = NULL, method = "bilinear")
```

## Arguments

- r:

  A `MaxentRaster` object (or input coercible via
  [`maxent_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_rast.md)).

- crs:

  Target CRS string (e.g. `"EPSG:3857"`, `"EPSG:4326"`, PROJ string, or
  WKT).

- res:

  Optional numeric scalar or length-2 vector `c(dx, dy)` of target
  resolution in target CRS units.

- method:

  Resampling kernel: `"bilinear"` (default), `"nearest"` / `"near"`,
  `"cubic"`, `"cubicspline"`, `"lanczos"`, `"average"`, `"mode"`,
  `"min"`, `"max"`, `"med"`, `"q1"`, `"q3"`, or `"sum"`.

## Value

A warped `MaxentRaster` object.

## Examples

``` r
if (requireNamespace("terrio", quietly = TRUE)) {
  r <- maxent_rast(matrix(1:16, 4, 4), xmin = -105, ymin = 19, res = 0.25, crs = "EPSG:4326")
  rw <- maxent_rast_warp(r, "EPSG:3857", res = 25000)
  maxent_rast_info(rw)$res
}
```
