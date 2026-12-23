
// clang-format sorts includes unless SortIncludes: Never. However, the ordering
// does matter here. So, we need to disable clang-format for safety.

// clang-format off
#include <stdint.h>
#include <Rinternals.h>
#include <R_ext/Parse.h>
// clang-format on

#include "rust/api.h"

static uintptr_t TAGGED_POINTER_MASK = (uintptr_t)1;

SEXP handle_result(SEXP res_) {
    uintptr_t res = (uintptr_t)res_;

    // An error is indicated by tag.
    if ((res & TAGGED_POINTER_MASK) == 1) {
        // Remove tag
        SEXP res_aligned = (SEXP)(res & ~TAGGED_POINTER_MASK);

        // Currently, there are two types of error cases:
        //
        //   1. Error from Rust code
        //   2. Error from R's C API, which is caught by R_UnwindProtect()
        //
        if (TYPEOF(res_aligned) == CHARSXP) {
            // In case 1, the result is an error message that can be passed to
            // Rf_errorcall() directly.
            Rf_errorcall(R_NilValue, "%s", CHAR(res_aligned));
        } else {
            // In case 2, the result is the token to restart the
            // cleanup process on R's side.
            R_ContinueUnwind(res_aligned);
        }
    }

    return (SEXP)res;
}

SEXP savvy_ffi_autofeature_types__impl(SEXP c_arg__n_samples, SEXP c_arg__include_threshold) {
    SEXP res = savvy_ffi_autofeature_types__ffi(c_arg__n_samples, c_arg__include_threshold);
    return handle_result(res);
}

SEXP savvy_ffi_clamp_grids__impl(SEXP c_arg__grid_ptrs, SEXP c_arg__var_mins, SEXP c_arg__var_maxs) {
    SEXP res = savvy_ffi_clamp_grids__ffi(c_arg__grid_ptrs, c_arg__var_mins, c_arg__var_maxs);
    return handle_result(res);
}

SEXP savvy_ffi_compute_mess__impl(SEXP c_arg__grid_ptrs, SEXP c_arg__reference_values, SEXP c_arg__feature_names) {
    SEXP res = savvy_ffi_compute_mess__ffi(c_arg__grid_ptrs, c_arg__reference_values, c_arg__feature_names);
    return handle_result(res);
}

SEXP savvy_ffi_compute_mess_range__impl(SEXP c_arg__grid_ptrs, SEXP c_arg__var_mins, SEXP c_arg__var_maxs) {
    SEXP res = savvy_ffi_compute_mess_range__ffi(c_arg__grid_ptrs, c_arg__var_mins, c_arg__var_maxs);
    return handle_result(res);
}

SEXP savvy_ffi_compute_percent_contribution__impl(SEXP c_arg__fs_ptr, SEXP c_arg__feature_names, SEXP c_arg__use_java_contrib) {
    SEXP res = savvy_ffi_compute_percent_contribution__ffi(c_arg__fs_ptr, c_arg__feature_names, c_arg__use_java_contrib);
    return handle_result(res);
}

SEXP savvy_ffi_compute_permutation_importance__impl(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names, SEXP c_arg__presence_rows, SEXP c_arg__presence_cols, SEXP c_arg__absence_rows, SEXP c_arg__absence_cols, SEXP c_arg__seed) {
    SEXP res = savvy_ffi_compute_permutation_importance__ffi(c_arg__fs_ptr, c_arg__grid_ptrs, c_arg__feature_names, c_arg__presence_rows, c_arg__presence_cols, c_arg__absence_rows, c_arg__absence_cols, c_arg__seed);
    return handle_result(res);
}

SEXP savvy_ffi_compute_permutation_importance_rast__impl(SEXP c_arg__fs_ptr, SEXP c_arg__rast, SEXP c_arg__feature_names, SEXP c_arg__presence_rows, SEXP c_arg__presence_cols, SEXP c_arg__absence_rows, SEXP c_arg__absence_cols, SEXP c_arg__seed) {
    SEXP res = savvy_ffi_compute_permutation_importance_rast__ffi(c_arg__fs_ptr, c_arg__rast, c_arg__feature_names, c_arg__presence_rows, c_arg__presence_cols, c_arg__absence_rows, c_arg__absence_cols, c_arg__seed);
    return handle_result(res);
}

SEXP savvy_ffi_compute_response_curve__impl(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names, SEXP c_arg__var_index, SEXP c_arg__n_steps) {
    SEXP res = savvy_ffi_compute_response_curve__ffi(c_arg__fs_ptr, c_arg__grid_ptrs, c_arg__feature_names, c_arg__var_index, c_arg__n_steps);
    return handle_result(res);
}

SEXP savvy_ffi_compute_response_curve_deprecated__impl(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names, SEXP c_arg__var_index, SEXP c_arg__n_steps) {
    SEXP res = savvy_ffi_compute_response_curve_deprecated__ffi(c_arg__fs_ptr, c_arg__grid_ptrs, c_arg__feature_names, c_arg__var_index, c_arg__n_steps);
    return handle_result(res);
}

SEXP savvy_ffi_compute_response_curve_deprecated_rast__impl(SEXP c_arg__fs_ptr, SEXP c_arg__rast, SEXP c_arg__feature_names, SEXP c_arg__var_index, SEXP c_arg__n_steps) {
    SEXP res = savvy_ffi_compute_response_curve_deprecated_rast__ffi(c_arg__fs_ptr, c_arg__rast, c_arg__feature_names, c_arg__var_index, c_arg__n_steps);
    return handle_result(res);
}

SEXP savvy_ffi_compute_response_curve_fixed__impl(SEXP c_arg__fs_ptr, SEXP c_arg__fixed_values, SEXP c_arg__feature_names, SEXP c_arg__var_index, SEXP c_arg__var_min, SEXP c_arg__var_max, SEXP c_arg__n_steps) {
    SEXP res = savvy_ffi_compute_response_curve_fixed__ffi(c_arg__fs_ptr, c_arg__fixed_values, c_arg__feature_names, c_arg__var_index, c_arg__var_min, c_arg__var_max, c_arg__n_steps);
    return handle_result(res);
}

SEXP savvy_ffi_compute_response_curve_fixed_deprecated__impl(SEXP c_arg__fs_ptr, SEXP c_arg__fixed_values, SEXP c_arg__feature_names, SEXP c_arg__var_index, SEXP c_arg__var_min, SEXP c_arg__var_max, SEXP c_arg__n_steps) {
    SEXP res = savvy_ffi_compute_response_curve_fixed_deprecated__ffi(c_arg__fs_ptr, c_arg__fixed_values, c_arg__feature_names, c_arg__var_index, c_arg__var_min, c_arg__var_max, c_arg__n_steps);
    return handle_result(res);
}

SEXP savvy_ffi_compute_response_curve_rast__impl(SEXP c_arg__fs_ptr, SEXP c_arg__rast, SEXP c_arg__feature_names, SEXP c_arg__var_index, SEXP c_arg__n_steps) {
    SEXP res = savvy_ffi_compute_response_curve_rast__ffi(c_arg__fs_ptr, c_arg__rast, c_arg__feature_names, c_arg__var_index, c_arg__n_steps);
    return handle_result(res);
}

SEXP savvy_ffi_compute_variable_ranges__impl(SEXP c_arg__grid_ptrs) {
    SEXP res = savvy_ffi_compute_variable_ranges__ffi(c_arg__grid_ptrs);
    return handle_result(res);
}

