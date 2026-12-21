#' Write a Maxent Prediction Grid as a PNG Image
#'
#' Converts a `GridFloat` (or single-layer `MaxentRaster`) prediction grid to a
#' color PNG image using the canonical Maxent color ramp (red = high, blue =
#' low). Optionally overlays presence and test-point locations, and renders a
#' small legend.
#'
#' @param grid External pointer to a `GridFloat` prediction grid (e.g. from
#'   [maxent_project_cloglog()]) or a single-layer `MaxentRaster`.
#' @param filename Character: path for the output PNG file.
#' @param presence_rows Integer vector of presence row indices (0-based) or
#'   `NULL` (default).
#' @param presence_cols Integer vector of presence column indices (0-based) or
#'   `NULL` (default).
#' @param test_rows Integer vector of test-set row indices (0-based) or `NULL`
#'   (default).
#' @param test_cols Integer vector of test-set column indices (0-based) or
#'   `NULL` (default).
#' @param mode Color mode passed to [maxent_color_ramp()]: one of `"plain"`
#'   (default), `"log"`, `"blackandwhite"`, or `"redandyellow"`.
#' @param legend Logical: draw a color-bar legend (default `TRUE`).
#' @param width Integer: PNG width in pixels (default `800L`).
#' @param height Integer: PNG height in pixels (default `600L`).
#' @return Invisibly returns `filename`.
#' @export
#' @examples
#' g <- maxent_grid_from_matrix(matrix(seq(0.1, 0.9, length.out = 9), 3, 3), 0, 0, 1)
#' tmp <- tempfile(fileext = ".png")
#' maxent_write_prediction_png(g, tmp, width = 100L, height = 100L)
#' file.exists(tmp)
#' unlink(tmp)
maxent_write_prediction_png <- function(grid,
                                        filename,
                                        presence_rows = NULL,
                                        presence_cols = NULL,
                                        test_rows = NULL,
                                        test_cols = NULL,
                                        mode = "plain",
                                        legend = TRUE,
                                        width = 800L,
                                        height = 600L) {
  if (inherits(grid, "MaxentRaster") || inherits(grid, "terrio_rast") || inherits(grid, "SpatRaster")) {
    grid <- maxent_grid_from_terra(grid)
  }

  mat <- maxent_grid_to_matrix(grid)
  if (is.null(mat)) {
    stop("Could not extract matrix from grid")
  }

  nrows <- nrow(mat)
  ncols <- ncol(mat)
  n_pal <- 1020L
  pal <- maxent_color_ramp(n_pal, mode = mode)

  if (all(is.na(mat))) {
    val_min <- 0
    val_max <- 0
  } else {
    val_min <- min(mat, na.rm = TRUE)
    val_max <- max(mat, na.rm = TRUE)
  }

  # Map values to palette indices (1..n_pal): high values -> index 1 (red),
  # low values -> index n_pal (blue).
  if (val_max > val_min) {
    idx <- round((val_max - mat) / (val_max - val_min) * (n_pal - 1L)) + 1L
  } else {
    idx <- matrix(1L, nrow = nrows, ncol = ncols)
  }
  idx[is.na(mat)] <- NA_integer_

  rgb_mat <- grDevices::col2rgb(pal) / 255

  red_layer <- matrix(0.85, nrow = nrows, ncol = ncols)
  green_layer <- matrix(0.85, nrow = nrows, ncol = ncols)
  blue_layer <- matrix(0.85, nrow = nrows, ncol = ncols)

  valid <- !is.na(idx)
  idx_v <- idx[valid]

  red_layer[valid] <- rgb_mat[1, idx_v]
  green_layer[valid] <- rgb_mat[2, idx_v]
  blue_layer[valid] <- rgb_mat[3, idx_v]

  # Assemble raster array (rows from top -> flip)
  img <- array(NA_real_, dim = c(nrows, ncols, 3))
  img[, , 1] <- red_layer[nrows:1, ]
  img[, , 2] <- green_layer[nrows:1, ]
  img[, , 3] <- blue_layer[nrows:1, ]

  has_png_dev <- isTRUE(capabilities("png")) || isTRUE(capabilities("cairo"))
  if (!has_png_dev) {
    if (!requireNamespace("png", quietly = TRUE)) {
      stop(
        "PNG graphics device is unavailable and optional package 'png' is not installed.",
        call. = FALSE
      )
    }
    png::writePNG(img, filename)
    return(invisible(filename))
  }

  .with_png_device(
    filename,
    width = as.integer(width),
    height = as.integer(height),
    mar = c(0, 0, 0, 0),
    function() {
      graphics::plot.new()
      graphics::plot.window(
        xlim = c(0, ncols),
        ylim = c(0, nrows),
        xaxs = "i",
        yaxs = "i"
      )
      graphics::rasterImage(img, 0, 0, ncols, nrows)

      if (!is.null(presence_rows) && length(presence_rows) > 0) {
        px <- as.integer(presence_cols) + 0.5
        py <- as.integer(presence_rows) + 0.5
        graphics::points(
          px,
          py,
          pch = 21,
          bg = "white",
          col = "black",
          cex = 0.8,
          lwd = 0.5
        )
      }

      if (!is.null(test_rows) && length(test_rows) > 0) {
        px <- as.integer(test_cols) + 0.5
        py <- as.integer(test_rows) + 0.5
        graphics::points(
          px,
          py,
          pch = 21,
          bg = "#EE82EE",
          col = "black",
          cex = 0.8,
          lwd = 0.5
        )
      }

      if (legend) {
        leg_x <- ncols * 0.93
        leg_y0 <- nrows * 0.10
        leg_y1 <- nrows * 0.90
        leg_w <- ncols * 0.04
        n_leg <- 100L
        leg_pal <- maxent_color_ramp(n_leg, mode = mode)
        for (i in seq_len(n_leg)) {
          yb <- leg_y0 + (i - 1L) * (leg_y1 - leg_y0) / n_leg
          yt <- leg_y0 + i * (leg_y1 - leg_y0) / n_leg
          graphics::rect(
            leg_x,
            yb,
            leg_x + leg_w,
            yt,
            col = leg_pal[n_leg - i + 1L],
            border = NA
          )
        }
        graphics::rect(
          leg_x,
          leg_y0,
          leg_x + leg_w,
          leg_y1,
          border = "black",
          lwd = 0.8
        )
        graphics::text(
          leg_x - leg_w * 0.3,
          leg_y1,
          sprintf("%.2f", val_max),
          adj = 1,
          cex = 0.7
        )
        graphics::text(
          leg_x - leg_w * 0.3,
          leg_y0,
          sprintf("%.2f", val_min),
          adj = 1,
          cex = 0.7
        )
      }
    }
  )

  invisible(filename)
}

