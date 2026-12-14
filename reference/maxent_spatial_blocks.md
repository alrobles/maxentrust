# Deterministic Spatial-Block Fold Assignment

Partitions 2D occurrence coordinates `(x, y)` deterministically into `k`
spatial cross-validation folds (`1..k`) to mitigate spatial
autocorrelation inflation during model selection and evaluation:

- `"checkerboard"`: Generalized `k`-color Latin/checkerboard assignment
  over an `nx x ny` grid ensuring adjacent grid cells fall into distinct
  folds.

- `"grid"`: Groups occurrences into intact `nx x ny` rectangular spatial
  blocks and assigns entire spatial blocks across `1..k`.

- `"lat_bands"`: Partitions occurrences into contiguous, non-overlapping
  latitudinal (`y`) bands keeping identical latitudes together.

## Usage

``` r
maxent_spatial_blocks(
  xy,
  k = 5L,
  nx = 5L,
  ny = 5L,
  method = c("checkerboard", "grid", "lat_bands")
)
```

## Arguments

- xy:

  A 2-column numeric `matrix` or `data.frame` of occurrence coordinates
  `(x/lon, y/lat)`.

- k:

  Integer number of folds (`>= 2`, default `5L`).

- nx:

  Integer number of spatial grid columns along X (default `5L`).

- ny:

  Integer number of spatial grid rows / bands along Y (default `5L`).

- method:

  Spatial partitioning method: `"checkerboard"` (default), `"grid"`, or
  `"lat_bands"`.

## Value

Integer vector of 1-based fold assignments in `1..k` of length
`nrow(xy)`.

## Examples

``` r
xy <- cbind(runif(50, -100, -90), runif(50, 15, 25))
folds <- maxent_spatial_blocks(xy, k = 5L, method = "checkerboard")
table(folds)
#> folds
#>  1  2  3  4  5 
#> 11 12 10  6 11 
```
