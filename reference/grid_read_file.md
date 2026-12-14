# Read a Grid from File (Auto-Detect Format via Native ASC or `terrio`)

Supports ESRI ASCII (`.asc`) natively and single-band GeoTIFF (`.tif`),
Cloud Optimized GeoTIFF, BIL, and VRT via pure-Rust `terrio`.

## Usage

``` r
grid_read_file(filename)
```

## Arguments

- filename:

  Path to the grid file.

## Value

External-pointer `GridFloat` object.
