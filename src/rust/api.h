SEXP savvy_ffi_autofeature_types__ffi(SEXP c_arg__n_samples, SEXP c_arg__include_threshold);
SEXP savvy_ffi_clamp_grids__ffi(SEXP c_arg__grid_ptrs, SEXP c_arg__var_mins, SEXP c_arg__var_maxs);
SEXP savvy_ffi_compute_mess__ffi(SEXP c_arg__grid_ptrs, SEXP c_arg__reference_values, SEXP c_arg__feature_names);
SEXP savvy_ffi_compute_mess_range__ffi(SEXP c_arg__grid_ptrs, SEXP c_arg__var_mins, SEXP c_arg__var_maxs);
SEXP savvy_ffi_compute_percent_contribution__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__feature_names, SEXP c_arg__use_java_contrib);
SEXP savvy_ffi_compute_permutation_importance__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names, SEXP c_arg__presence_rows, SEXP c_arg__presence_cols, SEXP c_arg__absence_rows, SEXP c_arg__absence_cols, SEXP c_arg__seed);
SEXP savvy_ffi_compute_permutation_importance_rast__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__rast, SEXP c_arg__feature_names, SEXP c_arg__presence_rows, SEXP c_arg__presence_cols, SEXP c_arg__absence_rows, SEXP c_arg__absence_cols, SEXP c_arg__seed);
SEXP savvy_ffi_compute_response_curve__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names, SEXP c_arg__var_index, SEXP c_arg__n_steps);
SEXP savvy_ffi_compute_response_curve_deprecated__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names, SEXP c_arg__var_index, SEXP c_arg__n_steps);
SEXP savvy_ffi_compute_response_curve_deprecated_rast__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__rast, SEXP c_arg__feature_names, SEXP c_arg__var_index, SEXP c_arg__n_steps);
SEXP savvy_ffi_compute_response_curve_fixed__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__fixed_values, SEXP c_arg__feature_names, SEXP c_arg__var_index, SEXP c_arg__var_min, SEXP c_arg__var_max, SEXP c_arg__n_steps);
SEXP savvy_ffi_compute_response_curve_fixed_deprecated__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__fixed_values, SEXP c_arg__feature_names, SEXP c_arg__var_index, SEXP c_arg__var_min, SEXP c_arg__var_max, SEXP c_arg__n_steps);
SEXP savvy_ffi_compute_response_curve_rast__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__rast, SEXP c_arg__feature_names, SEXP c_arg__var_index, SEXP c_arg__n_steps);
SEXP savvy_ffi_compute_variable_ranges__ffi(SEXP c_arg__grid_ptrs);
SEXP savvy_ffi_create_binary_feature__ffi(SEXP c_arg__values, SEXP c_arg__name, SEXP c_arg__target);
SEXP savvy_ffi_create_hinge_feature__ffi(SEXP c_arg__values, SEXP c_arg__name, SEXP c_arg__min_knot, SEXP c_arg__max_knot, SEXP c_arg__is_reverse);
SEXP savvy_ffi_create_linear_feature__ffi(SEXP c_arg__values, SEXP c_arg__name, SEXP c_arg__min_val, SEXP c_arg__max_val);
SEXP savvy_ffi_create_product_feature__ffi(SEXP c_arg__values1, SEXP c_arg__values2, SEXP c_arg__name, SEXP c_arg__min1, SEXP c_arg__max1, SEXP c_arg__min2, SEXP c_arg__max2);
SEXP savvy_ffi_create_quadratic_feature__ffi(SEXP c_arg__values, SEXP c_arg__name, SEXP c_arg__min_val, SEXP c_arg__max_val);
SEXP savvy_ffi_create_threshold_feature__ffi(SEXP c_arg__values, SEXP c_arg__name, SEXP c_arg__threshold);
SEXP savvy_ffi_enmeval__ffi(SEXP c_arg__env_cols, SEXP c_arg__env_names, SEXP c_arg__categorical_indices, SEXP c_arg__sample_indices, SEXP c_arg__folds, SEXP c_arg__k, SEXP c_arg__occ_xs, SEXP c_arg__occ_ys, SEXP c_arg__feature_classes_list, SEXP c_arg__beta_multipliers, SEXP c_arg__n_thresholds, SEXP c_arg__n_hinges, SEXP c_arg__bias_weights, SEXP c_arg__prior_offsets, SEXP c_arg__max_iter, SEXP c_arg__convergence, SEXP c_arg__min_deviation, SEXP c_arg__nested, SEXP c_arg__n_threads, SEXP c_arg__seed);
SEXP savvy_ffi_eval_auc__ffi(SEXP c_arg__presence, SEXP c_arg__absence);
SEXP savvy_ffi_eval_correlation__ffi(SEXP c_arg__x, SEXP c_arg__y);
SEXP savvy_ffi_eval_ipp_loglik__ffi(SEXP c_arg__presence, SEXP c_arg__background, SEXP c_arg__weights);
SEXP savvy_ffi_eval_logloss__ffi(SEXP c_arg__presence, SEXP c_arg__absence);
SEXP savvy_ffi_eval_misclassification__ffi(SEXP c_arg__presence, SEXP c_arg__absence);
SEXP savvy_ffi_eval_model__ffi(SEXP c_arg__presence, SEXP c_arg__absence);
SEXP savvy_ffi_eval_partial_roc__ffi(SEXP c_arg__presence, SEXP c_arg__background, SEXP c_arg__omission_threshold, SEXP c_arg__n_bootstrap, SEXP c_arg__prop_sample, SEXP c_arg__seed);
SEXP savvy_ffi_eval_square_error__ffi(SEXP c_arg__presence, SEXP c_arg__absence);
SEXP savvy_ffi_eval_tss__ffi(SEXP c_arg__presence, SEXP c_arg__absence);
SEXP savvy_ffi_extract_occurrence_from_callback__ffi(SEXP c_arg__num_points, SEXP c_arg__num_layers, SEXP c_arg__occurrence_indices, SEXP c_arg__next_tile_fn, SEXP c_arg__reset_fn, SEXP c_arg__preserved_obj);
SEXP savvy_ffi_extract_occurrence_from_terrio_rast__ffi(SEXP c_arg__rast, SEXP c_arg__occurrence_indices);
SEXP savvy_ffi_extract_predictions_deprecated__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names, SEXP c_arg__rows, SEXP c_arg__cols);
SEXP savvy_ffi_extract_predictions_raw__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names, SEXP c_arg__rows, SEXP c_arg__cols);
SEXP savvy_ffi_feature_eval__ffi(SEXP c_arg__feature_ptr, SEXP c_arg__index);
SEXP savvy_ffi_feature_get_info__ffi(SEXP c_arg__feature_ptr);
SEXP savvy_ffi_featured_space_create__ffi(SEXP c_arg__num_points, SEXP c_arg__sample_indices, SEXP c_arg__feature_ptrs, SEXP c_arg__bias_weights);
SEXP savvy_ffi_featured_space_from_callback__ffi(SEXP c_arg__num_points, SEXP c_arg__num_layers, SEXP c_arg__layer_names, SEXP c_arg__sample_indices, SEXP c_arg__feature_types, SEXP c_arg__n_thresholds, SEXP c_arg__n_hinges, SEXP c_arg__next_tile_fn, SEXP c_arg__reset_fn, SEXP c_arg__preserved_obj, SEXP c_arg__enable_streaming_eval, SEXP c_arg__use_cache);
SEXP savvy_ffi_featured_space_from_terrio_rast__ffi(SEXP c_arg__rast, SEXP c_arg__sample_indices, SEXP c_arg__feature_types, SEXP c_arg__n_thresholds, SEXP c_arg__n_hinges, SEXP c_arg__enable_streaming_eval, SEXP c_arg__use_cache);
SEXP savvy_ffi_featured_space_info__ffi(SEXP c_arg__fs_ptr);
SEXP savvy_ffi_generate_features__ffi(SEXP c_arg__data_list, SEXP c_arg__feature_types, SEXP c_arg__n_thresholds, SEXP c_arg__n_hinges, SEXP c_arg__categorical_indices, SEXP c_arg__java_scaling, SEXP c_arg__java_thresholds);
SEXP savvy_ffi_get_entropy__ffi(SEXP c_arg__fs_ptr);
SEXP savvy_ffi_get_loss__ffi(SEXP c_arg__fs_ptr);
SEXP savvy_ffi_get_weights__ffi(SEXP c_arg__fs_ptr);
SEXP savvy_ffi_predict__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__new_data);
SEXP savvy_ffi_predict_env_cloglog_java__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__env_data);
SEXP savvy_ffi_predict_env_logistic_java__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__env_data);
SEXP savvy_ffi_predict_env_raw_java__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__env_data);
SEXP savvy_ffi_project_cloglog__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names);
SEXP savvy_ffi_project_cloglog_deprecated__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names);
SEXP savvy_ffi_project_logistic__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names);
SEXP savvy_ffi_project_logistic_deprecated__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names);
SEXP savvy_ffi_project_rast_memory__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__rast, SEXP c_arg__scale);
SEXP savvy_ffi_project_rast_stream__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__rast, SEXP c_arg__scale, SEXP c_arg__write_strip_fn);
SEXP savvy_ffi_project_raw__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names);
SEXP savvy_ffi_project_raw_deprecated__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names);
SEXP savvy_ffi_raster_cells_from_xy_terrio__ffi(SEXP c_arg__rast, SEXP c_arg__xs, SEXP c_arg__ys);
SEXP savvy_ffi_raster_sample_indices_terrio__ffi(SEXP c_arg__rast, SEXP c_arg__cells);
SEXP savvy_ffi_read_lambdas__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__filename);
SEXP savvy_ffi_regularization_path__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__beta_multipliers, SEXP c_arg__max_iter, SEXP c_arg__convergence, SEXP c_arg__min_deviation, SEXP c_arg__warm_start);
SEXP savvy_ffi_resolve_n_threads__ffi(SEXP c_arg__requested);
SEXP savvy_ffi_seeded_sample_int__ffi(SEXP c_arg__n, SEXP c_arg__size, SEXP c_arg__replace, SEXP c_arg__seed);
SEXP savvy_ffi_sequential_train__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__max_iter, SEXP c_arg__convergence, SEXP c_arg__beta_multiplier, SEXP c_arg__min_deviation, SEXP c_arg__parallel_update_frequency, SEXP c_arg__disable_convergence_test, SEXP c_arg__trajectory_iterations, SEXP c_arg__java_schedule);
SEXP savvy_ffi_serialize_model__ffi(SEXP c_arg__fs_ptr);
SEXP savvy_ffi_set_bias_weights__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__bias_weights);
SEXP savvy_ffi_set_prior_offsets__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__prior_offsets);
SEXP savvy_ffi_set_sample_expectations__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__beta_multiplier, SEXP c_arg__min_deviation, SEXP c_arg__java_schedule);
SEXP savvy_ffi_set_streaming_eval__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__enabled);
SEXP savvy_ffi_spatial_blocks__ffi(SEXP c_arg__xs, SEXP c_arg__ys, SEXP c_arg__k, SEXP c_arg__nx, SEXP c_arg__ny, SEXP c_arg__method);
SEXP savvy_ffi_train__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__max_iter, SEXP c_arg__convergence, SEXP c_arg__beta_multiplier, SEXP c_arg__min_deviation);
SEXP savvy_ffi_unserialize_model__ffi(SEXP c_arg__raw_bytes);
SEXP savvy_ffi_write_lambdas__ffi(SEXP c_arg__fs_ptr, SEXP c_arg__filename, SEXP c_arg__java_format);
SEXP savvy_rust_layer_name_from_path__ffi(SEXP c_arg__path);

