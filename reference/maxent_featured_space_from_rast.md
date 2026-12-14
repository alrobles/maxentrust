# Create a FeaturedSpace Directly from a Raster Stack

Streams a pure-Rust `MaxentRaster` (or raster file paths via `terrio`,
with zero `GDAL` or `terra` dependency) or a
[`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html)
tile-by-tile into the Rust `FeaturedSpace` streaming constructor,
filtering `NA` cells on the fly and producing bit-for-bit identical
models to the dense in-memory path.

## Usage

``` r
maxent_featured_space_from_rast(
  rast,
  sample_indices,
  feature_types = c("linear", "quadratic", "product", "threshold", "hinge"),
  n_thresholds = 10L,
  n_hinges = 10L,
  enable_streaming_eval = TRUE,
  prior_offsets = NULL,
  area_weights = FALSE
)
```

## Arguments

- rast:

  A `MaxentRaster`, a character vector of raster file paths (GeoTIFF,
  COG, `.asc`), or a
  [`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html).

- sample_indices:

  Integer vector: 0-based indices of occurrence samples in the
  concatenated stream of finite background cells. See
  [`maxent_raster_sample_indices()`](https://alrobles.github.io/maxentrust/reference/maxent_raster_sample_indices.md).

- feature_types:

  Character vector of feature types to generate. Any subset of
  `c("linear", "quadratic", "product", "threshold", "hinge")`.

- n_thresholds:

  Integer; number of threshold knots per variable.

- n_hinges:

  Integer; number of hinge knots per variable.

- enable_streaming_eval:

  Logical; when `TRUE`, enables streaming evaluation mode after
  construction.

- prior_offsets:

  Optional finite numeric vector of per-valid-cell prior log-offsets
  (`length == num_points`), or `NULL` (default).

- area_weights:

  Logical; when `TRUE`, automatically computes spherical `cos(lat)`
  cell-area quadrature weights from the raster's row center latitudes
  via
  [`maxent_cos_lat_weights()`](https://alrobles.github.io/maxentrust/reference/maxent_cos_lat_weights.md).
  Default `FALSE`.

## Value

External pointer to a `MaxentFeaturedSpace` object.

## See also

[`maxent_featured_space()`](https://alrobles.github.io/maxentrust/reference/maxent_featured_space.md),
[`maxent_featured_space_from_callback()`](https://alrobles.github.io/maxentrust/reference/maxent_featured_space_from_callback.md),
[`maxent_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_rast.md),
[`maxent_cos_lat_weights()`](https://alrobles.github.io/maxentrust/reference/maxent_cos_lat_weights.md).
