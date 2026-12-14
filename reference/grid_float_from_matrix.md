# Create a `GridFloat` from an R Matrix (Low-Level)

Create a `GridFloat` from an R Matrix (Low-Level)

## Usage

``` r
grid_float_from_matrix(mat, xll, yll, cellsize, nodata = -9999, name = "")
```

## Arguments

- mat:

  Numeric matrix with grid data (`NA` becomes `nodata`).

- xll:

  X coordinate of lower-left corner.

- yll:

  Y coordinate of lower-left corner.

- cellsize:

  Cell size.

- nodata:

  NODATA sentinel value (default `-9999.0`).

- name:

  Grid name (default `""`).

## Value

External-pointer `GridFloat` object.
