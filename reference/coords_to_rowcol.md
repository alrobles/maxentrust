# Convert Geographic Coordinates to Row and Column Indices

Convert Geographic Coordinates to Row and Column Indices

## Usage

``` r
coords_to_rowcol(dim_ptr, lon, lat)
```

## Arguments

- dim_ptr:

  External-pointer `GridDimension` object.

- lon:

  Longitude coordinate.

- lat:

  Latitude coordinate.

## Value

Integer vector `c(row, col)` (0-based).
