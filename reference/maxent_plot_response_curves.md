# Write Response Curve PNGs for All Variables

Generates response curve plots for each environmental variable and saves
them as PNG files, replicating `density/ResponsePlot.java::makeplot()`.
A full-size PNG and an optional thumbnail are written for every
variable.

## Usage

``` r
maxent_plot_response_curves(
  model,
  env_grids,
  feature_names,
  output_dir,
  species,
  var_indices = NULL,
  n_steps = 100L,
  thumbnail = TRUE,
  write_dat = FALSE
)
```

## Arguments

- model:

  External pointer to a trained `FeaturedSpace` object.

- env_grids:

  List of external pointers to `GridFloat` objects (or a
  `MaxentRaster`).

- feature_names:

  Character vector of environmental variable names (one entry per
  element/layer of `env_grids`).

- output_dir:

  Character: directory under which a `plots/` sub-directory will be
  created.

- species:

  Character: species name (used in file names).

- var_indices:

  Integer vector of 0-based variable indices to plot. Defaults to all
  variables.

- n_steps:

  Integer: number of steps in each curve (default `100L`).

- thumbnail:

  Logical: also write a 210 x 140 pixel thumbnail PNG (default `TRUE`).

- write_dat:

  Logical: also write a tab-delimited `.dat` file of the curve data
  (default `FALSE`).

## Value

Invisibly returns a named list of file paths written.

## Examples

``` r
g1 <- maxent_grid_from_matrix(matrix(1:9, 3, 3), 0, 0, 1, name = "bio1")
g2 <- maxent_grid_from_matrix(matrix(9:1, 3, 3), 0, 0, 1, name = "bio12")
feats <- maxent_generate_features(list(bio1 = 1:9, bio12 = 9:1), "linear")
fs <- maxent_featured_space(9L, c(6L, 7L, 8L), feats)
maxent_fit(fs, max_iter = 20L)
#> $loss
#> [1] 1.707971
#> 
#> $entropy
#> [1] 1.738947
#> 
#> $iterations
#> [1] 20
#> 
#> $converged
#> [1] FALSE
#> 
#> $lambdas
#> [1]  1.654495 -1.833400
#> 
#> $trajectory
#> [1] iteration loss      entropy   lambda_0  lambda_1 
#> <0 rows> (or 0-length row.names)
#> 
#> $gain
#> [1] 0.4892538
#> 
#> $unregularized_gain
#> [1] 0.740971
#> 
out_dir <- tempfile("mx_rc_")
paths <- maxent_plot_response_curves(
  fs, list(g1, g2), c("bio1", "bio12"),
  output_dir = out_dir, species = "Sp1", n_steps = 10L
)
unlink(out_dir, recursive = TRUE)
```
