# Write a `MaxentRaster` to ESRI ASCII Grid or GeoTIFF

Writes `.asc` natively in pure Rust, and `.tif` / `.tiff` (or other
GDAL-free formats) via `terrio::tr_write_raster()` (or
[`terra::writeRaster()`](https://rspatial.github.io/terra/reference/writeRaster.html)).

## Usage

``` r
maxent_write_rast(r, filename)
```

## Arguments

- r:

  A `MaxentRaster` object.

- filename:

  Output file path ending in `.tif` / `.tiff` or `.asc`.

## Value

Invisibly returns normalized `filename`.

## Examples

``` r
r <- maxent_rast(matrix(1:4, 2, 2), xmin = 0, ymin = 0, res = 1, names = "v1")
tmp <- tempfile(fileext = ".asc")
maxent_write_rast(r, tmp)
unlink(tmp)
```
