# Create a MaxEnt Sample Object

Creates a sample point representing a species occurrence location.

## Usage

``` r
maxent_sample(lon, lat, name = "", dim = NULL)
```

## Arguments

- lon:

  Longitude coordinate.

- lat:

  Latitude coordinate.

- name:

  Sample identifier or name.

- dim:

  Optional `GridDimension` object to calculate 0-based row/col indices.

## Value

External-pointer `Sample` object of S3 class `"maxent_sample"`.
