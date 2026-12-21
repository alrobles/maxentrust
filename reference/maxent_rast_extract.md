# Extract Raster Values at Coordinates

Extracts cell values across all layers at `(x, y)` coordinates,
optionally transforming input point coordinates from `xy_crs` into the
raster's CRS via `terrio::tr_transform_points()` (or
[`terra::project()`](https://rspatial.github.io/terra/reference/project.html)).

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
  / `sf` / `sfc` / `terrio_vect` object.

- xy_crs:

  Optional CRS string (e.g. `"EPSG:4326"`, `"EPSG:3857"`, PROJ, or WKT)
  describing the coordinate reference system of `xy`.

## Value

Numeric matrix of dimension `nrow(xy) x nlyrs`.

## Examples

``` r
r <- maxent_rast(matrix(1:4, 2, 2, byrow = TRUE), xmin = 0, ymin = 0, res = 1, names = "v1")
maxent_rast_extract(r, cbind(0.5, 1.5))
#>      v1
#> [1,]  1
```