#' Write an Omission / Threshold CSV
#'
#' Computes cumulative predictions at all background + presence locations and
#' derives standard threshold statistics, writing the result to
#' `<output_dir>/<species>_omission.csv`. The output format mirrors
#' `density/Runner.java::writeCumulativeIndex()`.
#'
#' @param model External pointer to a trained `FeaturedSpace` object.
#' @param env_grids List of external pointers to `GridFloat` objects.
#' @param feature_names Character vector of environmental variable names.
#' @param presence_rows Integer vector of presence row indices (0-based).
#' @param presence_cols Integer vector of presence column indices (0-based).
#' @param output_dir Character: directory for output files.
#' @param species Character: species name (used in the filename).
#' @param test_rows Integer vector of test row indices (0-based) or `NULL`
#'   (default).
#' @param test_cols Integer vector of test column indices (0-based) or `NULL`
#'   (default).
#' @return Invisibly returns the path to the written CSV file.
#' @export
#' @examples
#' g1 <- maxent_grid_from_matrix(matrix(1:9, 3, 3), 0, 0, 1, name = "bio1")
#' g2 <- maxent_grid_from_matrix(matrix(9:1, 3, 3), 0, 0, 1, name = "bio12")
#' feats <- maxent_generate_features(list(bio1 = 1:9, bio12 = 9:1), "linear")
#' fs <- maxent_featured_space(9L, c(6L, 7L, 8L), feats)
#' maxent_fit(fs, max_iter = 20L)
#' out_dir <- tempfile("mx_om_")
#' p <- maxent_write_omission_csv(
#'   fs, list(g1, g2), c("bio1", "bio12"),
#'   c(2L, 2L, 2L), c(0L, 1L, 2L), output_dir = out_dir, species = "Sp1"
#' )
#' file.exists(p)
#' unlink(out_dir, recursive = TRUE)
maxent_write_omission_csv <- function(model,
                                      env_grids,
                                      feature_names,
                                      presence_rows,
                                      presence_cols,
                                      output_dir,
                                      species,
                                      test_rows = NULL,
                                      test_cols = NULL) {
  if (!dir.exists(output_dir)) {
    dir.create(output_dir, recursive = TRUE)
  }

  feature_names <- as.character(feature_names)
  presence_rows <- as.integer(presence_rows)
  presence_cols <- as.integer(presence_cols)

  H <- maxent_model_entropy(model)
  expH <- exp(H)

  raw_java_to_cloglog_java <- function(raw_java) {
    1.0 - exp(-expH * raw_java)
  }

  proj_grid <- maxent_project_raw(model, env_grids, feature_names)
  bg_mat <- maxent_grid_to_matrix(proj_grid)
  all_raw <- as.numeric(bg_mat[!is.na(bg_mat)])

  all_sorted <- sort(all_raw)
  n_bg <- length(all_sorted)
  max_raw <- if (n_bg > 0L && max(all_sorted) > 0) max(all_sorted) else 1.0

  raw_to_cum <- function(raw_vals) {
    vapply(raw_vals, function(v) {
      mean(all_sorted <= v)
    }, numeric(1L))
  }

  pres_raw <- maxent_extract_predictions_raw(
    model,
    env_grids,
    feature_names,
    presence_rows,
    presence_cols
  )
  pres_raw <- pres_raw[is.finite(pres_raw)]
  pres_cum <- raw_to_cum(pres_raw)

  has_test <- !is.null(test_rows) && length(test_rows) > 0
  if (has_test) {
    test_raw <- maxent_extract_predictions_raw(
      model,
      env_grids,
      feature_names,
      as.integer(test_rows),
      as.integer(test_cols)
    )
    test_raw <- test_raw[is.finite(test_raw)]
    test_cum <- raw_to_cum(test_raw)
  }

  cum_thresholds <- seq(0, 1, length.out = max(1L, n_bg))

  omit_train <- function(t) mean(pres_cum < t)
  omit_test <- function(t) {
    if (!has_test) return(NA_real_)
    mean(test_cum < t)
  }

  fixed_thresholds <- c(0.01, 0.05, 0.10)
  fixed_names <- c(
    "Fixed cumulative value 1",
    "Fixed cumulative value 5",
    "Fixed cumulative value 10"
  )

  min_train_cum <- min(pres_cum)
  pct10_cum <- stats::quantile(pres_cum, 0.10, names = FALSE)

  find_equal_ss <- function(preds_cum) {
    ts <- sort(unique(c(preds_cum, cum_thresholds)))
    best_t <- ts[1]
    best_d <- Inf
    for (t in ts) {
      sens <- mean(preds_cum >= t)
      spec <- mean(all_sorted / max_raw < t)
      d <- abs(sens - spec)
      if (d < best_d) {
        best_d <- d
        best_t <- t
      }
    }
    best_t
  }

  find_max_ss <- function(preds_cum) {
    ts <- sort(unique(c(preds_cum, cum_thresholds)))
    best_t <- ts[1]
    best_s <- -Inf
    for (t in ts) {
      sens <- mean(preds_cum >= t)
      spec <- mean(all_sorted / max_raw < t)
      s <- sens + spec
      if (s > best_s) {
        best_s <- s
        best_t <- t
      }
    }
    best_t
  }

  t_equal_train <- find_equal_ss(pres_cum)
  t_max_train <- find_max_ss(pres_cum)

  threshold_names <- c(
    fixed_names,
    "Minimum training presence",
    "10 percentile training presence",
    "Equal training sensitivity and specificity",
    "Maximum training sensitivity plus specificity"
  )
  threshold_values <- c(
    fixed_thresholds,
    min_train_cum,
    pct10_cum,
    t_equal_train,
    t_max_train
  )

  if (has_test) {
    t_equal_test <- find_equal_ss(test_cum)
    t_max_test <- find_max_ss(test_cum)
    threshold_names <- c(
      threshold_names,
      "Equal test sensitivity and specificity",
      "Maximum test sensitivity plus specificity"
    )
    threshold_values <- c(threshold_values, t_equal_test, t_max_test)
  }

  omission_train <- vapply(threshold_values, omit_train, numeric(1L))
  omission_test <- vapply(threshold_values, omit_test, numeric(1L))
  bg_predicted <- vapply(threshold_values, function(t) {
    mean(all_sorted >= t * max_raw)
  }, numeric(1L))

  cloglog_thresholds <- vapply(threshold_values, function(t) {
    raw_java_at_t <- stats::quantile(all_sorted, t, names = FALSE)
    raw_java_to_cloglog_java(raw_java_at_t)
  }, numeric(1L))

  out <- data.frame(
    Threshold = threshold_names,
    `Cumulative threshold` = threshold_values,
    `Cloglog threshold` = cloglog_thresholds,
    Area = bg_predicted,
    `Training omission` = omission_train,
    `Test omission` = omission_test,
    stringsAsFactors = FALSE,
    check.names = FALSE
  )

  csv_path <- file.path(output_dir, paste0(species, "_omission.csv"))
  utils::write.csv(out, csv_path, row.names = FALSE)
  invisible(csv_path)
}