// methods and associated functions for CsvReader
SEXP savvy_CsvReader_close__ffi(SEXP self__);
SEXP savvy_CsvReader_headers__ffi(SEXP self__);
SEXP savvy_CsvReader_next_record__ffi(SEXP self__);
SEXP savvy_CsvReader_open__ffi(SEXP c_arg__filename, SEXP c_arg__has_header);
SEXP savvy_CsvReader_read_double_column__ffi(SEXP self__, SEXP c_arg__field);

// methods and associated functions for CsvWriter
SEXP savvy_CsvWriter_close__ffi(SEXP self__);
SEXP savvy_CsvWriter_open__ffi(SEXP c_arg__filename, SEXP c_arg__append, SEXP c_arg__precision);
SEXP savvy_CsvWriter_print_double__ffi(SEXP self__, SEXP c_arg__column, SEXP c_arg__value);
SEXP savvy_CsvWriter_print_str__ffi(SEXP self__, SEXP c_arg__column, SEXP c_arg__value);
SEXP savvy_CsvWriter_println__ffi(SEXP self__);

// methods and associated functions for GridDimension
SEXP savvy_GridDimension_coords_to_rowcol__ffi(SEXP self__, SEXP c_arg__lon, SEXP c_arg__lat);
SEXP savvy_GridDimension_create__ffi(SEXP c_arg__nrows, SEXP c_arg__ncols, SEXP c_arg__xll, SEXP c_arg__yll, SEXP c_arg__cellsize);
SEXP savvy_GridDimension_info__ffi(SEXP self__);

