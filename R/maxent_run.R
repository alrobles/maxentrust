# Normalize supported `env_grids` inputs into a named list of `GridFloat`s:
#   (a) named or unnamed list of `GridFloat` objects,
#   (b) `MaxentRaster` (`maxent_rast()`),
#   (c) character vector of `.tif` / `.asc` raster paths (opened via `terrio`),
#   (d) `terra::SpatRaster`.
.normalize_env_grids <- function(env_grids, nodata_value = -9999) {
  if (inherits(env_grids, "MaxentRaster") ||
      inherits(env_grids, "terrio_rast") ||
      is.character(env_grids) ||
      inherits(env_grids, "SpatRaster")) {
    explicit_names <- if (is.character(env_grids)) names(env_grids) else NULL
    r <- maxent_rast(env_grids, nodata = nodata_value)
    inf <- maxent_rast_info(r)
    if (abs(inf$res[1L] - inf$res[2L]) > 1e-6 * max(inf$res)) {
      stop("Grid cells must be square (equal x and y resolution)", call. = FALSE)
    }
    lyr_names <- inf$names
    if (!is.null(explicit_names) &&
        length(explicit_names) == inf$nlyrs &&
        all(!is.na(explicit_names) & nzchar(explicit_names))) {
      lyr_names <- as.character(explicit_names)
    }
    empty_mask <- is.na(lyr_names) | !nzchar(lyr_names)
    if (any(empty_mask)) {
      lyr_names[empty_mask] <- paste0("layer_", which(empty_mask))
    }
    vals_mat <- maxent_rast_values(r)
    grids <- vector("list", inf$nlyrs)
    for (j in seq_len(inf$nlyrs)) {
      col_vals <- vals_mat[, j]
      bad <- !is.finite(col_vals) | col_vals == nodata_value
      if (is.finite(inf$nodata)) {
        bad <- bad | col_vals == inf$nodata
      }
      if (any(bad)) {
        col_vals[bad] <- NA_real_
      }
      mat_j <- matrix(col_vals, nrow = inf$nrows, ncol = inf$ncols, byrow = TRUE)
      grids[[j]] <- maxent_grid_from_matrix(
        mat_j,
        xll = inf$xmin,
        yll = inf$ymin,
        cellsize = inf$res[1L],
        nodata = nodata_value,
        name = lyr_names[j]
      )
    }
    names(grids) <- lyr_names
    return(grids)
  }

  if (!is.list(env_grids) || length(env_grids) == 0L) {
    stop(
      "'env_grids' must be a list of Grid objects, a MaxentRaster, raster file paths, or a terra::SpatRaster",
      call. = FALSE
    )
  }
  is_gf <- vapply(
    env_grids,
    function(g) inherits(g, "maxentrust::GridFloat") || inherits(g, "GridFloat"),
    logical(1L)
  )
  if (!all(is_gf)) {
    stop("'env_grids' must be a list of Grid objects", call. = FALSE)
  }

  nms <- names(env_grids)
  if (is.null(nms)) {
    nms <- rep("", length(env_grids))
  }
  for (i in seq_along(env_grids)) {
    if (is.na(nms[i]) || !nzchar(nms[i])) {
      g_nm <- maxent_grid_info(env_grids[[i]])$name
      nms[i] <- if (!is.null(g_nm) && nzchar(g_nm)) g_nm else paste0("layer_", i)
    }
  }
  names(env_grids) <- nms
  env_grids
}

