# Extract Raster Values at Coordinates via Pure-Rust `terrio`

Extracts cell values across all layers at `(x, y)` coordinates using
tile-sorted lookups over cached `LazyRaster` handles, optionally
transforming input point coordinates from `xy_crs` into the raster's CRS
on-the-fly via `terrio::crs::Transformer`.

## Usage

``` r
maxent_rast_extract(r, xy, xy_crs = NULL)
```

## Arguments

- r:

  A `MaxentRaster` object (or input coercible via
  [`maxent_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_rast.md)).

- xy:

  Two-column matrix or `data.frame` of `(x, y)` / `(lon, lat)`
  coordinates, or a point
  [`terra::SpatVector`](https://rspatial.github.io/terra/reference/SpatVector-class.html)
  / `sf` / `sfc` object.

- xy_crs:

  Optional CRS string (e.g. `"EPSG:4326"`, `"EPSG:3857"`, PROJ, or WKT)
  describing the coordinate reference system of `xy`. Automatically
  inferred when `xy` is a `SpatVector` or `sf`/`sfc` object and `xy_crs`
  is `NULL`.

## Value

Numeric matrix of dimension `nrow(xy) x nlyrs`.
