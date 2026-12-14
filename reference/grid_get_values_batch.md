# Extract Multiple Values from a Grid at Given Row/Col Indices (Batch)

Extract Multiple Values from a Grid at Given Row/Col Indices (Batch)

## Usage

``` r
grid_get_values_batch(grid_ptr, rows, cols)
```

## Arguments

- grid_ptr:

  External-pointer `GridFloat` object.

- rows:

  Integer vector of 0-based row indices.

- cols:

  Integer vector of 0-based column indices.

## Value

Numeric vector of extracted values (`NA` for NODATA cells).
