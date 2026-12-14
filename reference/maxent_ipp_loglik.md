# Compute Held-Out IPP Occurrence-Event Log-Likelihood

Computes the conditional inhomogeneous Poisson process (IPP)
occurrence-event log-likelihood at held-out test occurrences normalized
over background quadrature points (Fithian & Hastie 2013):
\$\$\ell\_{\mathrm{IPP}} = \sum\_{s=1}^{m\_{\mathrm{test}}} (\ln
\hat{r}(x_s) - \ln Z), \quad Z = \sum\_{i=1}^{N} w_i \hat{r}(x_i)\$\$
along with the mean per-occurrence event log-likelihood
\\\bar{\ell}\_{\mathrm{IPP}} = \ell\_{\mathrm{IPP}} /
m\_{\mathrm{test}}\\ and held-out test gain
\\\bar{\ell}\_{\mathrm{IPP}} + \ln W\\ (in nats over a uniform intensity
benchmark, where \\W = \sum_i w_i\\).

## Usage

``` r
maxent_ipp_loglik(presence, background, weights = NULL)
```

## Arguments

- presence:

  Numeric vector of non-negative intensity or raw suitability
  predictions at held-out test occurrence sites.

- background:

  Numeric vector of non-negative intensity or raw suitability
  predictions at background quadrature points.

- weights:

  Optional numeric vector of non-negative quadrature weights for
  `background` (same length as `background`). Defaults to `NULL`
  (uniform weights `w_i = 1`).

## Value

A named list with elements:

- loglik:

  Total conditional IPP occurrence-event log-likelihood

- mean_loglik:

  Mean per-occurrence event log-likelihood

- test_gain:

  Held-out test gain in nats (`mean_loglik + log(sum(weights))`)

- n_presence:

  Number of finite held-out presence points evaluated

- n_background:

  Number of finite background quadrature points evaluated

## Details

Non-negative raw or unnormalized intensity predictions are recommended
(the statistic is invariant to any positive multiplicative constant).
Exact zeros at held-out presences are clamped to `1e-300` to avoid
`-Inf`, and `NA` / `NaN` entries are dropped before evaluation.

## Examples

``` r
res <- maxent_ipp_loglik(c(0.8, 0.9, 1.2), c(0.1, 0.2, 0.3, 0.5, 0.9))
res$test_gain
#> [1] 0.8675632
```
