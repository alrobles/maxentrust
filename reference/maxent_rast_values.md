# Read Cell Values or a Row Strip from a `MaxentRaster`

Read Cell Values or a Row Strip from a `MaxentRaster`

## Usage

``` r
maxent_rast_values(r, row_off = 0L, nrows = NULL)
```

## Arguments

- r:

  A `MaxentRaster` object.

- row_off:

  Zero-based starting row index (default `0L`).

- nrows:

  Number of rows to read (defaults to all rows).

## Value

Numeric matrix of dimension `(nrows * ncols) x nlyrs` with column names
set to layer names.

## Examples

``` r
r <- maxent_rast(matrix(1:6, 2, 3, byrow = TRUE), names = "bio1")
maxent_rast_values(r)
#>      bio1
#> [1,]    1
#> [2,]    2
#> [3,]    3
#> [4,]    4
#> [5,]    5
#> [6,]    6
```
