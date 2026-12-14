# Read a Grid File (Auto-Detect Format)

Reads a raster grid file. Supports `.asc` (ESRI ASCII Grid) and
single-band GeoTIFF / COG / BIL / VRT via pure-Rust `terrio`.

## Usage

``` r
maxent_read_grid(filename)
```

## Arguments

- filename:

  Character: path to the grid file.

## Value

`GridFloat` object.
