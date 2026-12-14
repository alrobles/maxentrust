# Create a FeaturedSpace Object

Constructs a MaxEnt `FeaturedSpace` from background point data,
occurrence sample indices, and a list of pre-built Feature objects.

## Usage

``` r
maxent_featured_space(
  num_points,
  sample_indices,
  features,
  bias_weights = NULL,
  prior_offsets = NULL
)
```

## Arguments

- num_points:

  Integer: total number of background points.

- sample_indices:

  Integer vector: 0-based indices (into the background array) of the
  occurrence sample locations.

- features:

  List of external pointers to Feature objects, as returned by
  [`maxent_linear_feature()`](https://alrobles.github.io/maxentrust/reference/maxent_linear_feature.md),
  [`maxent_hinge_feature()`](https://alrobles.github.io/maxentrust/reference/maxent_hinge_feature.md),
  [`maxent_generate_features()`](https://alrobles.github.io/maxentrust/reference/maxent_generate_features.md),
  etc.

- bias_weights:

  Optional numeric vector of per-point bias weights (length
  `num_points`). Pass `NULL` (default) for uniform background.

- prior_offsets:

  Optional numeric vector of per-point prior log-offsets (length
  `num_points`, finite) added to the linear predictor \\\eta_i = o_i +
  \sum_j \lambda_j f_j(x_i)\\. Pass `NULL` (default) for zero offset
  with zero runtime overhead.

## Value

External pointer to a `MaxentFeaturedSpace` Rust object.
