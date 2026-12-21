# Create or Open a Raster Stack (`MaxentRaster`)

Constructs a `MaxentRaster` object backed by pure-Rust
`InMemorySpatialBackend` (with native ESRI ASCII `.asc` I/O) or lazy
streaming over `terrio::terrio_rast` (or
[`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html)).
Accepts file paths (ESRI ASCII `.asc`, plus GeoTIFF / Cloud Optimized
GeoTIFF / BIL / VRT when `terrio` or `terra` is installed), numeric
matrices, `terrio_rast`, `GridFloat`, or
[`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html).

## Usage

``` r
maxent_rast(
  x,
  xmin = 0,
  ymin = 0,
  res = 1,
  crs = "EPSG:4326",
  nodata = -9999,
  names = NULL
)
```

## Arguments

- x:

  Character vector of raster file paths, a numeric `matrix`, a
  `MaxentRaster`, a `terrio_rast`, a `GridFloat`, or a
  [`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html).

- xmin, ymin:

  Numeric lower-left corner coordinates when `x` is a `matrix`.

- res:

  Numeric scalar or length-2 vector `(dx, dy)` of cell resolution when
  `x` is a `matrix`.

- crs:

  Character coordinate reference system string (WKT or authority code
  such as `"EPSG:4326"`) when `x` is a `matrix`.

- nodata:

  Numeric sentinel value used on disk for missing cells.

- names:

  Optional character vector of layer names.

## Value

An external-pointer S3 object of class `"MaxentRaster"`.

## Examples

``` r
m <- matrix(1:6, nrow = 2, ncol = 3, byrow = TRUE)
r <- maxent_rast(m, xmin = -100, ymin = 18, res = 0.5, names = "bio1")
maxent_rast_info(r)$nrows
#> [1] 2
```
