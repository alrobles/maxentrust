# Create or Open a Pure-Rust GDAL-Free Raster Stack

Constructs a `MaxentRaster` object backed by the pure-Rust `terrio`
geospatial engine (zero `GDAL` or `PROJ` system dependencies). Accepts
file paths (GeoTIFF, Cloud Optimized GeoTIFF, ESRI ASCII `.asc`, BIL,
VRT), numeric matrices, or an existing
[`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html)
for seamless interoperability.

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
  `MaxentRaster` object, or a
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
