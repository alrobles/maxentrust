# maxentrust

> Pure-Rust implementation of Maximum Entropy (Maxent 3.4.4) species
> distribution modeling for R via
> [`savvy`](https://github.com/yutannihilation/savvy), with 1:1 API
> parity with `maxentcpp` and seamless GDAL-free geospatial
> raster/vector delegation to
> [`terrio`](https://github.com/opengeos/terrio).

## Highlights

- **Lightweight Pure-Rust Engine (`savvy` + `rayon`)**: Zero `Rcpp`,
  zero `RcppEigen`, zero `GDAL`, zero `PROJ`, and zero external C/C++
  system libraries required (`1.68x–1.91x` faster single-threaded
  fitting and `4.22x–4.40x` faster spatial projection than `maxentcpp`),
  with `vendor.tar.xz` `< 1 MB` for CRAN offline builds.
- **Native `MaxentRaster` & `Package: terrio` Integration**: Accepts
  `terrio::tr_raster()` (`terrio_rast`), `terrio::tr_vector()`
  (`terrio_vect`), native ESRI ASCII `.asc` grids,
  [`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html),
  and `GridFloat` objects across
  [`maxent_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_rast.md),
  [`maxent_rast_mask()`](https://alrobles.github.io/maxentrust/reference/maxent_rast_mask.md),
  [`maxent_rast_crop()`](https://alrobles.github.io/maxentrust/reference/maxent_rast_crop.md),
  [`maxent_rast_warp()`](https://alrobles.github.io/maxentrust/reference/maxent_rast_warp.md),
  [`maxent_rast_extract()`](https://alrobles.github.io/maxentrust/reference/maxent_rast_extract.md),
  [`maxent_rast_preview()`](https://alrobles.github.io/maxentrust/reference/maxent_rast_preview.md),
  [`maxent_project_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_project_rast.md),
  and
  [`maxent_spatial_cv()`](https://alrobles.github.io/maxentrust/reference/maxent_spatial_cv.md).
- **Ecological Rigor & Transparent
  [`saveRDS()`](https://rdrr.io/r/base/readRDS.html) Persistence**:
  Spherical $`\cos(\varphi)`$ cell-area quadrature weights
  ([`maxent_cos_lat_weights()`](https://alrobles.github.io/maxentrust/reference/maxent_cos_lat_weights.md),
  `area_weights = TRUE`), physiological prior log-offsets
  ([`maxent_set_prior_offsets()`](https://alrobles.github.io/maxentrust/reference/maxent_set_prior_offsets.md)),
  versioned `RAWSXP` model serialization
  ([`saveRDS()`](https://rdrr.io/r/base/readRDS.html) /
  [`readRDS()`](https://rdrr.io/r/base/readRDS.html) works
  out-of-the-box on fitted models), and proper presence-only metrics
  ([`maxent_ipp_loglik()`](https://alrobles.github.io/maxentrust/reference/maxent_ipp_loglik.md),
  [`maxent_partial_roc()`](https://alrobles.github.io/maxentrust/reference/maxent_partial_roc.md),
  [`maxent_tss()`](https://alrobles.github.io/maxentrust/reference/maxent_tss.md)).
- **Sub-Second Warm-Started Paths & Nested Spatial-Block `ENMeval`**:
  Scoped CRAN-safe `rayon` engine
  ([`maxent_regularization_path()`](https://alrobles.github.io/maxentrust/reference/maxent_regularization_path.md),
  [`maxent_spatial_blocks()`](https://alrobles.github.io/maxentrust/reference/maxent_spatial_blocks.md),
  [`maxent_spatial_cv()`](https://alrobles.github.io/maxentrust/reference/maxent_spatial_cv.md),
  [`maxent_enmeval()`](https://alrobles.github.io/maxentrust/reference/maxent_enmeval.md))
  sharing immutable `Arc` feature matrices across folds and threads —
  fitting and evaluating a 144-model hyperparameter grid in
  **`0.127 s`** on 4 threads (**`0.555 s`** single-threaded).
- **100% 161-Symbol Drop-In Parity with `maxentcpp` (184 Total
  Exports)**: Exports all 161 functions of `maxentcpp` v1.0.0 + 12
  native `terrio` spatial functions + 11 `v0.2`/`v0.3` ecological rigor,
  persistence, and spatial CV functions, validated to
  $`\max |\Delta\lambda| \approx 4 \times 10^{-14}`$ against `maxentcpp`
  and $`< 10^{-6}`$ against Java Maxent 3.4.4 golden optimization
  trajectories.
- **4-Mode Cargo Feature & `SpatialBackend` Decoupling**: Optional Cargo
  features `r-ffi` (`dep:savvy`), `terrio-fs` (`dep:terrio`), and
  `parallel` (`dep:rayon`) plus the pure-Rust `SpatialBackend` trait
  (`InMemorySpatialBackend` + `RasterStack`) allow compiling
  `--no-default-features` for zero-dependency WASM targets or standalone
  native CLI/agents.

## Installation

Requires R (\>= 4.1.0) and a standard Rust toolchain (`cargo` and
`rustc >= 1.88.0`):

``` r

# From local source or GitHub:
# remotes::install_github("alrobles/maxentrust")
```

## Quick Start (GDAL-Free `MaxentRaster` Workflow)

``` r

library(maxentrust)

# Inspect pure-Rust + terrio runtime backend
maxentrust_backend_info()

# Open GeoTIFF or ESRI ASCII (.asc) rasters directly via terrio (no GDAL/terra needed)
env_stack <- maxent_rast(c("bio1.tif", "bio12.tif"))
data(example_occ_df)

# Run complete Maxent pipeline (.lambdas, omission & sample prediction CSVs, maxentResults.csv, PNG plots, AUC)
res <- maxent_run(
  species      = "Abeillia_abeillei",
  env_grids    = env_stack,
  occ_df       = example_occ_df,
  output_dir   = file.path(tempdir(), "maxentrust_out"),
  lon_col      = "long",
  lat_col      = "lat",
  n_background = 10000L,
  types        = c("linear", "quadratic", "hinge"),
  n_hinges     = 15L,
  max_iter     = 500L,
  seed         = 42L
)

res$evaluation$auc
```

## Ecological Rigor, `saveRDS()` Persistence & Sub-Second Spatial `ENMeval` (`v0.3.0`)

``` r

# 1. Mask environmental stack to accessible dispersal area M (WKT / GeoJSON / .shp)
m_poly <- "POLYGON ((-98 14, -88 14, -88 22, -98 22, -98 14))"
env_m  <- maxent_rast_mask(env_stack, m_poly, crop = TRUE)

# 2. Leakage-free spatial-block ENMeval sweep ranked by held-out IPP log-likelihood
occ_xy <- as.matrix(example_occ_df[, c("long", "lat")])
ev <- maxent_enmeval(
  data             = env_m,
  xy               = occ_xy,
  k                = 4L,
  feature_classes  = list("L", "LQ", "LQH", "LQHP"),
  beta_multipliers = c(0.5, 1.0, 2.0, 4.0),
  nested           = TRUE,
  n_threads        = 2L,
  seed             = 42L
)
head(ev$results[, c("feature_classes", "beta_multiplier", "test_ipp_loglik", "test_auc")])

# 3. Transparent saveRDS / readRDS persistence (no .lambdas tempfiles needed)
rds_path <- tempfile(fileext = ".rds")
saveRDS(ev$best_model, rds_path)
model_reloaded <- readRDS(rds_path)
suitability    <- maxent_project_rast(model_reloaded, env_m, scale = "cloglog")
```

## Benchmarks vs `maxentcpp` and `maxnet`

Measured on Linux `x86_64` (`R 4.5.2`, portable CRAN `release` build
without `-C target-cpu=native`; full methodology and script in
`benchmarks/benchmark_vs_maxentcpp.R` and `benchmarks/RESULTS.md`):

| Workload | `maxentrust` (ms) | `maxentcpp` (ms) | `maxnet` (ms) | Speedup / Numerical Discrepancy |
|----|---:|---:|---:|----|
| *Abeillia abeillei* LQH fit (`N = 2,444`, `F = 64`) | **4.45** | 7.50 | 227.40 | **1.68x vs `maxentcpp`**, **51.1x vs `maxnet`**, $`\max|\Delta\lambda| = 3.95 \times 10^{-14}`$ |
| Synthetic LQPH fit (`N = 10,150`, `K = 6`, `F = 207`) | **45.47** | 86.74 | 2,777.90 | **1.91x vs `maxentcpp`**, **61.1x vs `maxnet`**, $`\max|\Delta\lambda| = 6.31 \times 10^{-13}`$ |
| Spatial `cloglog` projection (`GridFloat`, `70 x 99`) | **0.47** | 2.05 | — | **4.40x vs `maxentcpp`**, $`\max|\Delta\hat{p}| = 0.0`$ |
| Spatial `cloglog` streaming (`MaxentRaster` / `terrio`) | **0.64** | 2.05 | — | **3.20x vs `maxentcpp`** (out-of-core GeoTIFF) |
| Empirical CDF `MESS` + `MoD` (`70 x 99`) | **0.08** | 0.11 | — | **1.37x vs `maxentcpp`**, $`\max|\Delta\text{MESS}| = 0.0`$ |
| ESRI ASCII (`.asc`) write / read (`70 x 99`) | **0.28 / 0.16** | 0.83 / 0.39 | — | **2.97x / 2.52x vs `maxentcpp`** |
| 144-model spatial `maxent_enmeval` (`4 FC x 9 beta x 4 folds`, 1 / 4 threads) | **555.0 / 127.0** | — | — | **`0.127 s` full 144-model spatial CV sweep (4.37x thread scaling)** |

## License

MIT © Angel Luis Robles Fernandez
