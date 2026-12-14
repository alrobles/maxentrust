# Set Per-Point Prior Log-Offsets on a FeaturedSpace

Sets (or clears when `prior_offsets = NULL`) per-point prior log-offsets
\\o_i\\ on a `MaxentFeaturedSpace` in-place, updating the linear
predictor \\\eta_i = o_i + \sum_j \lambda_j f_j(x_i)\\ and refreshing
Gibbs density weights (e.g., for physiological fundamental-niche priors
from `xnicher` or log-effort offsets from `xplus`).

## Usage

``` r
maxent_set_prior_offsets(featured_space, prior_offsets)
```

## Arguments

- featured_space:

  External pointer to a `MaxentFeaturedSpace` object.

- prior_offsets:

  Finite numeric vector of length `num_points`, or `NULL` / `numeric(0)`
  to clear offsets back to uniform zero.

## Value

Invisibly returns `featured_space` (updated in-place).