#' Write Sample Predictions CSV
#'
#' Computes model predictions at presence (and optionally test) locations and
#' writes `<output_dir>/<species>_samplePredictions.csv`.
#'
#' @param model External pointer to a trained `FeaturedSpace` object.
#' @param env_grids List of external pointers to `GridFloat` objects.
#' @param feature_names Character vector of environmental variable names.
#' @param presence_rows Integer vector of presence row indices (0-based).
#' @param presence_cols Integer vector of presence column indices (0-based).
#' @param output_dir Character: directory for the output file.
#' @param species Character: species name (used in the filename).
#' @param test_rows Integer vector of test row indices (0-based) or `NULL`
#'   (default).
#' @param test_cols Integer vector of test column indices (0-based) or `NULL`
#'   (default).
#' @return Invisibly returns the path to the written CSV.
#' @export
#' @examples
#' g1 <- maxent_grid_from_matrix(matrix(1:9, 3, 3), 0, 0, 1, name = "bio1")
#' g2 <- maxent_grid_from_matrix(matrix(9:1, 3, 3), 0, 0, 1, name = "bio12")
#' feats <- maxent_generate_features(list(bio1 = 1:9, bio12 = 9:1), "linear")
#' fs <- maxent_featured_space(9L, c(6L, 7L, 8L), feats)
#' maxent_fit(fs, max_iter = 20L)
#' out_dir <- tempfile("mx_sp_")
#' p <- maxent_write_sample_predictions(
#'   fs, list(g1, g2), c("bio1", "bio12"),
#'   c(2L, 2L, 2L), c(0L, 1L, 2L), output_dir = out_dir, species = "Sp1"
#' )
#' file.exists(p)
#' unlink(out_dir, recursive = TRUE)
maxent_write_sample_predictions <- function(model,
                                            env_grids,
                                            feature_names,
                                            presence_rows,
                                            presence_cols,
                                            output_dir,
                                            species,
                                            test_rows = NULL,
                                            test_cols = NULL) {
  if (!dir.exists(output_dir)) {
    dir.create(output_dir, recursive = TRUE)
  }

  feature_names <- as.character(feature_names)
  presence_rows <- as.integer(presence_rows)
  presence_cols <- as.integer(presence_cols)

  pres_raw <- maxent_extract_predictions_raw(
    model,
    env_grids,
    feature_names,
    presence_rows,
    presence_cols
  )

  H <- maxent_model_entropy(model)
  expH <- exp(H)

  raw_java_to_cloglog_java <- function(raw_java) {
    1.0 - exp(-expH * raw_java)
  }

  pres_cl <- raw_java_to_cloglog_java(pres_raw)

  rows_all <- presence_rows
  cols_all <- presence_cols
  raw_all <- pres_raw
  cl_all <- pres_cl
  set_all <- rep("train", length(presence_rows))

  if (!is.null(test_rows) && length(test_rows) > 0) {
    test_rows <- as.integer(test_rows)
    test_cols <- as.integer(test_cols)
    t_raw <- maxent_extract_predictions_raw(
      model,
      env_grids,
      feature_names,
      test_rows,
      test_cols
    )
    t_cl <- raw_java_to_cloglog_java(t_raw)
    rows_all <- c(rows_all, test_rows)
    cols_all <- c(cols_all, test_cols)
    raw_all <- c(raw_all, t_raw)
    cl_all <- c(cl_all, t_cl)
    set_all <- c(set_all, rep("test", length(test_rows)))
  }

  out <- data.frame(
    species = species,
    row = rows_all,
    col = cols_all,
    `set` = set_all,
    raw = raw_all,
    cloglog = cl_all,
    stringsAsFactors = FALSE,
    check.names = FALSE
  )

  csv_path <- file.path(output_dir, paste0(species, "_samplePredictions.csv"))
  utils::write.csv(out, csv_path, row.names = FALSE)
  invisible(csv_path)
}