SEXP savvy_ffi_create_binary_feature__impl(SEXP c_arg__values, SEXP c_arg__name, SEXP c_arg__target) {
    SEXP res = savvy_ffi_create_binary_feature__ffi(c_arg__values, c_arg__name, c_arg__target);
    return handle_result(res);
}

SEXP savvy_ffi_create_hinge_feature__impl(SEXP c_arg__values, SEXP c_arg__name, SEXP c_arg__min_knot, SEXP c_arg__max_knot, SEXP c_arg__is_reverse) {
    SEXP res = savvy_ffi_create_hinge_feature__ffi(c_arg__values, c_arg__name, c_arg__min_knot, c_arg__max_knot, c_arg__is_reverse);
    return handle_result(res);
}

SEXP savvy_ffi_create_linear_feature__impl(SEXP c_arg__values, SEXP c_arg__name, SEXP c_arg__min_val, SEXP c_arg__max_val) {
    SEXP res = savvy_ffi_create_linear_feature__ffi(c_arg__values, c_arg__name, c_arg__min_val, c_arg__max_val);
    return handle_result(res);
}

SEXP savvy_ffi_create_product_feature__impl(SEXP c_arg__values1, SEXP c_arg__values2, SEXP c_arg__name, SEXP c_arg__min1, SEXP c_arg__max1, SEXP c_arg__min2, SEXP c_arg__max2) {
    SEXP res = savvy_ffi_create_product_feature__ffi(c_arg__values1, c_arg__values2, c_arg__name, c_arg__min1, c_arg__max1, c_arg__min2, c_arg__max2);
    return handle_result(res);
}

SEXP savvy_ffi_create_quadratic_feature__impl(SEXP c_arg__values, SEXP c_arg__name, SEXP c_arg__min_val, SEXP c_arg__max_val) {
    SEXP res = savvy_ffi_create_quadratic_feature__ffi(c_arg__values, c_arg__name, c_arg__min_val, c_arg__max_val);
    return handle_result(res);
}

SEXP savvy_ffi_create_threshold_feature__impl(SEXP c_arg__values, SEXP c_arg__name, SEXP c_arg__threshold) {
    SEXP res = savvy_ffi_create_threshold_feature__ffi(c_arg__values, c_arg__name, c_arg__threshold);
    return handle_result(res);
}

SEXP savvy_ffi_enmeval__impl(SEXP c_arg__env_cols, SEXP c_arg__env_names, SEXP c_arg__categorical_indices, SEXP c_arg__sample_indices, SEXP c_arg__folds, SEXP c_arg__k, SEXP c_arg__occ_xs, SEXP c_arg__occ_ys, SEXP c_arg__feature_classes_list, SEXP c_arg__beta_multipliers, SEXP c_arg__n_thresholds, SEXP c_arg__n_hinges, SEXP c_arg__bias_weights, SEXP c_arg__prior_offsets, SEXP c_arg__max_iter, SEXP c_arg__convergence, SEXP c_arg__min_deviation, SEXP c_arg__nested, SEXP c_arg__n_threads, SEXP c_arg__seed) {
    SEXP res = savvy_ffi_enmeval__ffi(c_arg__env_cols, c_arg__env_names, c_arg__categorical_indices, c_arg__sample_indices, c_arg__folds, c_arg__k, c_arg__occ_xs, c_arg__occ_ys, c_arg__feature_classes_list, c_arg__beta_multipliers, c_arg__n_thresholds, c_arg__n_hinges, c_arg__bias_weights, c_arg__prior_offsets, c_arg__max_iter, c_arg__convergence, c_arg__min_deviation, c_arg__nested, c_arg__n_threads, c_arg__seed);
    return handle_result(res);
}

SEXP savvy_ffi_eval_auc__impl(SEXP c_arg__presence, SEXP c_arg__absence) {
    SEXP res = savvy_ffi_eval_auc__ffi(c_arg__presence, c_arg__absence);
    return handle_result(res);
}

SEXP savvy_ffi_eval_correlation__impl(SEXP c_arg__x, SEXP c_arg__y) {
    SEXP res = savvy_ffi_eval_correlation__ffi(c_arg__x, c_arg__y);
    return handle_result(res);
}

SEXP savvy_ffi_eval_ipp_loglik__impl(SEXP c_arg__presence, SEXP c_arg__background, SEXP c_arg__weights) {
    SEXP res = savvy_ffi_eval_ipp_loglik__ffi(c_arg__presence, c_arg__background, c_arg__weights);
    return handle_result(res);
}

SEXP savvy_ffi_eval_logloss__impl(SEXP c_arg__presence, SEXP c_arg__absence) {
    SEXP res = savvy_ffi_eval_logloss__ffi(c_arg__presence, c_arg__absence);
    return handle_result(res);
}

SEXP savvy_ffi_eval_misclassification__impl(SEXP c_arg__presence, SEXP c_arg__absence) {
    SEXP res = savvy_ffi_eval_misclassification__ffi(c_arg__presence, c_arg__absence);
    return handle_result(res);
}

SEXP savvy_ffi_eval_model__impl(SEXP c_arg__presence, SEXP c_arg__absence) {
    SEXP res = savvy_ffi_eval_model__ffi(c_arg__presence, c_arg__absence);
    return handle_result(res);
}

SEXP savvy_ffi_eval_partial_roc__impl(SEXP c_arg__presence, SEXP c_arg__background, SEXP c_arg__omission_threshold, SEXP c_arg__n_bootstrap, SEXP c_arg__prop_sample, SEXP c_arg__seed) {
    SEXP res = savvy_ffi_eval_partial_roc__ffi(c_arg__presence, c_arg__background, c_arg__omission_threshold, c_arg__n_bootstrap, c_arg__prop_sample, c_arg__seed);
    return handle_result(res);
}

SEXP savvy_ffi_eval_square_error__impl(SEXP c_arg__presence, SEXP c_arg__absence) {
    SEXP res = savvy_ffi_eval_square_error__ffi(c_arg__presence, c_arg__absence);
    return handle_result(res);
}

SEXP savvy_ffi_eval_tss__impl(SEXP c_arg__presence, SEXP c_arg__absence) {
    SEXP res = savvy_ffi_eval_tss__ffi(c_arg__presence, c_arg__absence);
    return handle_result(res);
}

SEXP savvy_ffi_extract_occurrence_from_callback__impl(SEXP c_arg__num_points, SEXP c_arg__num_layers, SEXP c_arg__occurrence_indices, SEXP c_arg__next_tile_fn, SEXP c_arg__reset_fn, SEXP c_arg__preserved_obj) {
    SEXP res = savvy_ffi_extract_occurrence_from_callback__ffi(c_arg__num_points, c_arg__num_layers, c_arg__occurrence_indices, c_arg__next_tile_fn, c_arg__reset_fn, c_arg__preserved_obj);
    return handle_result(res);
}

SEXP savvy_ffi_extract_occurrence_from_terrio_rast__impl(SEXP c_arg__rast, SEXP c_arg__occurrence_indices) {
    SEXP res = savvy_ffi_extract_occurrence_from_terrio_rast__ffi(c_arg__rast, c_arg__occurrence_indices);
    return handle_result(res);
}

SEXP savvy_ffi_extract_predictions_deprecated__impl(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names, SEXP c_arg__rows, SEXP c_arg__cols) {
    SEXP res = savvy_ffi_extract_predictions_deprecated__ffi(c_arg__fs_ptr, c_arg__grid_ptrs, c_arg__feature_names, c_arg__rows, c_arg__cols);
    return handle_result(res);
}

