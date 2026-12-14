# Create a Sample Object

Creates a species occurrence sample point.

## Usage

``` r
create_sample(point, row, col, lat, lon, name)
```

## Arguments

- point:

  Point identifier.

- row:

  Zero-based row index in grid.

- col:

  Zero-based column index in grid.

- lat:

  Latitude coordinate.

- lon:

  Longitude coordinate.

- name:

  Sample name or identifier.

## Value

External-pointer `Sample` object of S3 class `"maxent_sample"`.
