# maxentrust 0.5.0

* **Classic Java MaxEnt 3.4.4 Parity (`java_compat.rs`)**:
  * Added `reg_schedule = c("uniform", "java")` to `maxent_sequential_fit()`
    matching Phillips & Dudik (2008) per-class regularization multipliers.
  * Added `types = "auto"` (Java 3.4+ sample-size thresholds) and
    `types = "auto_3.3"` feature-class selection in `maxent_generate_features()`.
  * Added post-op `QuadraticJava` / `ProductJava` evaluation (`java_compat.rs`),
    Java `.lambdas` format I/O (`maxent_write_lambdas()` / `maxent_read_lambdas()`),
    and golden Java 3.4.4 trajectory parity tests (`test-java-classic-parity.R`).
* **Core Kernels for Downstream `xmaxentrust`**:
  * Added warm-start support (`Sequential::set_warm_start(true)`), selective
    active-column `eval_loss_and_grad`, single-column `centered_cov_column`
    ($O(N)$ per pivot), and `centered_variance_diag`.

# maxentrust 0.4.0

* **Lightweight CRAN-Ready Architecture & `Package: terrio` Delegation**:
  * Split the Rust workspace into a pure-Rust `lib` core crate
    (`src/rust/core/`, `crate-type = ["lib"]`) and a thin `savvy` FFI
    wrapper (`src/rust/`, `crate-type = ["staticlib"]`), eliminating staticlib
    bloat for downstream Rust consumers and adding `[profile.dev]` /
    `[profile.test]` `strip = "debuginfo"`.
  * Removed the vendored `terrio 0.13.1` dependency tree from `maxentrust`'s
    CRAN tarball (`vendor.tar.xz` reduced from ~142 crates / ~21 MiB to ~16
    crates / `< 1 MiB`), lowering MSRV to `rustc >= 1.88.0`.
  * Generalized `SpatialBackend`, `SpatialRasterBackgroundProvider`,
    `Projection::project_spatial_backend_with_observer`, `importance`, and
    `response_curve` over `&dyn SpatialBackend`, enabling direct streaming
    interoperability with `Package: terrio` (`>= 0.15.0`, `terrio_rast` /
    `terrio_vect`) as well as `terra::SpatRaster` and native `.asc` grids.
* **CRAN & Cross-Platform Check Polish**:
  * Replaced all 16 `\dontrun{}` example blocks with fast, self-contained
    runnable `@examples`.
  * Fixed Windows `R CMD check` `system2()` argument handling in
    `test-quadrature-offsets-rds.R`.

# maxentrust 0.3.0

* **Sub-second parallel hyperparameter sweeps & leakage-free nested spatial CV**:
  * Added optional `parallel` Cargo feature (`rayon 1.12.0`, enabled by default
    with zero extra dependency crates) inside `#![forbid(unsafe_code)]`
    `parallel_cv.rs`, strictly enforcing CRAN thread policies (`n_threads = 1L`
    by default; capped to `<= 2` when `_R_CHECK_LIMIT_CORES_` is active and
    honoring `OMP_THREAD_LIMIT`) via scoped `ThreadPoolBuilder` pools without
    touching the global Rayon pool.
  * Refactored `FeaturedSpace` to store `feature_matrix` and `col_supports`
    behind `Arc` (`SharedFeatureSpace`), enabling zero-copy $O(N + J)$
    `fork_workspace` cloning across folds and threads.
  * Added `maxent_regularization_path()` for warm-started descending
    $\beta$-multiplier sequences (`set_lambdas` warm-starts across shared basis
    matrices).
  * Added `maxent_spatial_blocks()` (`"checkerboard"`, `"grid"`, `"lat_bands"`),
    `maxent_spatial_cv()`, and `maxent_enmeval()` for parallel and nested
    leakage-free spatial-block cross-validation ranked by held-out IPP
    log-likelihood (`0.127 s` on 4 threads / `0.555 s` single-threaded for a
    144-model 4-feature-class $\times$ 9-$\beta$ $\times$ 4-fold sweep).
