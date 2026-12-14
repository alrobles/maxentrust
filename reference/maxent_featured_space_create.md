# Create a FeaturedSpace Object (Low-Level)

Constructs a MaxEnt `FeaturedSpace` from background point count, 0-based
occurrence sample indices, and a list of `MaxentFeature` pointers.

## Usage

``` r
maxent_featured_space_create(
  num_points,
  sample_indices,
  feature_ptrs,
  bias_weights = numeric(0)
)
```

## Arguments

- num_points:

  Integer: number of background points.

- sample_indices:

  Integer vector: 0-based indices of occurrence samples in the
  background array.

- feature_ptrs:

  List of external pointers to `MaxentFeature` objects.

- bias_weights:

  Optional numeric vector of per-point bias weights (length
  `num_points`). Pass an empty vector (default) for uniform prior.

## Value

External pointer to a `MaxentFeaturedSpace` object.