#' Append a Row to maxentResults.csv
#'
#' Appends one row of species-level summary statistics to a
#' `maxentResults.csv` file, creating the file (with a header) if it does not
#' yet exist. Column names match the Java Maxent output for cross-tool
#' compatibility.
#'
#' @param results_file Character: path to the results CSV file.
#' @param species Character: species name.
#' @param n_training Integer: number of training presence points.
#' @param n_test Integer: number of test presence points (default `0L`).
#' @param training_gain Numeric: regularized training gain.
#' @param training_auc Numeric: training AUC.
#' @param test_gain Numeric or `NA`: regularized test gain.
#' @param test_auc Numeric or `NA`: test AUC.
#' @param entropy Numeric: model entropy.
#' @param contributions_df A `data.frame` with columns `name` and
#'   `contribution` (from [maxent_percent_contribution()]).
#' @param perm_imp_df A `data.frame` with columns `name` and
#'   `permutation_importance` (from [maxent_permutation_importance()]).
#' @return Invisibly returns `results_file`.
#' @export
#' @examples
#' tmp <- tempfile(fileext = ".csv")
#' contrib <- data.frame(name = c("bio1", "bio12"), contribution = c(70, 30))
#' perm_imp <- data.frame(name = c("bio1", "bio12"), permutation_importance = c(65, 35))
#' maxent_append_results_csv(
#'   tmp, species = "Sp1", n_training = 50L, training_gain = 1.23,
#'   training_auc = 0.95, entropy = 6.7,
#'   contributions_df = contrib, perm_imp_df = perm_imp
#' )
#' file.exists(tmp)
#' unlink(tmp)
maxent_append_results_csv <- function(results_file,
                                      species,
                                      n_training,
                                      n_test = 0L,
                                      training_gain,
                                      training_auc,
                                      test_gain = NA_real_,
                                      test_auc = NA_real_,
                                      entropy,
                                      contributions_df,
                                      perm_imp_df) {
  row <- data.frame(
    Species = as.character(species),
    `X..Training.samples` = as.integer(n_training),
    `X..Test.samples` = as.integer(n_test),
    `Regularized.training.gain` = as.numeric(training_gain),
    `Regularized.test.gain` = as.numeric(test_gain),
    `Training.AUC` = as.numeric(training_auc),
    `Test.AUC` = as.numeric(test_auc),
    Entropy = as.numeric(entropy),
    stringsAsFactors = FALSE,
    check.names = FALSE
  )

  if (!is.null(contributions_df) && is.data.frame(contributions_df)) {
    for (i in seq_len(nrow(contributions_df))) {
      nm <- paste0(contributions_df$name[i], " contribution")
      row[[nm]] <- as.numeric(contributions_df$contribution[i])
    }
  }

  if (!is.null(perm_imp_df) && is.data.frame(perm_imp_df)) {
    for (i in seq_len(nrow(perm_imp_df))) {
      nm <- paste0(perm_imp_df$name[i], " permutation importance")
      row[[nm]] <- as.numeric(perm_imp_df$permutation_importance[i])
    }
  }

  if (file.exists(results_file)) {
    existing <- utils::read.csv(
      results_file,
      stringsAsFactors = FALSE,
      check.names = FALSE
    )
    all_cols <- union(names(existing), names(row))
    for (col in setdiff(all_cols, names(existing))) existing[[col]] <- NA
    for (col in setdiff(all_cols, names(row))) row[[col]] <- NA
    combined <- rbind(existing[, all_cols], row[, all_cols])
    utils::write.csv(combined, results_file, row.names = FALSE)
  } else {
    utils::write.csv(row, results_file, row.names = FALSE)
  }

  invisible(results_file)
}