SEXP savvy_ffi_extract_predictions_raw__impl(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names, SEXP c_arg__rows, SEXP c_arg__cols) {
    SEXP res = savvy_ffi_extract_predictions_raw__ffi(c_arg__fs_ptr, c_arg__grid_ptrs, c_arg__feature_names, c_arg__rows, c_arg__cols);
    return handle_result(res);
}

SEXP savvy_ffi_feature_eval__impl(SEXP c_arg__feature_ptr, SEXP c_arg__index) {
    SEXP res = savvy_ffi_feature_eval__ffi(c_arg__feature_ptr, c_arg__index);
    return handle_result(res);
}

SEXP savvy_ffi_feature_get_info__impl(SEXP c_arg__feature_ptr) {
    SEXP res = savvy_ffi_feature_get_info__ffi(c_arg__feature_ptr);
    return handle_result(res);
}

SEXP savvy_ffi_featured_space_create__impl(SEXP c_arg__num_points, SEXP c_arg__sample_indices, SEXP c_arg__feature_ptrs, SEXP c_arg__bias_weights) {
    SEXP res = savvy_ffi_featured_space_create__ffi(c_arg__num_points, c_arg__sample_indices, c_arg__feature_ptrs, c_arg__bias_weights);
    return handle_result(res);
}

SEXP savvy_ffi_featured_space_from_callback__impl(SEXP c_arg__num_points, SEXP c_arg__num_layers, SEXP c_arg__layer_names, SEXP c_arg__sample_indices, SEXP c_arg__feature_types, SEXP c_arg__n_thresholds, SEXP c_arg__n_hinges, SEXP c_arg__next_tile_fn, SEXP c_arg__reset_fn, SEXP c_arg__preserved_obj, SEXP c_arg__enable_streaming_eval, SEXP c_arg__use_cache) {
    SEXP res = savvy_ffi_featured_space_from_callback__ffi(c_arg__num_points, c_arg__num_layers, c_arg__layer_names, c_arg__sample_indices, c_arg__feature_types, c_arg__n_thresholds, c_arg__n_hinges, c_arg__next_tile_fn, c_arg__reset_fn, c_arg__preserved_obj, c_arg__enable_streaming_eval, c_arg__use_cache);
    return handle_result(res);
}

SEXP savvy_ffi_featured_space_from_terrio_rast__impl(SEXP c_arg__rast, SEXP c_arg__sample_indices, SEXP c_arg__feature_types, SEXP c_arg__n_thresholds, SEXP c_arg__n_hinges, SEXP c_arg__enable_streaming_eval, SEXP c_arg__use_cache) {
    SEXP res = savvy_ffi_featured_space_from_terrio_rast__ffi(c_arg__rast, c_arg__sample_indices, c_arg__feature_types, c_arg__n_thresholds, c_arg__n_hinges, c_arg__enable_streaming_eval, c_arg__use_cache);
    return handle_result(res);
}

SEXP savvy_ffi_featured_space_info__impl(SEXP c_arg__fs_ptr) {
    SEXP res = savvy_ffi_featured_space_info__ffi(c_arg__fs_ptr);
    return handle_result(res);
}

SEXP savvy_ffi_generate_features__impl(SEXP c_arg__data_list, SEXP c_arg__feature_types, SEXP c_arg__n_thresholds, SEXP c_arg__n_hinges, SEXP c_arg__categorical_indices, SEXP c_arg__java_scaling, SEXP c_arg__java_thresholds) {
    SEXP res = savvy_ffi_generate_features__ffi(c_arg__data_list, c_arg__feature_types, c_arg__n_thresholds, c_arg__n_hinges, c_arg__categorical_indices, c_arg__java_scaling, c_arg__java_thresholds);
    return handle_result(res);
}

SEXP savvy_ffi_get_entropy__impl(SEXP c_arg__fs_ptr) {
    SEXP res = savvy_ffi_get_entropy__ffi(c_arg__fs_ptr);
    return handle_result(res);
}

SEXP savvy_ffi_get_loss__impl(SEXP c_arg__fs_ptr) {
    SEXP res = savvy_ffi_get_loss__ffi(c_arg__fs_ptr);
    return handle_result(res);
}

SEXP savvy_ffi_get_weights__impl(SEXP c_arg__fs_ptr) {
    SEXP res = savvy_ffi_get_weights__ffi(c_arg__fs_ptr);
    return handle_result(res);
}

SEXP savvy_ffi_predict__impl(SEXP c_arg__fs_ptr, SEXP c_arg__new_data) {
    SEXP res = savvy_ffi_predict__ffi(c_arg__fs_ptr, c_arg__new_data);
    return handle_result(res);
}

SEXP savvy_ffi_predict_env_cloglog_java__impl(SEXP c_arg__fs_ptr, SEXP c_arg__env_data) {
    SEXP res = savvy_ffi_predict_env_cloglog_java__ffi(c_arg__fs_ptr, c_arg__env_data);
    return handle_result(res);
}

SEXP savvy_ffi_predict_env_logistic_java__impl(SEXP c_arg__fs_ptr, SEXP c_arg__env_data) {
    SEXP res = savvy_ffi_predict_env_logistic_java__ffi(c_arg__fs_ptr, c_arg__env_data);
    return handle_result(res);
}

SEXP savvy_ffi_predict_env_raw_java__impl(SEXP c_arg__fs_ptr, SEXP c_arg__env_data) {
    SEXP res = savvy_ffi_predict_env_raw_java__ffi(c_arg__fs_ptr, c_arg__env_data);
    return handle_result(res);
}

SEXP savvy_ffi_project_cloglog__impl(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names) {
    SEXP res = savvy_ffi_project_cloglog__ffi(c_arg__fs_ptr, c_arg__grid_ptrs, c_arg__feature_names);
    return handle_result(res);
}

SEXP savvy_ffi_project_cloglog_deprecated__impl(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names) {
    SEXP res = savvy_ffi_project_cloglog_deprecated__ffi(c_arg__fs_ptr, c_arg__grid_ptrs, c_arg__feature_names);
    return handle_result(res);
}

SEXP savvy_ffi_project_logistic__impl(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names) {
    SEXP res = savvy_ffi_project_logistic__ffi(c_arg__fs_ptr, c_arg__grid_ptrs, c_arg__feature_names);
    return handle_result(res);
}

SEXP savvy_ffi_project_logistic_deprecated__impl(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names) {
    SEXP res = savvy_ffi_project_logistic_deprecated__ffi(c_arg__fs_ptr, c_arg__grid_ptrs, c_arg__feature_names);
    return handle_result(res);
}

SEXP savvy_ffi_project_rast_memory__impl(SEXP c_arg__fs_ptr, SEXP c_arg__rast, SEXP c_arg__scale) {
    SEXP res = savvy_ffi_project_rast_memory__ffi(c_arg__fs_ptr, c_arg__rast, c_arg__scale);
    return handle_result(res);
}

SEXP savvy_ffi_project_rast_stream__impl(SEXP c_arg__fs_ptr, SEXP c_arg__rast, SEXP c_arg__scale, SEXP c_arg__write_strip_fn) {
    SEXP res = savvy_ffi_project_rast_stream__ffi(c_arg__fs_ptr, c_arg__rast, c_arg__scale, c_arg__write_strip_fn);
    return handle_result(res);
}

