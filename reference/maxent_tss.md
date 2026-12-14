# Compute Threshold-Optimized True Skill Statistic (TSS)

Performs an exact \\O((P + A) \log(P + A))\\ tie-aware threshold sweep
to maximize the True Skill Statistic
(`TSS = sensitivity + specificity - 1.0`; Allouche, Tsoar & Kadmon
2006), classifying scores `>= threshold` as present.

## Usage

``` r
maxent_tss(presence, absence)
```

## Arguments

- presence:

  Numeric vector of prediction scores at presence sites.

- absence:

  Numeric vector of prediction scores at absence/background sites.

## Value

A named list with elements:

- max_tss:

  Maximum True Skill Statistic in `[-1, 1]`

- max_tss_thresh:

  Optimal classification threshold achieving `max_tss`

- sensitivity:

  Sensitivity (`TP / P`) at `max_tss_thresh`

- specificity:

  Specificity (`TN / A`) at `max_tss_thresh`

## Examples

``` r
res <- maxent_tss(c(0.8, 0.9, 1.0), c(0.1, 0.2, 0.3))
res$max_tss
#> [1] 1
```
