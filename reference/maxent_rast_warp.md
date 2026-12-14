# Reproject and Resample a `MaxentRaster` via Pure-Rust `terrio`

Warps a `MaxentRaster` to a target coordinate reference system (`crs`)
and optional output resolution (`res`) using `terrio::ops::warp::warp`
and `terrio::crs::SpatialRef::parse` with zero `GDAL` or `PROJ` system
libraries.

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
  resolution in target CRS units. If `NULL` (default), resolution is
  chosen automatically.

- method:

  Resampling kernel: `"bilinear"` (default), `"nearest"` / `"near"`,
  `"cubic"`, `"cubicspline"`, `"lanczos"`, `"average"`, `"mode"`,
  `"min"`, `"max"`, `"med"`, `"q1"`, `"q3"`, or `"sum"`.

## Value

A warped `MaxentRaster` object.
