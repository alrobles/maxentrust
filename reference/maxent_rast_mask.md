# Mask (and Crop) a `MaxentRaster` to an Accessible-Area (`M`) Polygon

Clips and masks a `MaxentRaster` to an accessible calibration region
(`M` in the BAM framework) via `terrio` (`tr_vector()`, `tr_to_crs()`,
`tr_rasterize()`) or `terra` fallback.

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
  a vector file, a `terrio_vect`, or a
  [`terra::SpatVector`](https://rspatial.github.io/terra/reference/SpatVector-class.html)
  / `sf` / `sfc` / `sfg` object.

- crs:

  Optional CRS string (e.g. `"EPSG:4326"`, `"EPSG:3857"`, WKT) for
  `poly`.

- crop:

  Logical: if `TRUE` (default), first window-crops `r` to `poly`'s
  bounding box before masking.

- touches:

  Logical: if `TRUE`, cells touched by polygon edges are kept inside `M`
  (`all_touched = TRUE`); if `FALSE` (default), only cells whose centers
  fall inside `M` are retained.

## Value

A masked (and optionally cropped) `MaxentRaster` object with cells
outside `M` set to `NA`.

## Examples

``` r
if (requireNamespace("terrio", quietly = TRUE)) {
  r <- maxent_rast(matrix(1:16, 4, 4), xmin = 0, ymin = 0, res = 1, crs = "EPSG:4326")
  rm <- maxent_rast_mask(r, "POLYGON ((1 1, 3 1, 3 3, 1 3, 1 1))")
  maxent_rast_info(rm)$nrows
}
```
