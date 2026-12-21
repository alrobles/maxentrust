# End-to-End Species Distribution Modeling with maxentrust

## Overview

This vignette demonstrates a complete species distribution modeling
(SDM) workflow using **maxentrust**, a 100% pure-Rust, memory-safe
implementation of the Maxent 3.4.4 engine with zero-copy R bindings via
**savvy** and native GDAL/PROJ-free geospatial raster streaming via
**terrio**.

`maxentrust` provides 1:1 API parity with all 161 exported functions of
`maxentcpp` (184 total exports in `v0.4.0`) while adding:

- A native pure-Rust raster stack (`MaxentRaster` /
  [`maxent_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_rast.md))
  capable of opening, cropping, accessible-area (`M`) polygon masking
  ([`maxent_rast_mask()`](https://alrobles.github.io/maxentrust/reference/maxent_rast_mask.md)),
  overview previewing
  ([`maxent_rast_preview()`](https://alrobles.github.io/maxentrust/reference/maxent_rast_preview.md)),
  CRS warping, extracting, training on, and out-of-core strip projecting
  GeoTIFF, Cloud Optimized GeoTIFF (COG), and ESRI ASCII (`.asc`)
  rasters without external C/C++ geospatial libraries.
- Spherical $`\cos(\varphi)`$ cell-area quadrature weights
  ([`maxent_cos_lat_weights()`](https://alrobles.github.io/maxentrust/reference/maxent_cos_lat_weights.md)),
  physiological prior log-offsets
  ([`maxent_set_prior_offsets()`](https://alrobles.github.io/maxentrust/reference/maxent_set_prior_offsets.md)),
  and transparent
  [`saveRDS()`](https://rspatial.github.io/terra/reference/serialize.html)
  /
  [`readRDS()`](https://rspatial.github.io/terra/reference/serialize.html)
  model persistence
  ([`maxent_serialize_model()`](https://alrobles.github.io/maxentrust/reference/maxent_serialize_model.md)).
- Proper presence-only calibration and discrimination metrics
  ([`maxent_ipp_loglik()`](https://alrobles.github.io/maxentrust/reference/maxent_ipp_loglik.md),
  [`maxent_partial_roc()`](https://alrobles.github.io/maxentrust/reference/maxent_partial_roc.md),
  [`maxent_tss()`](https://alrobles.github.io/maxentrust/reference/maxent_tss.md)).
- Sub-second warm-started $`\beta`$-multiplier paths
  ([`maxent_regularization_path()`](https://alrobles.github.io/maxentrust/reference/maxent_regularization_path.md))
  and leakage-free parallel/nested spatial-block hyperparameter
  selection
  ([`maxent_spatial_blocks()`](https://alrobles.github.io/maxentrust/reference/maxent_spatial_blocks.md),
  [`maxent_spatial_cv()`](https://alrobles.github.io/maxentrust/reference/maxent_spatial_cv.md),
  [`maxent_enmeval()`](https://alrobles.github.io/maxentrust/reference/maxent_enmeval.md)).

The workflow covers:

1.  Loading environmental layers via pure-Rust
    [`maxent_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_rast.md)
    or `terra`
2.  Ingesting species occurrence records
3.  Sampling background (pseudo-absence) points
4.  Building basis features and fitting the Maxent model
5.  Projecting habitat suitability (`cloglog`, `logistic`, `raw`)
6.  Evaluating model discrimination and calibration (`AUC`, `Kappa`,
    `logloss`)
7.  Inspecting variable importance, response curves, MESS novelty, and
    clamping
8.  Running the one-call Java-Maxent-compatible
    [`maxent_run()`](https://alrobles.github.io/maxentrust/reference/maxent_run.md)
    pipeline

## 1. Load Environmental Layers

### Pure-Rust GDAL-free `MaxentRaster` (`terrio`, recommended)

[`maxent_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_rast.md)
opens single- or multi-band GeoTIFF, COG, BIL/ENVI, VRT, or ESRI ASCII
(`.asc`) files lazily in pure Rust with zero system `libgdal` or
`libproj` requirement:

``` r

library(maxentrust)

# Inspect compiled Rust + terrio backend
maxentrust_backend_info()

# Open environmental GeoTIFF or .asc layers directly via terrio
env_stack <- maxent_rast(c("path/to/wc2.1_30s_bio_1.tif",
                           "path/to/wc2.1_30s_bio_12.tif"))
print(env_stack)
maxent_rast_info(env_stack)

# Optional pure-Rust spatial crop and CRS warp (no GDAL/PROJ required)
env_cropped <- maxent_rast_crop(env_stack, c(-98.0, -88.0, 14.0, 22.0))
env_warped  <- maxent_rast_warp(env_cropped, crs = "EPSG:4326", method = "bilinear")
```

### Interoperability with `terra` (`GridFloat` bridge)

If your workflow already uses
[`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html),
`maxentrust` bridges seamlessly to both `MaxentRaster` and `GridFloat`:

``` r

library(terra)

bio1  <- rast("path/to/wc2.1_30s_bio_1.tif")
bio12 <- rast("path/to/wc2.1_30s_bio_12.tif")

g_bio1  <- maxent_grid_from_terra(bio1)
g_bio12 <- maxent_grid_from_terra(bio12)

maxent_grid_info(g_bio1)
```

### Loading ESRI ASCII directly

``` r

g_asc <- maxent_read_asc("path/to/bio1.asc")
```

## 2. Stream-Train Directly from `MaxentRaster`

With
[`maxent_rast_cells()`](https://alrobles.github.io/maxentrust/reference/maxent_rast_cells.md),
[`maxent_raster_sample_indices()`](https://alrobles.github.io/maxentrust/reference/maxent_raster_sample_indices.md),
and
[`maxent_featured_space_from_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_featured_space_from_rast.md),
`maxentrust` can stream row strips directly from disk without
materializing full raster matrices in R:

``` r

occ_df <- read.csv("species_occurrences.csv")

# Map (lon, lat) coordinates to 1-based raster cell indices, then to
# 0-based finite-background stream indices
cells   <- maxent_rast_cells(env_stack, occ_df[, c("longitude", "latitude")])
occ_idx <- maxent_raster_sample_indices(env_stack, cells)

fs_rast <- maxent_featured_space_from_rast(
  env_stack,
  sample_indices = occ_idx,
  feature_types  = c("linear", "quadratic", "hinge"),
  n_hinges       = 15L
)

fit_rast <- maxent_fit(fs_rast, max_iter = 500L, convergence = 1e-5)

# Stream-project directly to a compressed GeoTIFF on disk via terrio
pred_rast <- maxent_project_rast(
  fs_rast,
  env_stack,
  scale    = "cloglog",
  filename = file.path(tempdir(), "suitability_cloglog.tif")
)
print(pred_rast)
```

## 3. Classic `GridFloat` Step-by-Step Workflow

All `maxentcpp` grid and feature functions work identically in
`maxentrust`:

``` r

# 1. Build GridDimension and map occurrences
info <- maxent_grid_info(g_bio1)
dim <- maxent_dimension(
  nrows    = info$nrows,
  ncols    = info$ncols,
  xll      = info$xll,
  yll      = info$yll,
  cellsize = info$cellsize
)

occ <- maxent_read_occurrences(
  occ_df,
  dim,
  lon_col = "longitude",
  lat_col = "latitude"
)

# 2. Sample background points
bg <- maxent_background_indices(g_bio1, n = 10000L, seed = 42L)

# 3. Batch-extract environmental values at background + presence cells
all_rows <- c(bg$rows, occ$rows)
all_cols <- c(bg$cols, occ$cols)
n_total  <- length(all_rows)
sample_indices <- seq(length(bg$rows), n_total - 1L)

env_data <- list(
  bio1  = grid_get_values_batch(g_bio1, all_rows, all_cols),
  bio12 = grid_get_values_batch(g_bio12, all_rows, all_cols)
)

# 4. Generate LQH basis features and fit the sequential coordinate-descent solver
features <- maxent_generate_features(
  env_data,
  types    = c("linear", "quadratic", "hinge"),
  n_hinges = 15L
)

fs <- maxent_featured_space(n_total, as.integer(sample_indices), features)
result <- maxent_fit(
  fs,
  max_iter        = 500L,
  convergence     = 1e-5,
  beta_multiplier = 1.0
)

# Persist Java Maxent 3.4.4 compatible .lambdas file
maxent_save_lambdas(fs, file.path(tempdir(), "my_model.lambdas"))
```

## 4. Spatial Projection, Evaluation, and Diagnostics

``` r

# Project onto GridFloat in cloglog scale
pred_grid <- maxent_project_cloglog(fs, list(g_bio1, g_bio12), c("bio1", "bio12"))

# Extract predictions at presence and background cells and compute ROC AUC
pres_preds <- maxent_extract_predictions_cloglog(
  fs, list(g_bio1, g_bio12), c("bio1", "bio12"), occ$rows, occ$cols
)
bg_preds <- maxent_extract_predictions_cloglog(
  fs, list(g_bio1, g_bio12), c("bio1", "bio12"), bg$rows, bg$cols
)
eval_result <- maxent_evaluate(pres_preds, bg_preds)
print(eval_result)

# Variable importance (lambda percent contribution & AUC-drop permutation importance)
contrib <- maxent_percent_contribution(fs, c("bio1", "bio12"))
perm_imp <- maxent_permutation_importance(
  fs, list(g_bio1, g_bio12), c("bio1", "bio12"),
  occ$rows, occ$cols, bg$rows, bg$cols,
  seed = 42L
)

# Marginal response curves
curve_bio1 <- maxent_response_curve(
  fs, list(g_bio1, g_bio12), c("bio1", "bio12"),
  var_index = 0L, n_steps = 100L
)

# Multivariate Environmental Similarity Surface (MESS) & clamping
ref_vals <- list(
  env_data$bio1[seq_along(bg$rows)],
  env_data$bio12[seq_along(bg$rows)]
)
mess_result <- maxent_mess(list(g_bio1, g_bio12), ref_vals, c("bio1", "bio12"))

ranges  <- maxent_variable_ranges(list(g_bio1, g_bio12))
clamped <- maxent_clamp(list(g_bio1, g_bio12), ranges$min, ranges$max)
```

## 5. One-Call End-to-End Pipeline with `maxent_run()`

[`maxent_run()`](https://alrobles.github.io/maxentrust/reference/maxent_run.md)
accepts `MaxentRaster`, raster file paths (`.tif` / `.asc`), `GridFloat`
lists, or
[`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html)
objects, writing a complete Java-Maxent-compatible output directory
(`.lambdas`, `_omission.csv`, `_samplePredictions.csv`,
`maxentResults.csv`, prediction map PNG, response curve PNGs, and
variable importance plot) along with a console summary:

``` r

library(maxentrust)
library(terra)

stack_path      <- system.file("extdata", "stack_1_12_crop.rds",
                               package = "maxentrust")
example_rasters <- terra::unwrap(readRDS(stack_path))
data(example_occ_df)

# Convert to pure-Rust MaxentRaster (or pass GridFloat / SpatRaster directly)
rast_env <- maxent_rast(example_rasters)

run_out <- maxent_run(
  species      = "Abeillia_abeillei",
  env_grids    = rast_env,
  occ_df       = example_occ_df,
  output_dir   = file.path(tempdir(), "maxentrust_output"),
  lon_col      = "long",
  lat_col      = "lat",
  n_background = 10000L,
  types        = c("linear", "quadratic", "hinge"),
  n_hinges     = 15L,
  max_iter     = 500L,
  seed         = 42L
)

cat("Training AUC :", run_out$evaluation$auc, "\n")
list.files(run_out$output_dir, recursive = TRUE)
```

## 6. Ecological Rigor, Presence-Only Calibration & Spatial `ENMeval` (`v0.3.0`)

### Accessible-area (`M`) polygon masking & spherical quadrature

``` r

# Mask environmental stack to accessible dispersal polygon M (WKT / GeoJSON / .shp)
m_wkt <- "POLYGON ((-98 14, -88 14, -88 22, -98 22, -98 14))"
rast_m <- maxent_rast_mask(rast_env, m_wkt, crop = TRUE)

# Fast low-resolution suitability or covariate preview
preview_m <- maxent_rast_preview(rast_m, max_dim = 128L)

# Spherical cos(lat) quadrature weights for unprojected geographic grids
lat_weights <- maxent_cos_lat_weights(example_occ_df$lat)
```

### Presence-only calibration metrics (`maxent_ipp_loglik`, `maxent_partial_roc`, `maxent_tss`)

``` r

# Held-out inhomogeneous Poisson process (IPP) occurrence-event log-likelihood
ipp <- maxent_ipp_loglik(pres_preds, bg_preds)
ipp$test_gain

# Deterministic bootstrap partial ROC (Peterson et al. 2008) & max TSS
proc <- maxent_partial_roc(pres_preds, bg_preds, omission_threshold = 0.05, seed = 42L)
tss  <- maxent_tss(pres_preds, bg_preds)
```

### Leakage-free nested spatial-block `maxent_enmeval()` & `saveRDS()` persistence

``` r

occ_xy <- as.matrix(example_occ_df[, c("long", "lat")])

ev <- maxent_enmeval(
  data             = rast_m,
  xy               = occ_xy,
  k                = 4L,
  feature_classes  = list("L", "LQ", "LQH"),
  beta_multipliers = c(0.5, 1.0, 2.0, 4.0),
  nested           = TRUE,
  n_threads        = 2L,
  seed             = 42L
)

# Ranked descending by held-out IPP log-likelihood
head(ev$results)
ev$nested_summary

# Transparent RAWSXP persistence across saveRDS / readRDS
rds_file <- tempfile(fileext = ".rds")
saveRDS(ev$best_model, rds_file)
reloaded_model <- readRDS(rds_file)
pred_best <- maxent_project_rast(reloaded_model, rast_m, scale = "cloglog")
```
