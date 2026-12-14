# Replace Missing Values with Variable Means

For each environmental variable, replaces `NA`, `NaN`, and NODATA
sentinel values with the mean of the valid values. Mirrors Java Maxent
partial-data handling where `FeaturedSpace.setSampleExpectations()` uses
mean substitution for samples with missing feature values.

## Usage

``` r
maxent_impute_means(env_vals, nodata_value = -9999)
```

## Arguments

- env_vals:

  Named list of numeric vectors (one per variable).

- nodata_value:

  Numeric: sentinel value treated as missing (default `-9999`).

## Value

Named list of numeric vectors with missing values replaced by the
variable mean.

## Examples

``` r
env <- list(
  temp = c(15, NA, 25, 18, -9999),
  precip = c(100, 200, 150, 80, 300)
)
maxent_impute_means(env)
#> $temp
#> [1] 15.00000 19.33333 25.00000 18.00000 19.33333
#> 
#> $precip
#> [1] 100 200 150  80 300
#> 
```
