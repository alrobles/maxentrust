# Return Metadata of a `MaxentRaster`

Return Metadata of a `MaxentRaster`

## Usage

``` r
maxent_rast_info(r)
```

## Arguments

- r:

  A `MaxentRaster` object (or input coercible via
  [`maxent_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_rast.md)).

## Value

Named list with `nrows`, `ncols`, `nlyrs`, `xmin`, `xmax`, `ymin`,
`ymax`, `res`, `nodata`, `crs`, and `names`.
