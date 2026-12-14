# Convert a `GridFloat` (or `MaxentRaster`) to a `terra::SpatRaster`

Creates a
[`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html)
from a `GridFloat` or `MaxentRaster` object.

## Usage

``` r
maxent_grid_to_terra(grid, crs = "EPSG:4326")
```

## Arguments

- grid:

  A `GridFloat` or single-layer `MaxentRaster` object.

- crs:

  Character: coordinate reference system string (default `"EPSG:4326"`).

## Value

A single-layer
[`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html).
