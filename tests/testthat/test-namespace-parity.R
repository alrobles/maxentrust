# Automated 161-symbol NAMESPACE parity audit against maxentcpp v1.0.0
# plus verification of S3 method registrations and the 10 GDAL-free terrio exports.

test_that("maxentrust exports all 161 maxentcpp symbols, S3 methods, and 10 terrio symbols", {
  maxentcpp_exports <- c(
    "clamp_grids",
    "compute_mess",
    "compute_mess_range",
    "compute_percent_contribution",
    "compute_permutation_importance",
    "compute_response_curve",
    "compute_response_curve_deprecated",
    "compute_response_curve_fixed",
    "compute_response_curve_fixed_deprecated",
    "compute_variable_ranges",
    "coords_to_rowcol",
    "create_binary_feature",
    "create_grid_dimension",
    "create_grid_float",
    "create_hinge_feature",
    "create_layer",
    "create_linear_feature",
    "create_product_feature",
    "create_quadratic_feature",
    "create_sample",
    "create_threshold_feature",
    "csv_close",
    "csv_headers",
    "csv_next_record",
    "csv_open",
    "csv_read_double_column",
    "csv_writer_close",
    "csv_writer_open",
    "csv_writer_print",
    "csv_writer_print_double",
    "csv_writer_println",
    "eval_auc",
    "eval_correlation",
    "eval_logloss",
    "eval_misclassification",
    "eval_model",
    "eval_square_error",
    "extract_predictions_deprecated",
    "extract_predictions_raw",
    "feature_eval",
    "feature_get_info",
    "generate_features",
    "get_grid_dimension_info",
    "get_layer_info",
    "get_sample_info",
    "grid_float_from_matrix",
    "grid_float_info",
    "grid_float_to_matrix",
    "grid_from_matrix",
    "grid_get_value",
    "grid_get_values_batch",
    "grid_has_data",
    "grid_read_asc",
    "grid_read_file",
    "grid_set_value",
    "grid_to_matrix",
    "grid_write_asc",
    "layer_name_from_path",
    "maxent_append_results_csv",
    "maxent_auc",
    "maxent_background_indices",
    "maxent_binary_feature",
    "maxent_clamp",
    "maxent_color_ramp",
    "maxent_complete_cases",
    "maxent_correlation",
    "maxent_cross_validate",
    "maxent_csv_close",
    "maxent_csv_headers",
    "maxent_csv_next",
    "maxent_csv_open",
    "maxent_csv_read_column",
    "maxent_csv_write",
    "maxent_csv_write_close",
    "maxent_csv_write_num",
    "maxent_csv_write_open",
    "maxent_csv_write_row",
    "maxent_dimension",
    "maxent_evaluate",
    "maxent_extract_lambdas",
    "maxent_extract_occurrence_env_terra",
    "maxent_extract_predictions_cloglog",
    "maxent_extract_predictions_logistic",
    "maxent_extract_predictions_raw",
    "maxent_feature_eval",
    "maxent_feature_info",
    "maxent_featured_space",
    "maxent_featured_space_create",
    "maxent_featured_space_from_callback",
    "maxent_featured_space_from_rast",
    "maxent_featured_space_info",
    "maxent_fit",
    "maxent_generate_features",
    "maxent_get_entropy",
    "maxent_get_loss",
    "maxent_get_weights",
    "maxent_grid",
    "maxent_grid_from_matrix",
    "maxent_grid_from_terra",
    "maxent_grid_info",
    "maxent_grid_to_matrix",
    "maxent_grid_to_terra",
    "maxent_hinge_feature",
    "maxent_impute_means",
    "maxent_jackknife",
    "maxent_layer",
    "maxent_layer_info",
    "maxent_layer_name",
    "maxent_linear_feature",
    "maxent_load_lambdas",
    "maxent_logloss",
    "maxent_mess",
    "maxent_mess_range",
    "maxent_misclassification",
    "maxent_model_entropy",
    "maxent_model_loss",
    "maxent_model_weights",
    "maxent_percent_contribution",
    "maxent_permutation_importance",
    "maxent_plot_response_curves",
    "maxent_plot_variable_importance",
    "maxent_predict",
    "maxent_predict_model",
    "maxent_print_results",
    "maxent_product_feature",
    "maxent_project_cloglog",
    "maxent_project_logistic",
    "maxent_project_raw",
    "maxent_quadratic_feature",
    "maxent_raster_sample_indices",
    "maxent_read_asc",
    "maxent_read_grid",
    "maxent_read_lambdas",
    "maxent_read_occurrences",
    "maxent_replicate",
    "maxent_response_curve",
    "maxent_response_curve_fixed",
    "maxent_run",
    "maxent_sample",
    "maxent_save_lambdas",
    "maxent_sequential_fit",
    "maxent_set_sample_expectations",
    "maxent_space_info",
    "maxent_square_error",
    "maxent_threshold_feature",
    "maxent_train",
    "maxent_train_terra",
    "maxent_variable_ranges",
    "maxent_write_asc",
    "maxent_write_lambdas",
    "maxent_write_omission_csv",
    "maxent_write_prediction_png",
    "maxent_write_sample_predictions",
    "project_cloglog",
    "project_cloglog_deprecated",
    "project_logistic",
    "project_logistic_deprecated",
    "project_raw",
    "project_raw_deprecated",
    "sample_get_feature",
    "sample_set_feature"
  )

  terrio_exports <- c(
    "maxent_project_rast",
    "maxent_rast",
    "maxent_rast_cells",
    "maxent_rast_crop",
    "maxent_rast_extract",
    "maxent_rast_info",
    "maxent_rast_mask",
    "maxent_rast_preview",
    "maxent_rast_values",
    "maxent_rast_warp",
    "maxent_write_rast",
    "maxentrust_backend_info"
  )

  v02_v03_exports <- c(
    # v0.2-B presence-only calibration & discrimination metrics (3)
    "maxent_ipp_loglik",
    "maxent_partial_roc",
    "maxent_tss",
    # v0.2-C spherical quadrature, prior offsets & RDS persistence (4)
    "maxent_cos_lat_weights",
    "maxent_serialize_model",
    "maxent_set_prior_offsets",
    "maxent_unserialize_model",
    # v0.3-A warm-started regularization paths & spatial CV / ENMeval (4)
    "maxent_enmeval",
    "maxent_regularization_path",
    "maxent_spatial_blocks",
    "maxent_spatial_cv"
  )

  expect_equal(length(maxentcpp_exports), 161L)
  expect_equal(length(unique(maxentcpp_exports)), 161L)
  expect_equal(length(terrio_exports), 12L)
  expect_equal(length(v02_v03_exports), 11L)

  ns <- asNamespace("maxentrust")
  rust_exports <- getNamespaceExports("maxentrust")

  # 100% 161-symbol parity with maxentcpp
  expect_equal(length(setdiff(maxentcpp_exports, rust_exports)), 0L)

  # All 12 native GDAL-free terrio spatial exports present
  expect_equal(length(setdiff(terrio_exports, rust_exports)), 0L)

  # Exact 184-function export set lock (161 maxentcpp + 12 terrio + 11 v0.2/v0.3)
  expect_equal(length(rust_exports), 184L)
  expect_equal(
    sort(rust_exports),
    sort(c(maxentcpp_exports, terrio_exports, v02_v03_exports))
  )

  # Every exported symbol resolves to a callable function in the maxentrust namespace
  for (sym in rust_exports) {
    fn_obj <- getExportedValue("maxentrust", sym)
    expect_true(is.function(fn_obj), info = paste("Not a function:", sym))
  }

  # S3 methods: print.maxent_sample (maxentcpp parity) and print.MaxentRaster (terrio)
  expect_true(is.function(utils::getS3method("print", "maxent_sample", envir = ns)))
  expect_true(is.function(utils::getS3method("print", "MaxentRaster", envir = ns)))

  # If maxentcpp is also installed in the test library, verify live export equality
  oracle_pkg <- paste0("maxent", "cpp")
  if (nzchar(system.file(package = oracle_pkg))) {
    expect_equal(sort(getNamespaceExports(oracle_pkg)), sort(maxentcpp_exports))
  }
})