// methods and associated functions for GridFloat
SEXP savvy_GridFloat_create__ffi(SEXP c_arg__dim, SEXP c_arg__name, SEXP c_arg__nodata_value);
SEXP savvy_GridFloat_from_matrix_col_major__ffi(SEXP c_arg__mat, SEXP c_arg__nrows, SEXP c_arg__ncols, SEXP c_arg__xll, SEXP c_arg__yll, SEXP c_arg__cellsize, SEXP c_arg__nodata, SEXP c_arg__name);
SEXP savvy_GridFloat_get_value__ffi(SEXP self__, SEXP c_arg__row, SEXP c_arg__col);
SEXP savvy_GridFloat_get_values_batch__ffi(SEXP self__, SEXP c_arg__rows, SEXP c_arg__cols);
SEXP savvy_GridFloat_has_data__ffi(SEXP self__, SEXP c_arg__row, SEXP c_arg__col);
SEXP savvy_GridFloat_info__ffi(SEXP self__);
SEXP savvy_GridFloat_read_asc__ffi(SEXP c_arg__filename);
SEXP savvy_GridFloat_read_file__ffi(SEXP c_arg__filename);
SEXP savvy_GridFloat_set_from_matrix_col_major__ffi(SEXP self__, SEXP c_arg__mat, SEXP c_arg__nrows, SEXP c_arg__ncols);
SEXP savvy_GridFloat_set_value__ffi(SEXP self__, SEXP c_arg__row, SEXP c_arg__col, SEXP c_arg__value);
SEXP savvy_GridFloat_to_matrix_na__ffi(SEXP self__);
SEXP savvy_GridFloat_to_matrix_raw__ffi(SEXP self__);
SEXP savvy_GridFloat_write_asc__ffi(SEXP self__, SEXP c_arg__filename, SEXP c_arg__scientific);

