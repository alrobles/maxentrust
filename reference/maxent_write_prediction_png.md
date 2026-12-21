# Write a Maxent Prediction Grid as a PNG Image

Converts a `GridFloat` (or single-layer `MaxentRaster`) prediction grid
to a color PNG image using the canonical Maxent color ramp (red = high,
blue = low). Optionally overlays presence and test-point locations, and
renders a small legend.

## Usage

``` r
maxent_write_prediction_png(
  grid,
  filename,
  presence_rows = NULL,
  presence_cols = NULL,
  test_rows = NULL,
  test_cols = NULL,
  mode = "plain",
  legend = TRUE,
  width = 800L,
  height = 600L
)
```

## Arguments

- grid:

  External pointer to a `GridFloat` prediction grid (e.g. from
  [`maxent_project_cloglog()`](https://alrobles.github.io/maxentrust/reference/maxent_project_cloglog.md))
  or a single-layer `MaxentRaster`.

- filename:

  Character: path for the output PNG file.

- presence_rows:

  Integer vector of presence row indices (0-based) or `NULL` (default).

- presence_cols:

  Integer vector of presence column indices (0-based) or `NULL`
  (default).

- test_rows:

  Integer vector of test-set row indices (0-based) or `NULL` (default).

- test_cols:

  Integer vector of test-set column indices (0-based) or `NULL`
  (default).

- mode:

  Color mode passed to
  [`maxent_color_ramp()`](https://alrobles.github.io/maxentrust/reference/maxent_color_ramp.md):
  one of `"plain"` (default), `"log"`, `"blackandwhite"`, or
  `"redandyellow"`.

- legend:

  Logical: draw a color-bar legend (default `TRUE`).

- width:

  Integer: PNG width in pixels (default `800L`).

- height:

  Integer: PNG height in pixels (default `600L`).

## Value

Invisibly returns `filename`.

## Examples

``` r
g <- maxent_grid_from_matrix(matrix(seq(0.1, 0.9, length.out = 9), 3, 3), 0, 0, 1)
tmp <- tempfile(fileext = ".png")
maxent_write_prediction_png(g, tmp, width = 100L, height = 100L)
file.exists(tmp)
#> [1] TRUE
unlink(tmp)
```
