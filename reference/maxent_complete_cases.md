# Remove Samples with Missing Environmental Data

Filters out samples (occurrence or background points) that have `NA`,
`NaN`, or a designated NODATA sentinel value in any of their
environmental variable values. Mirrors the Java Maxent `hasAllData()`
check in `FeaturedSpace.java` and the `NODATA_value = -9999` sentinel.

## Usage

``` r
maxent_complete_cases(env_vals, nodata_value = -9999)
```

## Arguments

- env_vals:

  Named list of numeric vectors (one per environmental variable). All
  vectors must have the same length.

- nodata_value:

  Numeric: sentinel value treated as missing (default `-9999`).

## Value

Integer vector of 1-based indices of samples that have valid
(non-missing) values for all environmental variables.

## Examples

``` r
env <- list(
  temp = c(15, NA, 25, 18, -9999),
  precip = c(100, 200, 150, 80, 300)
)
maxent_complete_cases(env)
#> [1] 1 3 4
```