// methods and associated functions for Layer
SEXP savvy_Layer_create__ffi(SEXP c_arg__name, SEXP c_arg__type_str);
SEXP savvy_Layer_info__ffi(SEXP self__);

// methods and associated functions for MaxentRaster
SEXP savvy_MaxentRaster_cells_from_xy__ffi(SEXP self__, SEXP c_arg__x, SEXP c_arg__y, SEXP c_arg__valid_only);
SEXP savvy_MaxentRaster_crop__ffi(SEXP self__, SEXP c_arg__xmin, SEXP c_arg__xmax, SEXP c_arg__ymin, SEXP c_arg__ymax);
SEXP savvy_MaxentRaster_extract_xy__ffi(SEXP self__, SEXP c_arg__x, SEXP c_arg__y);
SEXP savvy_MaxentRaster_from_cells_matrix__ffi(SEXP c_arg__values, SEXP c_arg__rows, SEXP c_arg__cols, SEXP c_arg__nlyrs, SEXP c_arg__x_min, SEXP c_arg__y_min, SEXP c_arg__cell_size_x, SEXP c_arg__cell_size_y, SEXP c_arg__nodata, SEXP c_arg__crs_wkt, SEXP c_arg__names);
SEXP savvy_MaxentRaster_from_r_stream__ffi(SEXP c_arg__rows, SEXP c_arg__cols, SEXP c_arg__nlyrs, SEXP c_arg__x_min, SEXP c_arg__y_min, SEXP c_arg__cell_size_x, SEXP c_arg__cell_size_y, SEXP c_arg__nodata, SEXP c_arg__crs_wkt, SEXP c_arg__names, SEXP c_arg__read_strip_fn, SEXP c_arg__source_obj);
SEXP savvy_MaxentRaster_info__ffi(SEXP self__);
SEXP savvy_MaxentRaster_is_in_memory__ffi(SEXP self__);
SEXP savvy_MaxentRaster_open_asc__ffi(SEXP c_arg__paths);
SEXP savvy_MaxentRaster_open_asc_bands__ffi(SEXP c_arg__paths, SEXP c_arg__bands_1based, SEXP c_arg__names);
SEXP savvy_MaxentRaster_preview__ffi(SEXP self__, SEXP c_arg__max_dim, SEXP c_arg__method);
SEXP savvy_MaxentRaster_read_rows__ffi(SEXP self__, SEXP c_arg__row_off, SEXP c_arg__nrows);
SEXP savvy_MaxentRaster_set_names__ffi(SEXP self__, SEXP c_arg__names);
SEXP savvy_MaxentRaster_source_obj__ffi(SEXP self__);
SEXP savvy_MaxentRaster_valid_cells__ffi(SEXP self__);
SEXP savvy_MaxentRaster_with_names__ffi(SEXP self__, SEXP c_arg__names);
SEXP savvy_MaxentRaster_write_asc__ffi(SEXP self__, SEXP c_arg__path);

// methods and associated functions for Sample
SEXP savvy_Sample_create__ffi(SEXP c_arg__point, SEXP c_arg__row, SEXP c_arg__col, SEXP c_arg__lat, SEXP c_arg__lon, SEXP c_arg__name);
SEXP savvy_Sample_get_feature__ffi(SEXP self__, SEXP c_arg__feature_name, SEXP c_arg__default_val);
SEXP savvy_Sample_info__ffi(SEXP self__);
SEXP savvy_Sample_set_feature__ffi(SEXP self__, SEXP c_arg__feature_name, SEXP c_arg__value);
