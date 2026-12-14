# Stream-Project a Trained Maxent Model onto a `MaxentRaster` via Pure-Rust `terrio`

Projects a trained `FeaturedSpace` model row-strip by row-strip across a
multi-layer `MaxentRaster` (or file paths /
[`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html)
coercible via
[`maxent_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_rast.md))
without `GDAL` or `PROJ`. Automatically aligns raster layers by variable
name (supporting reordered or superset raster stacks) and optionally
writes the single-band prediction directly to GeoTIFF (`.tif`) or ESRI
ASCII Grid (`.asc`) via `terrio`.

## Usage

``` r
maxent_project_rast(
  model,
  rast,
  scale = c("cloglog", "logistic", "raw"),
  filename = NULL
)
```

## Arguments

- model:

  External pointer to a trained `MaxentFeaturedSpace` object (or a fit
  result list containing `$model`, e.g. from
  [`maxent_train_terra()`](https://alrobles.github.io/maxentrust/reference/maxent_train_terra.md)).

- rast:

  A `MaxentRaster`, character vector of raster file paths, numeric
  matrix, or
  [`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html).

- scale:

  Character prediction scale: `"cloglog"` (default), `"logistic"`, or
  `"raw"` (Java Maxent 3.4.4 normalized scales).

- filename:

  Optional output raster path (`.tif` / `.tiff` or `.asc`). If `NULL`
  (default), returns an in-memory `MaxentRaster`; otherwise writes to
  `filename` via `terrio` and returns a `MaxentRaster` backed by
  `filename`.

## Value

A single-layer `MaxentRaster` object named after `scale`.
