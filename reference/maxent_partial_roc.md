# Compute Bootstrap Partial ROC (pROC)

Computes the Peterson, Papes & Soberon (2008) presence-background
bootstrap partial ROC test. In each bootstrap replicate,
`round(prop_sample * P)` test presences are sampled with replacement
using a deterministic seeded PRNG, and the area under the ROC curve
restricted to `sensitivity >= 1 - omission_threshold` is divided by the
area under the random diagonal (`y = x`) over the exact same
fractional-area domain (`> 1.0` indicates better-than-random
performance).

## Usage

``` r
maxent_partial_roc(
  presence,
  background,
  omission_threshold = 0.05,
  n_bootstrap = 500L,
  prop_sample = 0.5,
  seed = 42L
)
```

## Arguments

- presence:

  Numeric vector of prediction scores at test presence sites.

- background:

  Numeric vector of prediction scores at background sites.

- omission_threshold:

  Maximum allowed omission error `E` in `(0, 1]` (default `0.05`,
  evaluating `sensitivity >= 0.95`).

- n_bootstrap:

  Integer number of bootstrap replicates (`>= 1`, default `500L`).

- prop_sample:

  Numeric proportion of test presences sampled with replacement per
  bootstrap replicate in `(0, 1]` (default `0.5`).

- seed:

  Integer PRNG seed for deterministic reproducibility (default `42L`).

## Value

A named list with elements:

- auc_ratio_mean:

  Mean partial ROC AUC ratio across bootstrap replicates

- auc_ratio_sd:

  Sample standard deviation of bootstrap AUC ratios

- p_value:

  Empirical one-sided p-value (`mean(auc_ratios <= 1.0)`)

- auc_ratios:

  Numeric vector of length `n_bootstrap` with per-replicate AUC ratios

## Examples

``` r
res <- maxent_partial_roc(
  presence = seq(0.7, 0.99, length.out = 40),
  background = seq(0.0, 1.0, length.out = 500)
)
res$auc_ratio_mean
#> [1] 1.568912
```
