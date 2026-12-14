# Convert a `terra::SpatRaster` or `MaxentRaster` to a `GridFloat`

Converts a single-layer
[`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html)
or pure-Rust `MaxentRaster` into a `GridFloat` object. The raster must
have exactly one layer and square cells (equal x and y resolution).

## Usage

``` r
maxent_grid_from_terra(r, name = NULL)
```

## Arguments

- r:

  A single-layer
  [`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html)
  or `MaxentRaster` object.

- name:

  Character: grid name (default: layer name from the raster).

## Value

`GridFloat` object.
