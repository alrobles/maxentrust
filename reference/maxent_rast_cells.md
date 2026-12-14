# Query 1-Based Cell Indices on a `MaxentRaster` Without `terra`

When `xy` is `NULL`, returns an integer vector of 1-based row-major cell
indices (`1 .. nrows * ncols`) for all cells with valid finite (non-`NA`
/ non-`NaN`) values across all layers (analogous to `terra::cells(r)`).
When `xy` is a two-column coordinate matrix or `data.frame`, returns the
1-based cell index for each `(x, y)` point (`NA_integer_` if out of
bounds, analogous to `terra::cellFromXY(r, xy)`).

## Usage

``` r
maxent_rast_cells(r, xy = NULL, valid_only = FALSE)
```

## Arguments

- r:

  A `MaxentRaster` object (or input coercible via
  [`maxent_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_rast.md)).

- xy:

  Optional two-column matrix or `data.frame` of `(x, y)` coordinates.

- valid_only:

  Logical: when `xy` is supplied, if `TRUE`, points falling on
  `NA`/NODATA cells also return `NA_integer_` (default `FALSE`).

## Value

Integer vector of 1-based cell indices.