SEXP savvy_ffi_project_raw__impl(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names) {
    SEXP res = savvy_ffi_project_raw__ffi(c_arg__fs_ptr, c_arg__grid_ptrs, c_arg__feature_names);
    return handle_result(res);
}

SEXP savvy_ffi_project_raw_deprecated__impl(SEXP c_arg__fs_ptr, SEXP c_arg__grid_ptrs, SEXP c_arg__feature_names) {
    SEXP res = savvy_ffi_project_raw_deprecated__ffi(c_arg__fs_ptr, c_arg__grid_ptrs, c_arg__feature_names);
    return handle_result(res);
}

SEXP savvy_ffi_raster_cells_from_xy_terrio__impl(SEXP c_arg__rast, SEXP c_arg__xs, SEXP c_arg__ys) {
    SEXP res = savvy_ffi_raster_cells_from_xy_terrio__ffi(c_arg__rast, c_arg__xs, c_arg__ys);
    return handle_result(res);
}

SEXP savvy_ffi_raster_sample_indices_terrio__impl(SEXP c_arg__rast, SEXP c_arg__cells) {
    SEXP res = savvy_ffi_raster_sample_indices_terrio__ffi(c_arg__rast, c_arg__cells);
    return handle_result(res);
}

SEXP savvy_ffi_read_lambdas__impl(SEXP c_arg__fs_ptr, SEXP c_arg__filename) {
    SEXP res = savvy_ffi_read_lambdas__ffi(c_arg__fs_ptr, c_arg__filename);
    return handle_result(res);
}

SEXP savvy_ffi_regularization_path__impl(SEXP c_arg__fs_ptr, SEXP c_arg__beta_multipliers, SEXP c_arg__max_iter, SEXP c_arg__convergence, SEXP c_arg__min_deviation, SEXP c_arg__warm_start) {
    SEXP res = savvy_ffi_regularization_path__ffi(c_arg__fs_ptr, c_arg__beta_multipliers, c_arg__max_iter, c_arg__convergence, c_arg__min_deviation, c_arg__warm_start);
    return handle_result(res);
}

SEXP savvy_ffi_resolve_n_threads__impl(SEXP c_arg__requested) {
    SEXP res = savvy_ffi_resolve_n_threads__ffi(c_arg__requested);
    return handle_result(res);
}

SEXP savvy_ffi_seeded_sample_int__impl(SEXP c_arg__n, SEXP c_arg__size, SEXP c_arg__replace, SEXP c_arg__seed) {
    SEXP res = savvy_ffi_seeded_sample_int__ffi(c_arg__n, c_arg__size, c_arg__replace, c_arg__seed);
    return handle_result(res);
}

SEXP savvy_ffi_sequential_train__impl(SEXP c_arg__fs_ptr, SEXP c_arg__max_iter, SEXP c_arg__convergence, SEXP c_arg__beta_multiplier, SEXP c_arg__min_deviation, SEXP c_arg__parallel_update_frequency, SEXP c_arg__disable_convergence_test, SEXP c_arg__trajectory_iterations, SEXP c_arg__java_schedule) {
    SEXP res = savvy_ffi_sequential_train__ffi(c_arg__fs_ptr, c_arg__max_iter, c_arg__convergence, c_arg__beta_multiplier, c_arg__min_deviation, c_arg__parallel_update_frequency, c_arg__disable_convergence_test, c_arg__trajectory_iterations, c_arg__java_schedule);
    return handle_result(res);
}

SEXP savvy_ffi_serialize_model__impl(SEXP c_arg__fs_ptr) {
    SEXP res = savvy_ffi_serialize_model__ffi(c_arg__fs_ptr);
    return handle_result(res);
}

SEXP savvy_ffi_set_bias_weights__impl(SEXP c_arg__fs_ptr, SEXP c_arg__bias_weights) {
    SEXP res = savvy_ffi_set_bias_weights__ffi(c_arg__fs_ptr, c_arg__bias_weights);
    return handle_result(res);
}

SEXP savvy_ffi_set_prior_offsets__impl(SEXP c_arg__fs_ptr, SEXP c_arg__prior_offsets) {
    SEXP res = savvy_ffi_set_prior_offsets__ffi(c_arg__fs_ptr, c_arg__prior_offsets);
    return handle_result(res);
}

SEXP savvy_ffi_set_sample_expectations__impl(SEXP c_arg__fs_ptr, SEXP c_arg__beta_multiplier, SEXP c_arg__min_deviation, SEXP c_arg__java_schedule) {
    SEXP res = savvy_ffi_set_sample_expectations__ffi(c_arg__fs_ptr, c_arg__beta_multiplier, c_arg__min_deviation, c_arg__java_schedule);
    return handle_result(res);
}

SEXP savvy_ffi_set_streaming_eval__impl(SEXP c_arg__fs_ptr, SEXP c_arg__enabled) {
    SEXP res = savvy_ffi_set_streaming_eval__ffi(c_arg__fs_ptr, c_arg__enabled);
    return handle_result(res);
}

SEXP savvy_ffi_spatial_blocks__impl(SEXP c_arg__xs, SEXP c_arg__ys, SEXP c_arg__k, SEXP c_arg__nx, SEXP c_arg__ny, SEXP c_arg__method) {
    SEXP res = savvy_ffi_spatial_blocks__ffi(c_arg__xs, c_arg__ys, c_arg__k, c_arg__nx, c_arg__ny, c_arg__method);
    return handle_result(res);
}

SEXP savvy_ffi_train__impl(SEXP c_arg__fs_ptr, SEXP c_arg__max_iter, SEXP c_arg__convergence, SEXP c_arg__beta_multiplier, SEXP c_arg__min_deviation) {
    SEXP res = savvy_ffi_train__ffi(c_arg__fs_ptr, c_arg__max_iter, c_arg__convergence, c_arg__beta_multiplier, c_arg__min_deviation);
    return handle_result(res);
}

SEXP savvy_ffi_unserialize_model__impl(SEXP c_arg__raw_bytes) {
    SEXP res = savvy_ffi_unserialize_model__ffi(c_arg__raw_bytes);
    return handle_result(res);
}

SEXP savvy_ffi_write_lambdas__impl(SEXP c_arg__fs_ptr, SEXP c_arg__filename, SEXP c_arg__java_format) {
    SEXP res = savvy_ffi_write_lambdas__ffi(c_arg__fs_ptr, c_arg__filename, c_arg__java_format);
    return handle_result(res);
}

SEXP savvy_rust_layer_name_from_path__impl(SEXP c_arg__path) {
    SEXP res = savvy_rust_layer_name_from_path__ffi(c_arg__path);
    return handle_result(res);
}

SEXP savvy_CsvReader_close__impl(SEXP self__) {
    SEXP res = savvy_CsvReader_close__ffi(self__);
    return handle_result(res);
}

SEXP savvy_CsvReader_headers__impl(SEXP self__) {
    SEXP res = savvy_CsvReader_headers__ffi(self__);
    return handle_result(res);
}

SEXP savvy_CsvReader_next_record__impl(SEXP self__) {
    SEXP res = savvy_CsvReader_next_record__ffi(self__);
    return handle_result(res);
}

SEXP savvy_CsvReader_open__impl(SEXP c_arg__filename, SEXP c_arg__has_header) {
    SEXP res = savvy_CsvReader_open__ffi(c_arg__filename, c_arg__has_header);
    return handle_result(res);
}

