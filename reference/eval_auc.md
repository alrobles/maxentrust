# Compute AUC (Area Under the ROC Curve) (Low-Level)

Computes the tie-aware Wilcoxon-Mann-Whitney AUC statistic from
prediction scores at presence and absence sites, along with maximum
Cohen's Kappa and its optimal threshold.

## Usage

``` r
eval_auc(presence, absence)
```

## Arguments

- presence:

  Numeric vector of prediction scores at presence sites.

- absence:

  Numeric vector of prediction scores at absence sites.

## Value

A named list with elements `auc`, `max_kappa`, and `max_kappa_thresh`.