* **Decoupled `SpatialBackend` trait seam (`spatial_backend.rs`)**:
  * Added `#![forbid(unsafe_code)]` `SpatialBackend` trait with
    `InMemorySpatialBackend` (always available, including `--no-default-features`
    WASM builds) and `RasterStack` (`terrio-fs`), preparing a clean C-ABI seam
    for `rterrio-ffi` in `v1.0`.
* **Ecological rigor, out-of-core streaming & transparent `saveRDS()` persistence**:
  * Added Soberon-Peterson accessible-area (`M`) polygon masking
    (`maxent_rast_mask()` supporting WKT, GeoJSON, and Shapefile inputs),
    resampled COG/overview previews (`maxent_rast_preview()`), on-the-fly CRS
    transformation in `maxent_rast_extract(..., crs = ...)`, cached
    `Arc<Mutex<LazyRaster>>` handles, and true out-of-core `f32` strip-to-GeoTIFF
    streaming in `maxent_project_rast(..., filename = ...)`.
  * Added spherical cell-area quadrature weights (`maxent_cos_lat_weights()`,
    `bias_weights`, and `area_weights = TRUE` on geographic `EPSG:4326` rasters)
    and physiological prior log-offsets (`maxent_set_prior_offsets()`,
    `prior_offsets`) to `FeaturedSpace`.
  * Added versioned `RAWSXP` model serialization (`maxent_serialize_model()`,
    `maxent_unserialize_model()`) embedded automatically on fitted
    `MaxentFeaturedSpace` objects so models survive `saveRDS()` / `readRDS()`,
    `targets`, and parallel workers transparently without `.lambdas` tempfiles.
  * Added proper presence-only calibration and discrimination metrics:
    held-out inhomogeneous Poisson process occurrence-event log-likelihood
    (`maxent_ipp_loglik()`), deterministic bootstrap Partial ROC
    (`maxent_partial_roc()`), and threshold-optimized True Skill Statistic
    (`maxent_tss()`).

# maxentrust 0.1.0

* Initial release of `maxentrust`, a 100% pure-Rust implementation of the
  Maximum Entropy (Maxent 3.4.4) species distribution modeling engine for R.
* Zero-copy Rust-to-R FFI bindings via `savvy` (`0.11.0`), eliminating `Rcpp`
  and `RcppEigen` compile-time dependencies.
* Native GDAL-free and PROJ-free geospatial raster engine via `terrio`
  (`0.13.1`, `MaxentRaster` / `maxent_rast()`), supporting lazy and in-memory
  GeoTIFF, BigTIFF, Cloud Optimized GeoTIFF (COG), ESRI ASCII Grid (`.asc`),
  BIL/ENVI, and VRT streaming, spatial cropping (`maxent_rast_crop()`), CRS
  warping (`maxent_rast_warp()`), coordinate extraction
  (`maxent_rast_extract()`, `maxent_rast_cells()`), out-of-core training
  (`maxent_featured_space_from_rast()`), and row-strip spatial projection
  (`maxent_project_rast()`), plus seamless interoperability with
  `terra::SpatRaster`.
* 100% 1:1 API parity with all 161 exported functions and S3 methods of
  `maxentcpp` v1.0.0 across spatial grids, basis features (`linear`,
  `quadratic`, `product`, `threshold`, forward/reverse `hinge`, and `binary`
  categorical indicators), sequential coordinate-descent optimization,
  `.lambdas` persistence, spatial projections (`raw`, `logistic`, `cloglog`),
  clamping, Multivariate Environmental Similarity Surfaces (`MESS` / `MoD`),
  ROC AUC / Cohen's Kappa evaluation, variable importance, marginal response
  curves, k-fold cross-validation, replicate ensembles, jackknife analyses, and
  one-call `maxent_run()` reports.
* Decoupled Cargo feature flags (`r-ffi` and `terrio-fs`, enabled by default)
  allowing the mathematical Maxent core to compile as a zero-dependency pure
  Rust library (`--no-default-features`) or standalone geospatial engine
  (`--no-default-features --features terrio-fs`).
