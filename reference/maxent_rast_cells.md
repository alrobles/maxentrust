# Query 1-Based Cell Indices on a `MaxentRaster`

Query 1-Based Cell Indices on a `MaxentRaster`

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

## Examples

``` r
r <- maxent_rast(matrix(c(1, NA, 3, 4), 2, 2, byrow = TRUE), xmin = 0, ymin = 0, res = 1)
maxent_rast_cells(r)
#> [1] 1 3 4
```
