# Extract Data from a `GridFloat` as an R Matrix (Low-Level)

Extract Data from a `GridFloat` as an R Matrix (Low-Level)

## Usage

``` r
grid_float_to_matrix(grid_ptr)
```

## Arguments

- grid_ptr:

  External-pointer `GridFloat` object.

## Value

Numeric matrix (`nrows x ncols`) with NODATA cells set to `NA`.
