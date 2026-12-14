# Convert 1-Based Raster Cell Indices to 0-Based Finite-Stream Indices

Maps 1-based full-grid cell indices into 0-based indices within the
concatenated stream of finite (non-`NA`) background cells emitted by
[`maxent_featured_space_from_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_featured_space_from_rast.md).
Works natively on pure-Rust `MaxentRaster` / file paths (zero `terra`
required) as well as
[`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html).

## Usage

``` r
maxent_raster_sample_indices(rast, cells)
```

## Arguments

- rast:

  A `MaxentRaster`, character vector of raster file paths, or a
  [`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html).

- cells:

  Integer vector of 1-based raster cell indices.

## Value

Integer vector of 0-based indices within the finite-cell stream. Cells
that are `NA` or fall on `NA` raster values are dropped with a warning.
