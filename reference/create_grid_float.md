# Create a Float Grid Object

Creates a raster grid for environmental variables.

## Usage

``` r
create_grid_float(dim_ptr, name, nodata_value = -9999)
```

## Arguments

- dim_ptr:

  External-pointer `GridDimension` object.

- name:

  Grid layer name.

- nodata_value:

  Numeric value representing missing data (default `-9999.0`).

## Value

External-pointer `GridFloat` object.
