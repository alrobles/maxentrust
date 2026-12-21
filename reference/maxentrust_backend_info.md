# Return Runtime Metadata for the Compiled Rust and Geospatial Backend

Return Runtime Metadata for the Compiled Rust and Geospatial Backend

## Usage

``` r
maxentrust_backend_info()
```

## Value

Named list with `engine`, `terrio_version`, and `gdal_free`.

## Examples

``` r
info <- maxentrust_backend_info()
info$gdal_free
#> [1] TRUE
```
