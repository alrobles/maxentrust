# Create a FeaturedSpace from a Streaming Callback Provider

Builds a `FeaturedSpace` by draining a callback-style background
provider one tile at a time and generating features from the
concatenated `(num_points x num_layers)` matrix.

## Usage

``` r
maxent_featured_space_from_callback(
  num_points,
  num_layers,
  layer_names,
  sample_indices,
  feature_types,
  n_thresholds,
  n_hinges,
  next_tile_fn,
  reset_fn,
  use_cache = TRUE
)
```

## Arguments

- num_points:

  Integer: total number of finite background points emitted.

- num_layers:

  Integer: number of environmental layers per tile row.

- layer_names:

  Character vector of length `num_layers` naming each layer.

- sample_indices:

  Integer vector: 0-based indices of occurrence samples in the
  concatenated finite background stream.

- feature_types:

  Character vector of feature types to generate.

- n_thresholds:

  Number of threshold knots per continuous variable.

- n_hinges:

  Number of hinge knots per continuous variable.

- next_tile_fn:

  R function returning the next tile as a numeric matrix
  `(nrow x num_layers)`, or a `0`-row matrix / `NULL` at end of stream.

- reset_fn:

  R function (no arguments) rewinding the stream to the start.

- use_cache:

  Logical; wrap the callback stream in `CachingBackgroundProvider`
  (default `TRUE`).

## Value

External pointer to a `MaxentFeaturedSpace` object.
