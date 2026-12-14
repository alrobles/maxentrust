# Generate Background Sample Indices

Randomly selects valid (non-NODATA) cells from a reference grid for use
as background points in MaxEnt modeling. When `seed` is supplied,
sampling uses a deterministic Rust PRNG so the caller's `.Random.seed`
is left untouched.

## Usage

``` r
maxent_background_indices(grid, n = 10000L, seed = NULL)
```

## Arguments

- grid:

  A `GridFloat` object used as a reference environmental layer.

- n:

  Integer: number of background points to sample (default `10000L`).

- seed:

  Integer or `NULL`: random seed for reproducibility. If `NULL`
  (default), uses the active RNG stream without resetting the seed.

## Value

Named list with `rows` (0-based), `cols` (0-based), and `indices`
(0-based flat indices `row * ncols + col`).
