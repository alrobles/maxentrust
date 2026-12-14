# Package index

## Pure-Rust GDAL-Free Spatial Engine (terrio)

Native multi-layer raster stack (`MaxentRaster`) supporting GeoTIFF,
COG, BIL/ENVI, VRT, and ESRI ASCII streaming, cropping, polygon
accessible-area (`M`) masking, COG overview previews, CRS warping, cell
extraction, and out-of-core spatial projection without GDAL or PROJ.

- [`maxentrust_backend_info()`](https://alrobles.github.io/maxentrust/reference/maxentrust_backend_info.md)
  :

  Return Runtime Metadata for the Compiled Rust and `terrio` Backend

- [`maxent_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_rast.md)
  : Create or Open a Pure-Rust GDAL-Free Raster Stack

- [`maxent_rast_info()`](https://alrobles.github.io/maxentrust/reference/maxent_rast_info.md)
  :

  Return Metadata of a `MaxentRaster`

- [`maxent_rast_values()`](https://alrobles.github.io/maxentrust/reference/maxent_rast_values.md)
  :

  Read Cell Values or a Row Strip from a `MaxentRaster`

- [`maxent_rast_extract()`](https://alrobles.github.io/maxentrust/reference/maxent_rast_extract.md)
  :

  Extract Raster Values at Coordinates via Pure-Rust `terrio`

- [`maxent_rast_cells()`](https://alrobles.github.io/maxentrust/reference/maxent_rast_cells.md)
  :

  Query 1-Based Cell Indices on a `MaxentRaster` Without `terra`

- [`maxent_rast_crop()`](https://alrobles.github.io/maxentrust/reference/maxent_rast_crop.md)
  :

  Crop a `MaxentRaster` to a Bounding Box via Pure-Rust `terrio`

- [`maxent_rast_mask()`](https://alrobles.github.io/maxentrust/reference/maxent_rast_mask.md)
  :

  Mask (and Crop) a `MaxentRaster` to an Accessible-Area (`M`) Polygon
  via Pure-Rust `terrio`

- [`maxent_rast_preview()`](https://alrobles.github.io/maxentrust/reference/maxent_rast_preview.md)
  :

  Generate a Downsampled Overview / Thumbnail Preview of a
  `MaxentRaster`

- [`maxent_rast_warp()`](https://alrobles.github.io/maxentrust/reference/maxent_rast_warp.md)
  :

  Reproject and Resample a `MaxentRaster` via Pure-Rust `terrio`

- [`maxent_write_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_write_rast.md)
  :

  Write a `MaxentRaster` to GeoTIFF or ESRI ASCII Grid

- [`maxent_project_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_project_rast.md)
  :

  Stream-Project a Trained Maxent Model onto a `MaxentRaster` via
  Pure-Rust `terrio`

## Warm-Started Regularization Paths & Nested Spatial CV

CRAN-safe scoped `rayon` parallel engine for warm-started descending
beta-multiplier regularization paths, deterministic spatial-block fold
partitioning, spatial cross-validation, and leakage-free nested
`ENMeval`-scale hyperparameter selection ranked by held-out IPP
log-likelihood.

- [`maxent_enmeval()`](https://alrobles.github.io/maxentrust/reference/maxent_enmeval.md)
  : Parallel Spatial-Block Cross-Validation & Leakage-Free Nested
  ENMeval
- [`maxent_spatial_cv()`](https://alrobles.github.io/maxentrust/reference/maxent_spatial_cv.md)
  : Single-Configuration Spatial Cross-Validation for MaxEnt
- [`maxent_spatial_blocks()`](https://alrobles.github.io/maxentrust/reference/maxent_spatial_blocks.md)
  : Deterministic Spatial-Block Fold Assignment
- [`maxent_regularization_path()`](https://alrobles.github.io/maxentrust/reference/maxent_regularization_path.md)
  : Fit a Warm-Started Beta-Multiplier Regularization Path

## End-to-End Workflows, Resampling & Reports

High-level model pipelines, k-fold cross-validation, replicate
ensembles, jackknife variable tests, color palettes, plots, and
Java-Maxent-compatible `.lambdas`, CSV, PNG, and console summary
outputs.

- [`maxent_run()`](https://alrobles.github.io/maxentrust/reference/maxent_run.md)
  : Run a Complete Maxent Species Distribution Modelling Workflow
- [`maxent_cross_validate()`](https://alrobles.github.io/maxentrust/reference/maxent_cross_validate.md)
  : Cross-Validation for Maxent Models
- [`maxent_replicate()`](https://alrobles.github.io/maxentrust/reference/maxent_replicate.md)
  : Replicate Runs for Maxent Models
- [`maxent_jackknife()`](https://alrobles.github.io/maxentrust/reference/maxent_jackknife.md)
  : Jackknife Variable Importance Analysis
- [`maxent_color_ramp()`](https://alrobles.github.io/maxentrust/reference/maxent_color_ramp.md)
  : Generate the Maxent Canonical Color Ramp
- [`maxent_plot_response_curves()`](https://alrobles.github.io/maxentrust/reference/maxent_plot_response_curves.md)
  : Write Response Curve PNGs for All Variables
- [`maxent_plot_variable_importance()`](https://alrobles.github.io/maxentrust/reference/maxent_plot_variable_importance.md)
  : Write a Variable Importance Bar Chart PNG
- [`maxent_write_prediction_png()`](https://alrobles.github.io/maxentrust/reference/maxent_write_prediction_png.md)
  : Write a Maxent Prediction Grid as a PNG Image
- [`maxent_write_omission_csv()`](https://alrobles.github.io/maxentrust/reference/maxent_write_omission_csv.md)
  : Write an Omission / Threshold CSV
- [`maxent_write_sample_predictions()`](https://alrobles.github.io/maxentrust/reference/maxent_write_sample_predictions.md)
  : Write Sample Predictions CSV
- [`maxent_append_results_csv()`](https://alrobles.github.io/maxentrust/reference/maxent_append_results_csv.md)
  : Append a Row to maxentResults.csv
- [`maxent_print_results()`](https://alrobles.github.io/maxentrust/reference/maxent_print_results.md)
  : Print Maxent Model Results

## Model Training, FeaturedSpace & Lambdas I/O

High-level and low-level `FeaturedSpace` constructors (in-memory,
streaming raster, and callback providers), sequential coordinate-descent
fitting, predictions, and `.lambdas` persistence.

- [`maxent_featured_space()`](https://alrobles.github.io/maxentrust/reference/maxent_featured_space.md)
  : Create a FeaturedSpace Object

- [`maxent_featured_space_create()`](https://alrobles.github.io/maxentrust/reference/maxent_featured_space_create.md)
  : Create a FeaturedSpace Object (Low-Level)

- [`maxent_featured_space_from_rast()`](https://alrobles.github.io/maxentrust/reference/maxent_featured_space_from_rast.md)
  : Create a FeaturedSpace Directly from a Raster Stack

- [`maxent_featured_space_from_callback()`](https://alrobles.github.io/maxentrust/reference/maxent_featured_space_from_callback.md)
  : Create a FeaturedSpace from a Streaming Callback Provider

- [`maxent_featured_space_info()`](https://alrobles.github.io/maxentrust/reference/maxent_featured_space_info.md)
  : Get FeaturedSpace Metadata

- [`maxent_space_info()`](https://alrobles.github.io/maxentrust/reference/maxent_space_info.md)
  : Get FeaturedSpace Information

- [`maxent_set_sample_expectations()`](https://alrobles.github.io/maxentrust/reference/maxent_set_sample_expectations.md)
  : Set Sample Expectations for a FeaturedSpace

- [`maxent_cos_lat_weights()`](https://alrobles.github.io/maxentrust/reference/maxent_cos_lat_weights.md)
  :

  Compute Spherical Cell-Area Quadrature Weights (`cos(lat)`)

- [`maxent_set_prior_offsets()`](https://alrobles.github.io/maxentrust/reference/maxent_set_prior_offsets.md)
  : Set Per-Point Prior Log-Offsets on a FeaturedSpace

- [`maxent_fit()`](https://alrobles.github.io/maxentrust/reference/maxent_fit.md)
  : Train a MaxEnt Model

- [`maxent_sequential_fit()`](https://alrobles.github.io/maxentrust/reference/maxent_sequential_fit.md)
  : Train a MaxEnt Model with the Java-Equivalent Sequential Optimizer

- [`maxent_train()`](https://alrobles.github.io/maxentrust/reference/maxent_train.md)
  :

  Train a FeaturedSpace Model (`goodAlpha` Coordinate Sweep)

- [`maxent_train_terra()`](https://alrobles.github.io/maxentrust/reference/maxent_train_terra.md)
  :

  Train MaxEnt Directly from a Raster Stack (`terrio` or `terra`)

- [`maxent_predict_model()`](https://alrobles.github.io/maxentrust/reference/maxent_predict_model.md)
  : Predict with a Trained MaxEnt Model

- [`maxent_predict()`](https://alrobles.github.io/maxentrust/reference/maxent_predict.md)
  : Predict with a Trained FeaturedSpace Model (Low-Level)

- [`maxent_model_loss()`](https://alrobles.github.io/maxentrust/reference/maxent_model_loss.md)
  : Get Model Loss

- [`maxent_get_loss()`](https://alrobles.github.io/maxentrust/reference/maxent_get_loss.md)
  : Get Current Loss of a FeaturedSpace

- [`maxent_model_entropy()`](https://alrobles.github.io/maxentrust/reference/maxent_model_entropy.md)
  : Get Model Entropy

- [`maxent_get_entropy()`](https://alrobles.github.io/maxentrust/reference/maxent_get_entropy.md)
  : Get Entropy of a FeaturedSpace Distribution

- [`maxent_model_weights()`](https://alrobles.github.io/maxentrust/reference/maxent_model_weights.md)
  : Get Model Distribution Weights

- [`maxent_get_weights()`](https://alrobles.github.io/maxentrust/reference/maxent_get_weights.md)
  : Get Current Distribution Weights from a FeaturedSpace

- [`maxent_save_lambdas()`](https://alrobles.github.io/maxentrust/reference/maxent_save_lambdas.md)
  : Save Model Lambdas to File

- [`maxent_write_lambdas()`](https://alrobles.github.io/maxentrust/reference/maxent_write_lambdas.md)
  : Write Feature Lambdas to a File

- [`maxent_load_lambdas()`](https://alrobles.github.io/maxentrust/reference/maxent_load_lambdas.md)
  : Load Model Lambdas from File

- [`maxent_read_lambdas()`](https://alrobles.github.io/maxentrust/reference/maxent_read_lambdas.md)
  : Read Feature Lambdas from a File

- [`maxent_extract_lambdas()`](https://alrobles.github.io/maxentrust/reference/maxent_extract_lambdas.md)
  : Extract Lambda Values from a Maxent Run Result

- [`maxent_serialize_model()`](https://alrobles.github.io/maxentrust/reference/maxent_serialize_model.md)
  : Serialize a Fitted MaxEnt Model to a Raw Byte Vector

- [`maxent_unserialize_model()`](https://alrobles.github.io/maxentrust/reference/maxent_unserialize_model.md)
  : Unserialize a Fitted MaxEnt Model from a Raw Byte Vector

- [`maxent_raster_sample_indices()`](https://alrobles.github.io/maxentrust/reference/maxent_raster_sample_indices.md)
  : Convert 1-Based Raster Cell Indices to 0-Based Finite-Stream Indices

- [`maxent_extract_occurrence_env_terra()`](https://alrobles.github.io/maxentrust/reference/maxent_extract_occurrence_env_terra.md)
  : Extract Environmental Values for Occurrences from a Raster Stack

## Basis Features & Feature Generation

Linear, quadratic, product, threshold, forward/reverse hinge, and binary
categorical basis feature constructors and automatic feature generation.

- [`maxent_generate_features()`](https://alrobles.github.io/maxentrust/reference/maxent_generate_features.md)
  : Generate Features from Environmental Variable Data
- [`generate_features()`](https://alrobles.github.io/maxentrust/reference/generate_features.md)
  : Generate Features from a List of Environmental Variable Vectors
- [`maxent_linear_feature()`](https://alrobles.github.io/maxentrust/reference/maxent_linear_feature.md)
  : Create a Linear Feature
- [`create_linear_feature()`](https://alrobles.github.io/maxentrust/reference/create_linear_feature.md)
  : Create a LinearFeature Object
- [`maxent_quadratic_feature()`](https://alrobles.github.io/maxentrust/reference/maxent_quadratic_feature.md)
  : Create a Quadratic Feature
- [`create_quadratic_feature()`](https://alrobles.github.io/maxentrust/reference/create_quadratic_feature.md)
  : Create a QuadraticFeature Object
- [`maxent_product_feature()`](https://alrobles.github.io/maxentrust/reference/maxent_product_feature.md)
  : Create a Product Feature
- [`create_product_feature()`](https://alrobles.github.io/maxentrust/reference/create_product_feature.md)
  : Create a ProductFeature Object
- [`maxent_threshold_feature()`](https://alrobles.github.io/maxentrust/reference/maxent_threshold_feature.md)
  : Create a Threshold Feature
- [`create_threshold_feature()`](https://alrobles.github.io/maxentrust/reference/create_threshold_feature.md)
  : Create a ThresholdFeature Object
- [`maxent_hinge_feature()`](https://alrobles.github.io/maxentrust/reference/maxent_hinge_feature.md)
  : Create a Hinge Feature
- [`create_hinge_feature()`](https://alrobles.github.io/maxentrust/reference/create_hinge_feature.md)
  : Create a HingeFeature Object
- [`maxent_binary_feature()`](https://alrobles.github.io/maxentrust/reference/maxent_binary_feature.md)
  : Create a Binary (Categorical Indicator) Feature
- [`create_binary_feature()`](https://alrobles.github.io/maxentrust/reference/create_binary_feature.md)
  : Create a BinaryFeature Object (Categorical Indicator)
- [`maxent_feature_eval()`](https://alrobles.github.io/maxentrust/reference/maxent_feature_eval.md)
  : Evaluate a Feature at a Given 1-Based Index
- [`feature_eval()`](https://alrobles.github.io/maxentrust/reference/feature_eval.md)
  : Evaluate a Feature at a Given 0-Based Index
- [`maxent_feature_info()`](https://alrobles.github.io/maxentrust/reference/maxent_feature_info.md)
  : Get Feature Properties
- [`feature_get_info()`](https://alrobles.github.io/maxentrust/reference/feature_get_info.md)
  : Get Feature Metadata

## Spatial Projection, Clamping & MESS Novelty

Spatial grid projection in Java Maxent `raw`, `logistic`, and `cloglog`
scales, point extraction, environmental clamping, and Multivariate
Environmental Similarity Surfaces (MESS / MoD).

- [`maxent_project_cloglog()`](https://alrobles.github.io/maxentrust/reference/maxent_project_cloglog.md)
  : Project Model onto Grids (Cloglog Output)
- [`maxent_project_logistic()`](https://alrobles.github.io/maxentrust/reference/maxent_project_logistic.md)
  : Project Model onto Grids (Logistic Output)
- [`maxent_project_raw()`](https://alrobles.github.io/maxentrust/reference/maxent_project_raw.md)
  : Project Model onto Grids (Raw Output)
- [`project_cloglog()`](https://alrobles.github.io/maxentrust/reference/project_cloglog.md)
  : Project Model onto Grids (Java-Compatible Cloglog Output, Low-Level)
- [`project_logistic()`](https://alrobles.github.io/maxentrust/reference/project_logistic.md)
  : Project Model onto Grids (Java-Compatible Logistic Output,
  Low-Level)
- [`project_raw()`](https://alrobles.github.io/maxentrust/reference/project_raw.md)
  : Project Model onto Grids (Java-Compatible Raw Output, Low-Level)
- [`project_cloglog_deprecated()`](https://alrobles.github.io/maxentrust/reference/project_cloglog_deprecated.md)
  : Project Model onto Grids (Unnormalized Cloglog Output, Deprecated
  Low-Level)
- [`project_logistic_deprecated()`](https://alrobles.github.io/maxentrust/reference/project_logistic_deprecated.md)
  : Project Model onto Grids (Unnormalized Logistic Output, Deprecated
  Low-Level)
- [`project_raw_deprecated()`](https://alrobles.github.io/maxentrust/reference/project_raw_deprecated.md)
  : Project Model onto Grids (Unnormalized Raw Output, Deprecated
  Low-Level)
- [`maxent_extract_predictions_cloglog()`](https://alrobles.github.io/maxentrust/reference/maxent_extract_predictions_cloglog.md)
  : Extract Cloglog Predictions at Sample Locations
- [`maxent_extract_predictions_logistic()`](https://alrobles.github.io/maxentrust/reference/maxent_extract_predictions_logistic.md)
  : Extract Logistic Predictions at Sample Locations
- [`maxent_extract_predictions_raw()`](https://alrobles.github.io/maxentrust/reference/maxent_extract_predictions_raw.md)
  : Extract Raw Predictions at Sample Locations
- [`extract_predictions_raw()`](https://alrobles.github.io/maxentrust/reference/extract_predictions_raw.md)
  : Extract Java-Compatible Raw Predictions at Sample Locations
  (Low-Level)
- [`extract_predictions_deprecated()`](https://alrobles.github.io/maxentrust/reference/extract_predictions_deprecated.md)
  : Extract Unnormalized Predictions at Sample Locations (Deprecated
  Low-Level)
- [`maxent_clamp()`](https://alrobles.github.io/maxentrust/reference/maxent_clamp.md)
  : Clamp Environmental Grids
- [`clamp_grids()`](https://alrobles.github.io/maxentrust/reference/clamp_grids.md)
  : Clamp Environmental Grids (Low-Level)
- [`maxent_variable_ranges()`](https://alrobles.github.io/maxentrust/reference/maxent_variable_ranges.md)
  : Compute Variable Ranges from Grids
- [`compute_variable_ranges()`](https://alrobles.github.io/maxentrust/reference/compute_variable_ranges.md)
  : Compute Variable Ranges from Grids (Low-Level)
- [`maxent_mess()`](https://alrobles.github.io/maxentrust/reference/maxent_mess.md)
  : Compute MESS (Multivariate Environmental Similarity Surface)
- [`compute_mess()`](https://alrobles.github.io/maxentrust/reference/compute_mess.md)
  : Compute MESS (Multivariate Environmental Similarity Surface)
  (Low-Level)
- [`maxent_mess_range()`](https://alrobles.github.io/maxentrust/reference/maxent_mess_range.md)
  : Compute MESS from Min/Max Ranges
- [`compute_mess_range()`](https://alrobles.github.io/maxentrust/reference/compute_mess_range.md)
  : Compute MESS from Min/Max Ranges (Low-Level)

## Model Evaluation & Diagnostics

Held-out inhomogeneous Poisson process (IPP) occurrence-event
log-likelihood, bootstrap partial ROC (pROC), threshold-optimized True
Skill Statistic (TSS), ROC AUC, maximum Cohen’s Kappa, correlation,
log-loss, squared error, misclassification rate, variable importance,
and marginal response curves.

- [`maxent_ipp_loglik()`](https://alrobles.github.io/maxentrust/reference/maxent_ipp_loglik.md)
  : Compute Held-Out IPP Occurrence-Event Log-Likelihood
- [`maxent_partial_roc()`](https://alrobles.github.io/maxentrust/reference/maxent_partial_roc.md)
  : Compute Bootstrap Partial ROC (pROC)
- [`maxent_tss()`](https://alrobles.github.io/maxentrust/reference/maxent_tss.md)
  : Compute Threshold-Optimized True Skill Statistic (TSS)
- [`maxent_evaluate()`](https://alrobles.github.io/maxentrust/reference/maxent_evaluate.md)
  : Full Model Evaluation
- [`eval_model()`](https://alrobles.github.io/maxentrust/reference/eval_model.md)
  : Full Model Evaluation (Low-Level)
- [`maxent_auc()`](https://alrobles.github.io/maxentrust/reference/maxent_auc.md)
  : Compute AUC (Area Under the ROC Curve)
- [`eval_auc()`](https://alrobles.github.io/maxentrust/reference/eval_auc.md)
  : Compute AUC (Area Under the ROC Curve) (Low-Level)
- [`maxent_correlation()`](https://alrobles.github.io/maxentrust/reference/maxent_correlation.md)
  : Compute Pearson Correlation
- [`eval_correlation()`](https://alrobles.github.io/maxentrust/reference/eval_correlation.md)
  : Compute Pearson Correlation (Low-Level)
- [`maxent_logloss()`](https://alrobles.github.io/maxentrust/reference/maxent_logloss.md)
  : Compute Log-Loss
- [`eval_logloss()`](https://alrobles.github.io/maxentrust/reference/eval_logloss.md)
  : Compute Log-Loss (Low-Level)
- [`maxent_square_error()`](https://alrobles.github.io/maxentrust/reference/maxent_square_error.md)
  : Compute Mean Squared Error
- [`eval_square_error()`](https://alrobles.github.io/maxentrust/reference/eval_square_error.md)
  : Compute Mean Squared Error (Low-Level)
- [`maxent_misclassification()`](https://alrobles.github.io/maxentrust/reference/maxent_misclassification.md)
  : Compute Misclassification Rate
- [`eval_misclassification()`](https://alrobles.github.io/maxentrust/reference/eval_misclassification.md)
  : Compute Misclassification Rate (Low-Level)
- [`maxent_percent_contribution()`](https://alrobles.github.io/maxentrust/reference/maxent_percent_contribution.md)
  : Compute Percent Contribution
- [`compute_percent_contribution()`](https://alrobles.github.io/maxentrust/reference/compute_percent_contribution.md)
  : Compute Percent Contribution (Low-Level)
- [`maxent_permutation_importance()`](https://alrobles.github.io/maxentrust/reference/maxent_permutation_importance.md)
  : Compute Permutation Importance
- [`compute_permutation_importance()`](https://alrobles.github.io/maxentrust/reference/compute_permutation_importance.md)
  : Compute Permutation Importance (Low-Level)
- [`maxent_response_curve()`](https://alrobles.github.io/maxentrust/reference/maxent_response_curve.md)
  : Compute Marginal Response Curve
- [`compute_response_curve()`](https://alrobles.github.io/maxentrust/reference/compute_response_curve.md)
  : Compute Java-Compatible Marginal Response Curve (Low-Level)
- [`compute_response_curve_deprecated()`](https://alrobles.github.io/maxentrust/reference/compute_response_curve_deprecated.md)
  : Compute Unnormalized Marginal Response Curve (Deprecated Low-Level)
- [`maxent_response_curve_fixed()`](https://alrobles.github.io/maxentrust/reference/maxent_response_curve_fixed.md)
  : Compute Response Curve with Fixed Values
- [`compute_response_curve_fixed()`](https://alrobles.github.io/maxentrust/reference/compute_response_curve_fixed.md)
  : Compute Java-Compatible Response Curve with Fixed Values (Low-Level)
- [`compute_response_curve_fixed_deprecated()`](https://alrobles.github.io/maxentrust/reference/compute_response_curve_fixed_deprecated.md)
  : Compute Unnormalized Response Curve with Fixed Values (Deprecated
  Low-Level)

## Spatial Grids, Occurrences, Samples, Layers & CSV I/O

`GridDimension`, `GridFloat`, ESRI ASCII (`.asc`) and raster grid I/O,
`terra` conversion bridges, occurrence & background helpers,
missing-data utilities, `Sample` and `Layer` objects, and streaming CSV
readers/writers.

- [`maxent_dimension()`](https://alrobles.github.io/maxentrust/reference/maxent_dimension.md)
  : Create a Grid Dimension Object

- [`create_grid_dimension()`](https://alrobles.github.io/maxentrust/reference/create_grid_dimension.md)
  : Create a GridDimension Object

- [`get_grid_dimension_info()`](https://alrobles.github.io/maxentrust/reference/get_grid_dimension_info.md)
  : Get Grid Dimension Properties

- [`coords_to_rowcol()`](https://alrobles.github.io/maxentrust/reference/coords_to_rowcol.md)
  : Convert Geographic Coordinates to Row and Column Indices

- [`maxent_grid()`](https://alrobles.github.io/maxentrust/reference/maxent_grid.md)
  : Create a Grid Object

- [`create_grid_float()`](https://alrobles.github.io/maxentrust/reference/create_grid_float.md)
  : Create a Float Grid Object

- [`maxent_grid_info()`](https://alrobles.github.io/maxentrust/reference/maxent_grid_info.md)
  : Get Grid Information

- [`grid_float_info()`](https://alrobles.github.io/maxentrust/reference/grid_float_info.md)
  :

  Get Grid Information for a `GridFloat` (Low-Level)

- [`maxent_grid_from_matrix()`](https://alrobles.github.io/maxentrust/reference/maxent_grid_from_matrix.md)
  : Create a Grid from an R Matrix

- [`grid_from_matrix()`](https://alrobles.github.io/maxentrust/reference/grid_from_matrix.md)
  : Set Grid Values In-Place from a Matrix

- [`grid_float_from_matrix()`](https://alrobles.github.io/maxentrust/reference/grid_float_from_matrix.md)
  :

  Create a `GridFloat` from an R Matrix (Low-Level)

- [`maxent_grid_to_matrix()`](https://alrobles.github.io/maxentrust/reference/maxent_grid_to_matrix.md)
  : Convert Grid to R Matrix

- [`grid_to_matrix()`](https://alrobles.github.io/maxentrust/reference/grid_to_matrix.md)
  : Get Grid as Raw Numeric Matrix

- [`grid_float_to_matrix()`](https://alrobles.github.io/maxentrust/reference/grid_float_to_matrix.md)
  :

  Extract Data from a `GridFloat` as an R Matrix (Low-Level)

- [`maxent_grid_from_terra()`](https://alrobles.github.io/maxentrust/reference/maxent_grid_from_terra.md)
  :

  Convert a
  [`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html)
  or `MaxentRaster` to a `GridFloat`

- [`maxent_grid_to_terra()`](https://alrobles.github.io/maxentrust/reference/maxent_grid_to_terra.md)
  :

  Convert a `GridFloat` (or `MaxentRaster`) to a
  [`terra::SpatRaster`](https://rspatial.github.io/terra/reference/SpatRaster-class.html)

- [`grid_get_value()`](https://alrobles.github.io/maxentrust/reference/grid_get_value.md)
  : Get Grid Value

- [`grid_get_values_batch()`](https://alrobles.github.io/maxentrust/reference/grid_get_values_batch.md)
  : Extract Multiple Values from a Grid at Given Row/Col Indices (Batch)

- [`grid_set_value()`](https://alrobles.github.io/maxentrust/reference/grid_set_value.md)
  : Set Grid Value

- [`grid_has_data()`](https://alrobles.github.io/maxentrust/reference/grid_has_data.md)
  : Check if Grid Cell Has Valid Data

- [`maxent_read_asc()`](https://alrobles.github.io/maxentrust/reference/maxent_read_asc.md)
  : Read an ESRI ASCII Grid File

- [`grid_read_asc()`](https://alrobles.github.io/maxentrust/reference/grid_read_asc.md)
  :

  Read an ESRI ASCII Grid (`.asc`) File (Low-Level)

- [`maxent_write_asc()`](https://alrobles.github.io/maxentrust/reference/maxent_write_asc.md)
  : Write a Grid to ESRI ASCII Format

- [`grid_write_asc()`](https://alrobles.github.io/maxentrust/reference/grid_write_asc.md)
  :

  Write a Float Grid to an ESRI ASCII (`.asc`) File (Low-Level)

- [`maxent_read_grid()`](https://alrobles.github.io/maxentrust/reference/maxent_read_grid.md)
  : Read a Grid File (Auto-Detect Format)

- [`grid_read_file()`](https://alrobles.github.io/maxentrust/reference/grid_read_file.md)
  :

  Read a Grid from File (Auto-Detect Format via Native ASC or `terrio`)

- [`maxent_read_occurrences()`](https://alrobles.github.io/maxentrust/reference/maxent_read_occurrences.md)
  : Read Species Occurrence Data

- [`maxent_background_indices()`](https://alrobles.github.io/maxentrust/reference/maxent_background_indices.md)
  : Generate Background Sample Indices

- [`maxent_complete_cases()`](https://alrobles.github.io/maxentrust/reference/maxent_complete_cases.md)
  : Remove Samples with Missing Environmental Data

- [`maxent_impute_means()`](https://alrobles.github.io/maxentrust/reference/maxent_impute_means.md)
  : Replace Missing Values with Variable Means

- [`maxent_sample()`](https://alrobles.github.io/maxentrust/reference/maxent_sample.md)
  : Create a MaxEnt Sample Object

- [`create_sample()`](https://alrobles.github.io/maxentrust/reference/create_sample.md)
  : Create a Sample Object

- [`get_sample_info()`](https://alrobles.github.io/maxentrust/reference/get_sample_info.md)
  : Get Sample Properties

- [`sample_get_feature()`](https://alrobles.github.io/maxentrust/reference/sample_get_feature.md)
  : Get Feature Value from a Sample

- [`sample_set_feature()`](https://alrobles.github.io/maxentrust/reference/sample_set_feature.md)
  : Set Feature Value on a Sample

- [`print(`*`<maxent_sample>`*`)`](https://alrobles.github.io/maxentrust/reference/print.maxent_sample.md)
  : Print Sample Information

- [`maxent_layer()`](https://alrobles.github.io/maxentrust/reference/maxent_layer.md)
  : Create a Layer Metadata Object

- [`create_layer()`](https://alrobles.github.io/maxentrust/reference/create_layer.md)
  : Create a Layer Metadata Object (Low-Level)

- [`maxent_layer_info()`](https://alrobles.github.io/maxentrust/reference/maxent_layer_info.md)
  : Get Layer Metadata

- [`get_layer_info()`](https://alrobles.github.io/maxentrust/reference/get_layer_info.md)
  : Get Layer Metadata (Low-Level)

- [`maxent_layer_name()`](https://alrobles.github.io/maxentrust/reference/maxent_layer_name.md)
  : Extract Layer Name from a File Path

- [`layer_name_from_path()`](https://alrobles.github.io/maxentrust/reference/layer_name_from_path.md)
  : Extract a Layer Name from a File Path (Low-Level)

- [`maxent_csv_open()`](https://alrobles.github.io/maxentrust/reference/maxent_csv_open.md)
  : Open a CSV File for Reading

- [`csv_open()`](https://alrobles.github.io/maxentrust/reference/csv_open.md)
  : Open a CSV File for Streaming Reading (Low-Level)

- [`maxent_csv_headers()`](https://alrobles.github.io/maxentrust/reference/maxent_csv_headers.md)
  : Get CSV Column Headers

- [`csv_headers()`](https://alrobles.github.io/maxentrust/reference/csv_headers.md)
  : Get CSV Column Headers (Low-Level)

- [`maxent_csv_next()`](https://alrobles.github.io/maxentrust/reference/maxent_csv_next.md)
  : Read the Next CSV Record

- [`csv_next_record()`](https://alrobles.github.io/maxentrust/reference/csv_next_record.md)
  : Read the Next CSV Record (Low-Level)

- [`maxent_csv_read_column()`](https://alrobles.github.io/maxentrust/reference/maxent_csv_read_column.md)
  : Read an Entire Column as Doubles

- [`csv_read_double_column()`](https://alrobles.github.io/maxentrust/reference/csv_read_double_column.md)
  : Read an Entire Named Column as Doubles (Low-Level)

- [`maxent_csv_close()`](https://alrobles.github.io/maxentrust/reference/maxent_csv_close.md)
  : Close a CSV Reader

- [`csv_close()`](https://alrobles.github.io/maxentrust/reference/csv_close.md)
  :

  Close a `CsvReader` (Low-Level)

- [`maxent_csv_write_open()`](https://alrobles.github.io/maxentrust/reference/maxent_csv_write_open.md)
  : Open a CSV File for Writing

- [`csv_writer_open()`](https://alrobles.github.io/maxentrust/reference/csv_writer_open.md)
  : Open a CSV File for Streaming Writing (Low-Level)

- [`maxent_csv_write()`](https://alrobles.github.io/maxentrust/reference/maxent_csv_write.md)
  : Write a String Value to the Current CSV Row

- [`csv_writer_print()`](https://alrobles.github.io/maxentrust/reference/csv_writer_print.md)
  : Write a String Value into the Current Row of a CSV (Low-Level)

- [`maxent_csv_write_num()`](https://alrobles.github.io/maxentrust/reference/maxent_csv_write_num.md)
  : Write a Numeric Value to the Current CSV Row

- [`csv_writer_print_double()`](https://alrobles.github.io/maxentrust/reference/csv_writer_print_double.md)
  : Write a Numeric Value into the Current Row of a CSV (Low-Level)

- [`maxent_csv_write_row()`](https://alrobles.github.io/maxentrust/reference/maxent_csv_write_row.md)
  : Flush the Current Row to the CSV File

- [`csv_writer_println()`](https://alrobles.github.io/maxentrust/reference/csv_writer_println.md)
  : Flush the Current CSV Row to Disk (Low-Level)

- [`maxent_csv_write_close()`](https://alrobles.github.io/maxentrust/reference/maxent_csv_write_close.md)
  : Close a CSV Writer

- [`csv_writer_close()`](https://alrobles.github.io/maxentrust/reference/csv_writer_close.md)
  :

  Close a `CsvWriter` (Low-Level)

## Bundled Example Datasets

Empirical occurrence records bundled for examples, tests, and
benchmarks.

- [`example_occ_df`](https://alrobles.github.io/maxentrust/reference/example_occ_df.md)
  : Example Species Occurrence Dataset