SEXP savvy_CsvReader_read_double_column__impl(SEXP self__, SEXP c_arg__field) {
    SEXP res = savvy_CsvReader_read_double_column__ffi(self__, c_arg__field);
    return handle_result(res);
}

SEXP savvy_CsvWriter_close__impl(SEXP self__) {
    SEXP res = savvy_CsvWriter_close__ffi(self__);
    return handle_result(res);
}

SEXP savvy_CsvWriter_open__impl(SEXP c_arg__filename, SEXP c_arg__append, SEXP c_arg__precision) {
    SEXP res = savvy_CsvWriter_open__ffi(c_arg__filename, c_arg__append, c_arg__precision);
    return handle_result(res);
}

SEXP savvy_CsvWriter_print_double__impl(SEXP self__, SEXP c_arg__column, SEXP c_arg__value) {
    SEXP res = savvy_CsvWriter_print_double__ffi(self__, c_arg__column, c_arg__value);
    return handle_result(res);
}

SEXP savvy_CsvWriter_print_str__impl(SEXP self__, SEXP c_arg__column, SEXP c_arg__value) {
    SEXP res = savvy_CsvWriter_print_str__ffi(self__, c_arg__column, c_arg__value);
    return handle_result(res);
}

SEXP savvy_CsvWriter_println__impl(SEXP self__) {
    SEXP res = savvy_CsvWriter_println__ffi(self__);
    return handle_result(res);
}

SEXP savvy_GridDimension_coords_to_rowcol__impl(SEXP self__, SEXP c_arg__lon, SEXP c_arg__lat) {
    SEXP res = savvy_GridDimension_coords_to_rowcol__ffi(self__, c_arg__lon, c_arg__lat);
    return handle_result(res);
}

SEXP savvy_GridDimension_create__impl(SEXP c_arg__nrows, SEXP c_arg__ncols, SEXP c_arg__xll, SEXP c_arg__yll, SEXP c_arg__cellsize) {
    SEXP res = savvy_GridDimension_create__ffi(c_arg__nrows, c_arg__ncols, c_arg__xll, c_arg__yll, c_arg__cellsize);
    return handle_result(res);
}

SEXP savvy_GridDimension_info__impl(SEXP self__) {
    SEXP res = savvy_GridDimension_info__ffi(self__);
    return handle_result(res);
}

SEXP savvy_GridFloat_create__impl(SEXP c_arg__dim, SEXP c_arg__name, SEXP c_arg__nodata_value) {
    SEXP res = savvy_GridFloat_create__ffi(c_arg__dim, c_arg__name, c_arg__nodata_value);
    return handle_result(res);
}

SEXP savvy_GridFloat_from_matrix_col_major__impl(SEXP c_arg__mat, SEXP c_arg__nrows, SEXP c_arg__ncols, SEXP c_arg__xll, SEXP c_arg__yll, SEXP c_arg__cellsize, SEXP c_arg__nodata, SEXP c_arg__name) {
    SEXP res = savvy_GridFloat_from_matrix_col_major__ffi(c_arg__mat, c_arg__nrows, c_arg__ncols, c_arg__xll, c_arg__yll, c_arg__cellsize, c_arg__nodata, c_arg__name);
    return handle_result(res);
}

SEXP savvy_GridFloat_get_value__impl(SEXP self__, SEXP c_arg__row, SEXP c_arg__col) {
    SEXP res = savvy_GridFloat_get_value__ffi(self__, c_arg__row, c_arg__col);
    return handle_result(res);
}

SEXP savvy_GridFloat_get_values_batch__impl(SEXP self__, SEXP c_arg__rows, SEXP c_arg__cols) {
    SEXP res = savvy_GridFloat_get_values_batch__ffi(self__, c_arg__rows, c_arg__cols);
    return handle_result(res);
}

SEXP savvy_GridFloat_has_data__impl(SEXP self__, SEXP c_arg__row, SEXP c_arg__col) {
    SEXP res = savvy_GridFloat_has_data__ffi(self__, c_arg__row, c_arg__col);
    return handle_result(res);
}

SEXP savvy_GridFloat_info__impl(SEXP self__) {
    SEXP res = savvy_GridFloat_info__ffi(self__);
    return handle_result(res);
}

SEXP savvy_GridFloat_read_asc__impl(SEXP c_arg__filename) {
    SEXP res = savvy_GridFloat_read_asc__ffi(c_arg__filename);
    return handle_result(res);
}

SEXP savvy_GridFloat_read_file__impl(SEXP c_arg__filename) {
    SEXP res = savvy_GridFloat_read_file__ffi(c_arg__filename);
    return handle_result(res);
}

SEXP savvy_GridFloat_set_from_matrix_col_major__impl(SEXP self__, SEXP c_arg__mat, SEXP c_arg__nrows, SEXP c_arg__ncols) {
    SEXP res = savvy_GridFloat_set_from_matrix_col_major__ffi(self__, c_arg__mat, c_arg__nrows, c_arg__ncols);
    return handle_result(res);
}

SEXP savvy_GridFloat_set_value__impl(SEXP self__, SEXP c_arg__row, SEXP c_arg__col, SEXP c_arg__value) {
    SEXP res = savvy_GridFloat_set_value__ffi(self__, c_arg__row, c_arg__col, c_arg__value);
    return handle_result(res);
}

SEXP savvy_GridFloat_to_matrix_na__impl(SEXP self__) {
    SEXP res = savvy_GridFloat_to_matrix_na__ffi(self__);
    return handle_result(res);
}

SEXP savvy_GridFloat_to_matrix_raw__impl(SEXP self__) {
    SEXP res = savvy_GridFloat_to_matrix_raw__ffi(self__);
    return handle_result(res);
}

SEXP savvy_GridFloat_write_asc__impl(SEXP self__, SEXP c_arg__filename, SEXP c_arg__scientific) {
    SEXP res = savvy_GridFloat_write_asc__ffi(self__, c_arg__filename, c_arg__scientific);
    return handle_result(res);
}

SEXP savvy_Layer_create__impl(SEXP c_arg__name, SEXP c_arg__type_str) {
    SEXP res = savvy_Layer_create__ffi(c_arg__name, c_arg__type_str);
    return handle_result(res);
}

SEXP savvy_Layer_info__impl(SEXP self__) {
    SEXP res = savvy_Layer_info__ffi(self__);
    return handle_result(res);
}

SEXP savvy_MaxentRaster_cells_from_xy__impl(SEXP self__, SEXP c_arg__x, SEXP c_arg__y, SEXP c_arg__valid_only) {
    SEXP res = savvy_MaxentRaster_cells_from_xy__ffi(self__, c_arg__x, c_arg__y, c_arg__valid_only);
    return handle_result(res);
}

SEXP savvy_MaxentRaster_crop__impl(SEXP self__, SEXP c_arg__xmin, SEXP c_arg__xmax, SEXP c_arg__ymin, SEXP c_arg__ymax) {
    SEXP res = savvy_MaxentRaster_crop__ffi(self__, c_arg__xmin, c_arg__xmax, c_arg__ymin, c_arg__ymax);
    return handle_result(res);
}

SEXP savvy_MaxentRaster_extract_xy__impl(SEXP self__, SEXP c_arg__x, SEXP c_arg__y) {
    SEXP res = savvy_MaxentRaster_extract_xy__ffi(self__, c_arg__x, c_arg__y);
    return handle_result(res);
}

