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

## Examples

``` r
r <- maxent_rast(matrix(1:4, 2, 2), xmin = 0, ymin = 0, res = 1)
maxent_rast_info(r)$nlyrs
#> [1] 1
```
