# Mask (and Crop) a `MaxentRaster` to an Accessible-Area (`M`) Polygon via Pure-Rust `terrio`

Clips and masks a `MaxentRaster` to an accessible calibration region
(`M` in the BAM framework) without `GDAL`, `GEOS`, or `PROJ` system
dependencies. Supports inline WKT (`"POLYGON ((...))"`,
`"MULTIPOLYGON (((...)))"`), inline GeoJSON strings, vector file paths
(`.geojson`, `.json`, `.shp`, `.fgb`, `.kml`, `.gpkg`), or
[`terra::SpatVector`](https://rspatial.github.io/terra/reference/SpatVector-class.html)
/ `sf` polygon objects.

## Usage

``` r
maxent_rast_mask(r, poly, crs = NULL, crop = TRUE, touches = FALSE)
```

## Arguments

- r:

  A `MaxentRaster` object (or input coercible via
  [`maxent_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_rast.md)).

- poly:

  Polygon accessible area (`M`): an inline WKT character string (or
  character vector of WKT polygons), an inline GeoJSON string, a path to
  a vector file, or a
  [`terra::SpatVector`](https://rspatial.github.io/terra/reference/SpatVector-class.html)
  / `sf` / `sfc` / `sfg` object.

- crs:

  Optional CRS string (e.g. `"EPSG:4326"`, `"EPSG:3857"`, WKT) for
  `poly`. When `poly` and `r` have different non-empty CRSes, polygon
  vertices are reprojected into `r`'s CRS via
  `terrio::crs::Transformer`.

- crop:

  Logical: if `TRUE` (default), first window-crops `r` to `poly`'s
  bounding box before rasterizing the mask.

- touches:

  Logical: if `TRUE`, cells touched by polygon edges are kept inside `M`
  (`all_touched = TRUE`); if `FALSE` (default), only cells whose centers
  fall inside `M` are retained.

## Value

A masked (and optionally cropped) `MaxentRaster` object with cells
outside `M` set to `NA` / `nodata`.