#' Run a Complete Maxent Species Distribution Modelling Workflow
#'
#' Provides a single high-level entry point that mirrors running the Java
#' Maxent GUI with one click. Starting from raw environmental grids and
#' occurrence records, the function:
#' \enumerate{
#'   \item Reads and validates occurrence records.
#'   \item Samples background points.
#'   \item Extracts environmental values and builds features.
#'   \item Trains the Maxent model.
#'   \item Projects the model onto the full landscape (cloglog output).
#'   \item Evaluates model performance (AUC).
#'   \item Computes percent contribution and permutation importance.
#'   \item Writes standard output files (lambdas, omission CSV,
#'     sample-predictions CSV, optional prediction PNG, optional response curve
#'     and variable-importance PNGs, and `maxentResults.csv`).
#'   \item Prints a performance summary to the console.
#' }
#'
#' @param species Character: species name (used in file names and the console
#'   report).
#' @param env_grids Environmental layers supplied as: (a) a named or unnamed
#'   `list` of `GridFloat` objects, (b) a pure-Rust `MaxentRaster`
#'   ([maxent_rast()]), (c) a `character` vector of `.tif` or `.asc` raster
#'   file paths (opened without GDAL via `terrio`), or (d) a
#'   `terra::SpatRaster`.
#' @param occ_df A `data.frame` (or CSV path) with occurrence records.
#' @param output_dir Character: directory where all output files are written
#'   (created if it does not exist).
#' @param lon_col Character: longitude column name in `occ_df` (default
#'   `"long"`).
#' @param lat_col Character: latitude column name in `occ_df` (default
#'   `"lat"`).
#' @param n_background Integer: number of background points (default `10000L`).
#' @param types Character vector of feature types passed to
#'   [maxent_generate_features()] (default `c("linear", "quadratic", "hinge")`).
#' @param n_hinges Integer: number of hinge knots (default `15L`).
#' @param max_iter Integer: maximum training iterations (default `500L`).
#' @param seed Integer or `NULL`: random seed for background sampling (default
#'   `42L`). When supplied, sampling uses a deterministic Rust PRNG so the
#'   caller's `.Random.seed` is left untouched.
#' @param bias_weights Optional numeric vector of per-background-point bias
#'   weights. Must have length equal to the sampled background count (excluding
#'   occurrences). Pass `NULL` (default) for uniform background.
#' @param categorical Character vector of variable names that should be treated
#'   as categorical. Pass `NULL` (default) for all continuous.
#' @param nodata_value Numeric: sentinel value treated as missing data (default
#'   `-9999`). Samples with this value (or `NA`) in any variable are removed
#'   before training.
#' @param response_curves Logical: write response curve and variable-importance
#'   PNGs (default `TRUE`).
#' @param pictures Logical: write prediction map PNG (default `TRUE`).
#' @param verbose Logical: print a performance summary to the console via
#'   [maxent_print_results()] (default `TRUE`).
#' @return A named list with:
#'   \describe{
#'     \item{model}{Trained `FeaturedSpace` external pointer.}
#'     \item{fit_result}{List returned by [maxent_fit()].}
#'     \item{evaluation}{List returned by [maxent_evaluate()].}
#'     \item{contributions}{`data.frame` of percent contributions.}
#'     \item{permutation_importance}{`data.frame` of permutation importances.}
#'     \item{output_dir}{The output directory used.}
#'   }
#' @export
#' @examples
#' g1 <- maxent_grid_from_matrix(matrix(1:16, 4, 4), xll = 0, yll = 0, cellsize = 1, name = "bio1")
#' g2 <- maxent_grid_from_matrix(matrix(16:1, 4, 4), xll = 0, yll = 0, cellsize = 1, name = "bio12")
#' occ <- data.frame(long = c(0.5, 1.5, 2.5, 3.5, 2.5), lat = c(3.5, 2.5, 1.5, 0.5, 2.5))
#' out_dir <- tempfile("mx_run_")
#' result <- maxent_run(
#'   species = "Example_sp",
#'   env_grids = list(bio1 = g1, bio12 = g2),
#'   occ_df = occ,
#'   output_dir = out_dir,
#'   n_background = 16L,
#'   types = "linear",
#'   max_iter = 20L,
#'   response_curves = FALSE,
#'   pictures = FALSE,
#'   verbose = FALSE
#' )
#' result$evaluation$auc
#' unlink(out_dir, recursive = TRUE)
maxent_run <- function(species,
                       env_grids,
                       occ_df,
                       output_dir,
                       lon_col = "long",
                       lat_col = "lat",
                       n_background = 10000L,
                       types = c("linear", "quadratic", "hinge"),
                       n_hinges = 15L,
                       max_iter = 500L,
                       seed = 42L,
                       bias_weights = NULL,
                       categorical = NULL,
                       nodata_value = -9999,
                       response_curves = TRUE,
                       pictures = TRUE,
                       verbose = TRUE) {
  env_grids <- .normalize_env_grids(env_grids, nodata_value = nodata_value)
  feature_names <- names(env_grids)

  if (!dir.exists(output_dir)) {
    dir.create(output_dir, recursive = TRUE)
  }

  # --- 1. Read occurrences ---------------------------------------------------
  ref_grid <- env_grids[[1L]]
  info <- maxent_grid_info(ref_grid)
  dim_obj <- maxent_dimension(
    nrows = info$nrows,
    ncols = info$ncols,
    xll = info$xll,
    yll = info$yll,
    cellsize = info$cellsize
  )

  occ <- maxent_read_occurrences(
    occ_df,
    dim_obj,
    lon_col = lon_col,
    lat_col = lat_col
  )

  # --- 2. Background points --------------------------------------------------
  bg_seed <- if (is.null(seed)) NULL else as.integer(seed)
  bg <- maxent_background_indices(
    ref_grid,
    n = as.integer(n_background),
    seed = bg_seed
  )

  # --- 3. Extract environmental values and build features -------------------
  all_rows <- c(bg$rows, occ$rows)
  all_cols <- c(bg$cols, occ$cols)
  n_total <- length(all_rows)

  sample_indices <- seq(length(bg$rows), n_total - 1L)

  int_rows <- as.integer(all_rows)
  int_cols <- as.integer(all_cols)

  env_vals <- lapply(env_grids, function(g) {
    grid_get_values_batch(g, int_rows, int_cols)
  })
  names(env_vals) <- feature_names

  # --- 3b. Handle missing data (NODATA / NA) ---------------------------------
  n_bg_orig <- length(bg$rows)
  n_occ_orig <- length(occ$rows)
  valid_idx <- maxent_complete_cases(env_vals, nodata_value = nodata_value)
  n_removed <- n_total - length(valid_idx)
  if (n_removed > 0L) {
    message(sprintf(
      "Removed %d points with missing data (NODATA=%g or NA)",
      n_removed,
      nodata_value
    ))
    env_vals <- lapply(env_vals, function(v) v[valid_idx])
    old_to_new <- rep(NA_integer_, n_total)
    old_to_new[valid_idx] <- seq_along(valid_idx) - 1L
    sample_indices <- as.integer(stats::na.omit(old_to_new[sample_indices + 1L]))
    n_total <- length(valid_idx)

    all_rows <- all_rows[valid_idx]
    all_cols <- all_cols[valid_idx]
    int_rows <- as.integer(all_rows)
    int_cols <- as.integer(all_cols)

    occ_1based <- sample_indices + 1L
    occ$rows <- all_rows[occ_1based]
    occ$cols <- all_cols[occ_1based]
    bg_mask <- rep(TRUE, n_total)
    bg_mask[occ_1based] <- FALSE
    bg$rows <- all_rows[bg_mask]
    bg$cols <- all_cols[bg_mask]
  }

  features <- maxent_generate_features(
    env_vals,
    types = as.character(types),
    n_hinges = as.integer(n_hinges),
    categorical = categorical,
    n_samples = length(sample_indices)
  )

  # --- 4. Train --------------------------------------------------------------
  full_bias <- NULL
  if (!is.null(bias_weights)) {
    if (length(bias_weights) != n_bg_orig) {
      stop(sprintf(
        "bias_weights must have length %d (background points only, excluding occurrences), got %d",
        n_bg_orig,
        length(bias_weights)
      ))
    }
    full_bias <- c(as.numeric(bias_weights), rep(1.0, n_occ_orig))
    if (n_removed > 0L) {
      full_bias <- full_bias[valid_idx]
    }
  }

  fs <- maxent_featured_space(
    n_total,
    as.integer(sample_indices),
    features,
    bias_weights = full_bias
  )
  fit_result <- maxent_fit(
    fs,
    max_iter = as.integer(max_iter),
    convergence = 1e-5
  )

  # --- 5. Evaluate -----------------------------------------------------------
  grid_list <- unname(env_grids)
  pres_preds <- maxent_extract_predictions_raw(
    fs,
    grid_list,
    feature_names,
    occ$rows,
    occ$cols
  )
  bg_preds <- maxent_extract_predictions_raw(
    fs,
    grid_list,
    feature_names,
    bg$rows,
    bg$cols
  )

  pres_ok <- is.finite(pres_preds)
  bg_ok <- is.finite(bg_preds)
  if (!all(pres_ok)) {
    n_bad <- sum(!pres_ok)
    message(sprintf(
      "Filtered %d/%d non-finite presence predictions",
      n_bad,
      length(pres_preds)
    ))
    pres_preds <- pres_preds[pres_ok]
    occ$rows <- occ$rows[pres_ok]
    occ$cols <- occ$cols[pres_ok]
  }
  if (!all(bg_ok)) {
    n_bad <- sum(!bg_ok)
    message(sprintf(
      "Filtered %d/%d non-finite background predictions",
      n_bad,
      length(bg_preds)
    ))
    bg_preds <- bg_preds[bg_ok]
    bg$rows <- bg$rows[bg_ok]
    bg$cols <- bg$cols[bg_ok]
  }
  if (length(pres_preds) == 0L) {
    stop("No finite presence predictions -- model cannot be evaluated")
  }

  eval_result <- maxent_evaluate(pres_preds, bg_preds)

  # --- 6. Diagnostics --------------------------------------------------------
  contrib <- maxent_percent_contribution(fs, feature_names)
  perm_seed <- if (is.null(seed)) 42L else as.integer(seed)
  perm_imp <- maxent_permutation_importance(
    fs,
    grid_list,
    feature_names,
    occ$rows,
    occ$cols,
    bg$rows,
    bg$cols,
    seed = perm_seed
  )

  # --- 7. Write standard output artifacts ------------------------------------
  maxent_save_lambdas(fs, file.path(output_dir, paste0(species, ".lambdas")))
  maxent_write_omission_csv(
    fs,
    grid_list,
    feature_names,
    occ$rows,
    occ$cols,
    output_dir = output_dir,
    species = species
  )
  maxent_write_sample_predictions(
    fs,
    grid_list,
    feature_names,
    occ$rows,
    occ$cols,
    output_dir = output_dir,
    species = species
  )

  if (isTRUE(pictures)) {
    pred_grid <- maxent_project_cloglog(fs, grid_list, feature_names)
    maxent_write_prediction_png(
      pred_grid,
      file.path(output_dir, paste0(species, ".png")),
      presence_rows = occ$rows,
      presence_cols = occ$cols
    )
  }

  if (isTRUE(response_curves)) {
    maxent_plot_response_curves(
      fs,
      grid_list,
      feature_names,
      output_dir = output_dir,
      species = species
    )
    maxent_plot_variable_importance(
      contrib,
      perm_imp,
      species = species,
      output_dir = output_dir
    )
  }

  # --- 8. Print performance summary to console ------------------------------
  if (isTRUE(verbose)) {
    maxent_print_results(
      species = species,
      eval_result = eval_result,
      contributions_df = contrib,
      perm_imp_df = perm_imp,
      n_presence = length(occ$rows),
      n_background = length(bg$rows),
      fit_result = fit_result
    )
  }

  # --- 9. Append to maxentResults.csv ---------------------------------------
  results_csv <- file.path(output_dir, "maxentResults.csv")
  maxent_append_results_csv(
    results_file = results_csv,
    species = species,
    n_training = length(occ$rows),
    training_gain = fit_result$gain,
    training_auc = eval_result$auc,
    entropy = fit_result$entropy,
    contributions_df = contrib,
    perm_imp_df = perm_imp
  )

  list(
    model = fs,
    fit_result = fit_result,
    evaluation = eval_result,
    contributions = contrib,
    permutation_importance = perm_imp,
    output_dir = output_dir
  )
}