SEXP savvy_MaxentRaster_from_cells_matrix__impl(SEXP c_arg__values, SEXP c_arg__rows, SEXP c_arg__cols, SEXP c_arg__nlyrs, SEXP c_arg__x_min, SEXP c_arg__y_min, SEXP c_arg__cell_size_x, SEXP c_arg__cell_size_y, SEXP c_arg__nodata, SEXP c_arg__crs_wkt, SEXP c_arg__names) {
    SEXP res = savvy_MaxentRaster_from_cells_matrix__ffi(c_arg__values, c_arg__rows, c_arg__cols, c_arg__nlyrs, c_arg__x_min, c_arg__y_min, c_arg__cell_size_x, c_arg__cell_size_y, c_arg__nodata, c_arg__crs_wkt, c_arg__names);
    return handle_result(res);
}

SEXP savvy_MaxentRaster_from_r_stream__impl(SEXP c_arg__rows, SEXP c_arg__cols, SEXP c_arg__nlyrs, SEXP c_arg__x_min, SEXP c_arg__y_min, SEXP c_arg__cell_size_x, SEXP c_arg__cell_size_y, SEXP c_arg__nodata, SEXP c_arg__crs_wkt, SEXP c_arg__names, SEXP c_arg__read_strip_fn, SEXP c_arg__source_obj) {
    SEXP res = savvy_MaxentRaster_from_r_stream__ffi(c_arg__rows, c_arg__cols, c_arg__nlyrs, c_arg__x_min, c_arg__y_min, c_arg__cell_size_x, c_arg__cell_size_y, c_arg__nodata, c_arg__crs_wkt, c_arg__names, c_arg__read_strip_fn, c_arg__source_obj);
    return handle_result(res);
}

SEXP savvy_MaxentRaster_info__impl(SEXP self__) {
    SEXP res = savvy_MaxentRaster_info__ffi(self__);
    return handle_result(res);
}

SEXP savvy_MaxentRaster_is_in_memory__impl(SEXP self__) {
    SEXP res = savvy_MaxentRaster_is_in_memory__ffi(self__);
    return handle_result(res);
}

SEXP savvy_MaxentRaster_open_asc__impl(SEXP c_arg__paths) {
    SEXP res = savvy_MaxentRaster_open_asc__ffi(c_arg__paths);
    return handle_result(res);
}

SEXP savvy_MaxentRaster_open_asc_bands__impl(SEXP c_arg__paths, SEXP c_arg__bands_1based, SEXP c_arg__names) {
    SEXP res = savvy_MaxentRaster_open_asc_bands__ffi(c_arg__paths, c_arg__bands_1based, c_arg__names);
    return handle_result(res);
}

SEXP savvy_MaxentRaster_preview__impl(SEXP self__, SEXP c_arg__max_dim, SEXP c_arg__method) {
    SEXP res = savvy_MaxentRaster_preview__ffi(self__, c_arg__max_dim, c_arg__method);
    return handle_result(res);
}

SEXP savvy_MaxentRaster_read_rows__impl(SEXP self__, SEXP c_arg__row_off, SEXP c_arg__nrows) {
    SEXP res = savvy_MaxentRaster_read_rows__ffi(self__, c_arg__row_off, c_arg__nrows);
    return handle_result(res);
}

SEXP savvy_MaxentRaster_set_names__impl(SEXP self__, SEXP c_arg__names) {
    SEXP res = savvy_MaxentRaster_set_names__ffi(self__, c_arg__names);
    return handle_result(res);
}

SEXP savvy_MaxentRaster_source_obj__impl(SEXP self__) {
    SEXP res = savvy_MaxentRaster_source_obj__ffi(self__);
    return handle_result(res);
}

SEXP savvy_MaxentRaster_valid_cells__impl(SEXP self__) {
    SEXP res = savvy_MaxentRaster_valid_cells__ffi(self__);
    return handle_result(res);
}

SEXP savvy_MaxentRaster_with_names__impl(SEXP self__, SEXP c_arg__names) {
    SEXP res = savvy_MaxentRaster_with_names__ffi(self__, c_arg__names);
    return handle_result(res);
}

SEXP savvy_MaxentRaster_write_asc__impl(SEXP self__, SEXP c_arg__path) {
    SEXP res = savvy_MaxentRaster_write_asc__ffi(self__, c_arg__path);
    return handle_result(res);
}

SEXP savvy_Sample_create__impl(SEXP c_arg__point, SEXP c_arg__row, SEXP c_arg__col, SEXP c_arg__lat, SEXP c_arg__lon, SEXP c_arg__name) {
    SEXP res = savvy_Sample_create__ffi(c_arg__point, c_arg__row, c_arg__col, c_arg__lat, c_arg__lon, c_arg__name);
    return handle_result(res);
}

SEXP savvy_Sample_get_feature__impl(SEXP self__, SEXP c_arg__feature_name, SEXP c_arg__default_val) {
    SEXP res = savvy_Sample_get_feature__ffi(self__, c_arg__feature_name, c_arg__default_val);
    return handle_result(res);
}

SEXP savvy_Sample_info__impl(SEXP self__) {
    SEXP res = savvy_Sample_info__ffi(self__);
    return handle_result(res);
}

SEXP savvy_Sample_set_feature__impl(SEXP self__, SEXP c_arg__feature_name, SEXP c_arg__value) {
    SEXP res = savvy_Sample_set_feature__ffi(self__, c_arg__feature_name, c_arg__value);
    return handle_result(res);
}


static const R_CallMethodDef CallEntries[] = {
    {"savvy_ffi_autofeature_types__impl", (DL_FUNC) &savvy_ffi_autofeature_types__impl, 2},
    {"savvy_ffi_clamp_grids__impl", (DL_FUNC) &savvy_ffi_clamp_grids__impl, 3},
    {"savvy_ffi_compute_mess__impl", (DL_FUNC) &savvy_ffi_compute_mess__impl, 3},
    {"savvy_ffi_compute_mess_range__impl", (DL_FUNC) &savvy_ffi_compute_mess_range__impl, 3},
    {"savvy_ffi_compute_percent_contribution__impl", (DL_FUNC) &savvy_ffi_compute_percent_contribution__impl, 3},
    {"savvy_ffi_compute_permutation_importance__impl", (DL_FUNC) &savvy_ffi_compute_permutation_importance__impl, 8},
    {"savvy_ffi_compute_permutation_importance_rast__impl", (DL_FUNC) &savvy_ffi_compute_permutation_importance_rast__impl, 8},
    {"savvy_ffi_compute_response_curve__impl", (DL_FUNC) &savvy_ffi_compute_response_curve__impl, 5},
    {"savvy_ffi_compute_response_curve_deprecated__impl", (DL_FUNC) &savvy_ffi_compute_response_curve_deprecated__impl, 5},
    {"savvy_ffi_compute_response_curve_deprecated_rast__impl", (DL_FUNC) &savvy_ffi_compute_response_curve_deprecated_rast__impl, 5},
    {"savvy_ffi_compute_response_curve_fixed__impl", (DL_FUNC) &savvy_ffi_compute_response_curve_fixed__impl, 7},
    {"savvy_ffi_compute_response_curve_fixed_deprecated__impl", (DL_FUNC) &savvy_ffi_compute_response_curve_fixed_deprecated__impl, 7},
    {"savvy_ffi_compute_response_curve_rast__impl", (DL_FUNC) &savvy_ffi_compute_response_curve_rast__impl, 5},
    {"savvy_ffi_compute_variable_ranges__impl", (DL_FUNC) &savvy_ffi_compute_variable_ranges__impl, 1},
    {"savvy_ffi_create_binary_feature__impl", (DL_FUNC) &savvy_ffi_create_binary_feature__impl, 3},
    {"savvy_ffi_create_hinge_feature__impl", (DL_FUNC) &savvy_ffi_create_hinge_feature__impl, 5},
    {"savvy_ffi_create_linear_feature__impl", (DL_FUNC) &savvy_ffi_create_linear_feature__impl, 4},
    {"savvy_ffi_create_product_feature__impl", (DL_FUNC) &savvy_ffi_create_product_feature__impl, 7},
    {"savvy_ffi_create_quadratic_feature__impl", (DL_FUNC) &savvy_ffi_create_quadratic_feature__impl, 4},
    {"savvy_ffi_create_threshold_feature__impl", (DL_FUNC) &savvy_ffi_create_threshold_feature__impl, 3},
    {"savvy_ffi_enmeval__impl", (DL_FUNC) &savvy_ffi_enmeval__impl, 20},
    {"savvy_ffi_eval_auc__impl", (DL_FUNC) &savvy_ffi_eval_auc__impl, 2},
    {"savvy_ffi_eval_correlation__impl", (DL_FUNC) &savvy_ffi_eval_correlation__impl, 2},
    {"savvy_ffi_eval_ipp_loglik__impl", (DL_FUNC) &savvy_ffi_eval_ipp_loglik__impl, 3},
    {"savvy_ffi_eval_logloss__impl", (DL_FUNC) &savvy_ffi_eval_logloss__impl, 2},
    {"savvy_ffi_eval_misclassification__impl", (DL_FUNC) &savvy_ffi_eval_misclassification__impl, 2},
    {"savvy_ffi_eval_model__impl", (DL_FUNC) &savvy_ffi_eval_model__impl, 2},
    {"savvy_ffi_eval_partial_roc__impl", (DL_FUNC) &savvy_ffi_eval_partial_roc__impl, 6},
    {"savvy_ffi_eval_square_error__impl", (DL_FUNC) &savvy_ffi_eval_square_error__impl, 2},
    {"savvy_ffi_eval_tss__impl", (DL_FUNC) &savvy_ffi_eval_tss__impl, 2},
    {"savvy_ffi_extract_occurrence_from_callback__impl", (DL_FUNC) &savvy_ffi_extract_occurrence_from_callback__impl, 6},
    {"savvy_ffi_extract_occurrence_from_terrio_rast__impl", (DL_FUNC) &savvy_ffi_extract_occurrence_from_terrio_rast__impl, 2},
    {"savvy_ffi_extract_predictions_deprecated__impl", (DL_FUNC) &savvy_ffi_extract_predictions_deprecated__impl, 5},
    {"savvy_ffi_extract_predictions_raw__impl", (DL_FUNC) &savvy_ffi_extract_predictions_raw__impl, 5},
    {"savvy_ffi_feature_eval__impl", (DL_FUNC) &savvy_ffi_feature_eval__impl, 2},
    {"savvy_ffi_feature_get_info__impl", (DL_FUNC) &savvy_ffi_feature_get_info__impl, 1},
    {"savvy_ffi_featured_space_create__impl", (DL_FUNC) &savvy_ffi_featured_space_create__impl, 4},
    {"savvy_ffi_featured_space_from_callback__impl", (DL_FUNC) &savvy_ffi_featured_space_from_callback__impl, 12},
    {"savvy_ffi_featured_space_from_terrio_rast__impl", (DL_FUNC) &savvy_ffi_featured_space_from_terrio_rast__impl, 7},
    {"savvy_ffi_featured_space_info__impl", (DL_FUNC) &savvy_ffi_featured_space_info__impl, 1},
    {"savvy_ffi_generate_features__impl", (DL_FUNC) &savvy_ffi_generate_features__impl, 7},
    {"savvy_ffi_get_entropy__impl", (DL_FUNC) &savvy_ffi_get_entropy__impl, 1},
    {"savvy_ffi_get_loss__impl", (DL_FUNC) &savvy_ffi_get_loss__impl, 1},
    {"savvy_ffi_get_weights__impl", (DL_FUNC) &savvy_ffi_get_weights__impl, 1},
    {"savvy_ffi_predict__impl", (DL_FUNC) &savvy_ffi_predict__impl, 2},
    {"savvy_ffi_predict_env_cloglog_java__impl", (DL_FUNC) &savvy_ffi_predict_env_cloglog_java__impl, 2},
    {"savvy_ffi_predict_env_logistic_java__impl", (DL_FUNC) &savvy_ffi_predict_env_logistic_java__impl, 2},
    {"savvy_ffi_predict_env_raw_java__impl", (DL_FUNC) &savvy_ffi_predict_env_raw_java__impl, 2},
    {"savvy_ffi_project_cloglog__impl", (DL_FUNC) &savvy_ffi_project_cloglog__impl, 3},
    {"savvy_ffi_project_cloglog_deprecated__impl", (DL_FUNC) &savvy_ffi_project_cloglog_deprecated__impl, 3},
    {"savvy_ffi_project_logistic__impl", (DL_FUNC) &savvy_ffi_project_logistic__impl, 3},
    {"savvy_ffi_project_logistic_deprecated__impl", (DL_FUNC) &savvy_ffi_project_logistic_deprecated__impl, 3},
    {"savvy_ffi_project_rast_memory__impl", (DL_FUNC) &savvy_ffi_project_rast_memory__impl, 3},
    {"savvy_ffi_project_rast_stream__impl", (DL_FUNC) &savvy_ffi_project_rast_stream__impl, 4},
    {"savvy_ffi_project_raw__impl", (DL_FUNC) &savvy_ffi_project_raw__impl, 3},
    {"savvy_ffi_project_raw_deprecated__impl", (DL_FUNC) &savvy_ffi_project_raw_deprecated__impl, 3},
    {"savvy_ffi_raster_cells_from_xy_terrio__impl", (DL_FUNC) &savvy_ffi_raster_cells_from_xy_terrio__impl, 3},
    {"savvy_ffi_raster_sample_indices_terrio__impl", (DL_FUNC) &savvy_ffi_raster_sample_indices_terrio__impl, 2},
    {"savvy_ffi_read_lambdas__impl", (DL_FUNC) &savvy_ffi_read_lambdas__impl, 2},
    {"savvy_ffi_regularization_path__impl", (DL_FUNC) &savvy_ffi_regularization_path__impl, 6},
    {"savvy_ffi_resolve_n_threads__impl", (DL_FUNC) &savvy_ffi_resolve_n_threads__impl, 1},
    {"savvy_ffi_seeded_sample_int__impl", (DL_FUNC) &savvy_ffi_seeded_sample_int__impl, 4},
    {"savvy_ffi_sequential_train__impl", (DL_FUNC) &savvy_ffi_sequential_train__impl, 9},
    {"savvy_ffi_serialize_model__impl", (DL_FUNC) &savvy_ffi_serialize_model__impl, 1},
    {"savvy_ffi_set_bias_weights__impl", (DL_FUNC) &savvy_ffi_set_bias_weights__impl, 2},
    {"savvy_ffi_set_prior_offsets__impl", (DL_FUNC) &savvy_ffi_set_prior_offsets__impl, 2},
    {"savvy_ffi_set_sample_expectations__impl", (DL_FUNC) &savvy_ffi_set_sample_expectations__impl, 4},
    {"savvy_ffi_set_streaming_eval__impl", (DL_FUNC) &savvy_ffi_set_streaming_eval__impl, 2},
    {"savvy_ffi_spatial_blocks__impl", (DL_FUNC) &savvy_ffi_spatial_blocks__impl, 6},
    {"savvy_ffi_train__impl", (DL_FUNC) &savvy_ffi_train__impl, 5},
    {"savvy_ffi_unserialize_model__impl", (DL_FUNC) &savvy_ffi_unserialize_model__impl, 1},
    {"savvy_ffi_write_lambdas__impl", (DL_FUNC) &savvy_ffi_write_lambdas__impl, 3},
    {"savvy_rust_layer_name_from_path__impl", (DL_FUNC) &savvy_rust_layer_name_from_path__impl, 1},
    {"savvy_CsvReader_close__impl", (DL_FUNC) &savvy_CsvReader_close__impl, 1},
    {"savvy_CsvReader_headers__impl", (DL_FUNC) &savvy_CsvReader_headers__impl, 1},
    {"savvy_CsvReader_next_record__impl", (DL_FUNC) &savvy_CsvReader_next_record__impl, 1},
    {"savvy_CsvReader_open__impl", (DL_FUNC) &savvy_CsvReader_open__impl, 2},
    {"savvy_CsvReader_read_double_column__impl", (DL_FUNC) &savvy_CsvReader_read_double_column__impl, 2},
    {"savvy_CsvWriter_close__impl", (DL_FUNC) &savvy_CsvWriter_close__impl, 1},
    {"savvy_CsvWriter_open__impl", (DL_FUNC) &savvy_CsvWriter_open__impl, 3},
    {"savvy_CsvWriter_print_double__impl", (DL_FUNC) &savvy_CsvWriter_print_double__impl, 3},
    {"savvy_CsvWriter_print_str__impl", (DL_FUNC) &savvy_CsvWriter_print_str__impl, 3},
    {"savvy_CsvWriter_println__impl", (DL_FUNC) &savvy_CsvWriter_println__impl, 1},
    {"savvy_GridDimension_coords_to_rowcol__impl", (DL_FUNC) &savvy_GridDimension_coords_to_rowcol__impl, 3},
    {"savvy_GridDimension_create__impl", (DL_FUNC) &savvy_GridDimension_create__impl, 5},
    {"savvy_GridDimension_info__impl", (DL_FUNC) &savvy_GridDimension_info__impl, 1},
    {"savvy_GridFloat_create__impl", (DL_FUNC) &savvy_GridFloat_create__impl, 3},
    {"savvy_GridFloat_from_matrix_col_major__impl", (DL_FUNC) &savvy_GridFloat_from_matrix_col_major__impl, 8},
    {"savvy_GridFloat_get_value__impl", (DL_FUNC) &savvy_GridFloat_get_value__impl, 3},
    {"savvy_GridFloat_get_values_batch__impl", (DL_FUNC) &savvy_GridFloat_get_values_batch__impl, 3},
    {"savvy_GridFloat_has_data__impl", (DL_FUNC) &savvy_GridFloat_has_data__impl, 3},
    {"savvy_GridFloat_info__impl", (DL_FUNC) &savvy_GridFloat_info__impl, 1},
    {"savvy_GridFloat_read_asc__impl", (DL_FUNC) &savvy_GridFloat_read_asc__impl, 1},
    {"savvy_GridFloat_read_file__impl", (DL_FUNC) &savvy_GridFloat_read_file__impl, 1},
    {"savvy_GridFloat_set_from_matrix_col_major__impl", (DL_FUNC) &savvy_GridFloat_set_from_matrix_col_major__impl, 4},
    {"savvy_GridFloat_set_value__impl", (DL_FUNC) &savvy_GridFloat_set_value__impl, 4},
    {"savvy_GridFloat_to_matrix_na__impl", (DL_FUNC) &savvy_GridFloat_to_matrix_na__impl, 1},
    {"savvy_GridFloat_to_matrix_raw__impl", (DL_FUNC) &savvy_GridFloat_to_matrix_raw__impl, 1},
    {"savvy_GridFloat_write_asc__impl", (DL_FUNC) &savvy_GridFloat_write_asc__impl, 3},
    {"savvy_Layer_create__impl", (DL_FUNC) &savvy_Layer_create__impl, 2},
    {"savvy_Layer_info__impl", (DL_FUNC) &savvy_Layer_info__impl, 1},
    {"savvy_MaxentRaster_cells_from_xy__impl", (DL_FUNC) &savvy_MaxentRaster_cells_from_xy__impl, 4},
    {"savvy_MaxentRaster_crop__impl", (DL_FUNC) &savvy_MaxentRaster_crop__impl, 5},
    {"savvy_MaxentRaster_extract_xy__impl", (DL_FUNC) &savvy_MaxentRaster_extract_xy__impl, 3},
    {"savvy_MaxentRaster_from_cells_matrix__impl", (DL_FUNC) &savvy_MaxentRaster_from_cells_matrix__impl, 11},
    {"savvy_MaxentRaster_from_r_stream__impl", (DL_FUNC) &savvy_MaxentRaster_from_r_stream__impl, 12},
    {"savvy_MaxentRaster_info__impl", (DL_FUNC) &savvy_MaxentRaster_info__impl, 1},
    {"savvy_MaxentRaster_is_in_memory__impl", (DL_FUNC) &savvy_MaxentRaster_is_in_memory__impl, 1},
    {"savvy_MaxentRaster_open_asc__impl", (DL_FUNC) &savvy_MaxentRaster_open_asc__impl, 1},
    {"savvy_MaxentRaster_open_asc_bands__impl", (DL_FUNC) &savvy_MaxentRaster_open_asc_bands__impl, 3},
    {"savvy_MaxentRaster_preview__impl", (DL_FUNC) &savvy_MaxentRaster_preview__impl, 3},
    {"savvy_MaxentRaster_read_rows__impl", (DL_FUNC) &savvy_MaxentRaster_read_rows__impl, 3},
    {"savvy_MaxentRaster_set_names__impl", (DL_FUNC) &savvy_MaxentRaster_set_names__impl, 2},
    {"savvy_MaxentRaster_source_obj__impl", (DL_FUNC) &savvy_MaxentRaster_source_obj__impl, 1},
    {"savvy_MaxentRaster_valid_cells__impl", (DL_FUNC) &savvy_MaxentRaster_valid_cells__impl, 1},
    {"savvy_MaxentRaster_with_names__impl", (DL_FUNC) &savvy_MaxentRaster_with_names__impl, 2},
    {"savvy_MaxentRaster_write_asc__impl", (DL_FUNC) &savvy_MaxentRaster_write_asc__impl, 2},
    {"savvy_Sample_create__impl", (DL_FUNC) &savvy_Sample_create__impl, 6},
    {"savvy_Sample_get_feature__impl", (DL_FUNC) &savvy_Sample_get_feature__impl, 3},
    {"savvy_Sample_info__impl", (DL_FUNC) &savvy_Sample_info__impl, 1},
    {"savvy_Sample_set_feature__impl", (DL_FUNC) &savvy_Sample_set_feature__impl, 3},
    {NULL, NULL, 0}
};

void R_init_maxentrust(DllInfo *dll) {
    R_registerRoutines(dll, NULL, CallEntries, NULL, NULL);
    R_useDynamicSymbols(dll, FALSE);

    // Functions for initialization, if any.

}
