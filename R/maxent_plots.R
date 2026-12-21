# Internal helper: open a PNG device, temporarily apply `mar` via `graphics::par()`,
# restore `par()` and close the PNG device cleanly via `on.exit()` without ever
# leaking a device or opening `Rplots.pdf`.
.with_png_device <- function(filename, width, height, mar, draw_fn) {
  has_png_dev <- isTRUE(capabilities("png")) || isTRUE(capabilities("cairo"))
  if (!has_png_dev) {
    warning(
      "PNG graphics device is unavailable; skipping plot '",
      basename(filename),
      "'.",
      call. = FALSE
    )
    return(invisible(NULL))
  }
  prev_dev <- grDevices::dev.cur()
  old_par <- NULL
  grDevices::png(
    filename,
    width = as.integer(width),
    height = as.integer(height)
  )
  png_dev <- grDevices::dev.cur()
  on.exit({
    cur_devs <- grDevices::dev.list()
    if (!is.null(cur_devs) && png_dev %in% cur_devs) {
      grDevices::dev.set(png_dev)
      if (!is.null(old_par)) {
        graphics::par(old_par)
      }
      grDevices::dev.off(png_dev)
    }
    cur_devs <- grDevices::dev.list()
    if (prev_dev > 1L && !is.null(cur_devs) && prev_dev %in% cur_devs) {
      grDevices::dev.set(prev_dev)
    }
  }, add = TRUE)
  old_par <- graphics::par(mar = mar)
  draw_fn()
}

#' Write Response Curve PNGs for All Variables
#'
#' Generates response curve plots for each environmental variable and saves
#' them as PNG files, replicating `density/ResponsePlot.java::makeplot()`.
#' A full-size PNG and an optional thumbnail are written for every variable.
#'
#' @param model External pointer to a trained `FeaturedSpace` object.
#' @param env_grids List of external pointers to `GridFloat` objects (or a
#'   `MaxentRaster`).
#' @param feature_names Character vector of environmental variable names (one
#'   entry per element/layer of `env_grids`).
#' @param output_dir Character: directory under which a `plots/` sub-directory
#'   will be created.
#' @param species Character: species name (used in file names).
#' @param var_indices Integer vector of 0-based variable indices to plot.
#'   Defaults to all variables.
#' @param n_steps Integer: number of steps in each curve (default `100L`).
#' @param thumbnail Logical: also write a 210 x 140 pixel thumbnail PNG
#'   (default `TRUE`).
#' @param write_dat Logical: also write a tab-delimited `.dat` file of the
#'   curve data (default `FALSE`).
#' @return Invisibly returns a named list of file paths written.
#' @export
#' @examples
#' g1 <- maxent_grid_from_matrix(matrix(1:9, 3, 3), 0, 0, 1, name = "bio1")
#' g2 <- maxent_grid_from_matrix(matrix(9:1, 3, 3), 0, 0, 1, name = "bio12")
#' feats <- maxent_generate_features(list(bio1 = 1:9, bio12 = 9:1), "linear")
#' fs <- maxent_featured_space(9L, c(6L, 7L, 8L), feats)
#' maxent_fit(fs, max_iter = 20L)
#' out_dir <- tempfile("mx_rc_")
#' paths <- maxent_plot_response_curves(
#'   fs, list(g1, g2), c("bio1", "bio12"),
#'   output_dir = out_dir, species = "Sp1", n_steps = 10L
#' )
#' unlink(out_dir, recursive = TRUE)
maxent_plot_response_curves <- function(model,
                                        env_grids,
                                        feature_names,
                                        output_dir,
                                        species,
                                        var_indices = NULL,
                                        n_steps = 100L,
                                        thumbnail = TRUE,
                                        write_dat = FALSE) {
  feature_names <- as.character(feature_names)
  n_vars <- length(feature_names)

  if (is.null(var_indices)) {
    var_indices <- seq_len(n_vars) - 1L
  }
  var_indices <- as.integer(var_indices)

  plots_dir <- file.path(output_dir, "plots")
  if (!dir.exists(plots_dir)) {
    dir.create(plots_dir, recursive = TRUE)
  }

  file_list <- list()

  for (vi in var_indices) {
    var_name <- feature_names[vi + 1L]
    curve <- maxent_response_curve(
      model,
      env_grids,
      feature_names,
      var_index = vi,
      n_steps = as.integer(n_steps)
    )

    # Full-size plot
    full_path <- file.path(plots_dir, paste0(species, "_", var_name, ".png"))
    .with_png_device(full_path, width = 600L, height = 400L, mar = c(4, 4, 2, 1), function() {
      graphics::plot(
        curve$value,
        curve$prediction,
        type = "l",
        lwd = 2L,
        col = "#1B7837",
        xlab = var_name,
        ylab = "Cloglog prediction",
        main = paste("Response curve:", var_name),
        ylim = c(0, 1)
      )
    })
    file_list[[paste0(var_name, "_full")]] <- full_path

    # Thumbnail
    if (thumbnail) {
      thumb_path <- file.path(plots_dir, paste0(species, "_", var_name, "_thumb.png"))
      .with_png_device(thumb_path, width = 210L, height = 140L, mar = c(2, 2, 1, 0.5), function() {
        graphics::plot(
          curve$value,
          curve$prediction,
          type = "l",
          lwd = 1L,
          col = "#1B7837",
          xlab = "",
          ylab = "",
          main = var_name,
          cex.main = 0.75,
          ylim = c(0, 1)
        )
      })
      file_list[[paste0(var_name, "_thumb")]] <- thumb_path
    }

    # Optional .dat file
    if (write_dat) {
      dat_path <- file.path(plots_dir, paste0(species, "_", var_name, ".dat"))
      utils::write.table(
        curve,
        dat_path,
        sep = "\t",
        row.names = FALSE,
        quote = FALSE
      )
      file_list[[paste0(var_name, "_dat")]] <- dat_path
    }
  }

  invisible(file_list)
}

#' Write a Variable Importance Bar Chart PNG
#'
#' Creates a horizontal bar chart comparing percent contribution and
#' permutation importance for each environmental variable, replicating
#' `density/Runner.java::makeJackknifePlots()`.
#'
#' @param contributions_df A `data.frame` with columns `name` and
#'   `contribution` (from [maxent_percent_contribution()]).
#' @param perm_imp_df A `data.frame` with columns `name` and
#'   `permutation_importance` (from [maxent_permutation_importance()]).
#' @param species Character: species name (used in the filename).
#' @param output_dir Character: directory under which a `plots/` sub-directory
#'   will be created.
#' @return Invisibly returns the path to the PNG file.
#' @export
#' @examples
#' contrib <- data.frame(name = c("bio1", "bio12"), contribution = c(70, 30))
#' perm_imp <- data.frame(name = c("bio1", "bio12"), permutation_importance = c(65, 35))
#' out_dir <- tempfile("mx_vi_")
#' p <- maxent_plot_variable_importance(contrib, perm_imp, species = "Sp1", output_dir = out_dir)
#' file.exists(p)
#' unlink(out_dir, recursive = TRUE)
maxent_plot_variable_importance <- function(contributions_df,
                                            perm_imp_df,
                                            species,
                                            output_dir) {
  plots_dir <- file.path(output_dir, "plots")
  if (!dir.exists(plots_dir)) {
    dir.create(plots_dir, recursive = TRUE)
  }

  merged <- merge(contributions_df, perm_imp_df, by = "name", all = TRUE)
  merged[is.na(merged)] <- 0
  merged <- merged[order(merged$contribution, decreasing = FALSE), ]

  n_vars <- nrow(merged)
  png_path <- file.path(plots_dir, paste0(species, "_varimp.png"))

  fig_height <- max(300L, 60L * n_vars + 100L)
  left_mar <- max(4, max(nchar(merged$name)) * 0.55)
  bar_mat <- rbind(
    merged$contribution,
    merged$permutation_importance
  )
  colnames(bar_mat) <- merged$name

  .with_png_device(
    png_path,
    width = 600L,
    height = fig_height,
    mar = c(4, left_mar, 3, 1),
    function() {
      graphics::barplot(
        bar_mat,
        beside = TRUE,
        horiz = TRUE,
        las = 1,
        col = c("#2166AC", "#D6604D"),
        border = NA,
        xlab = "Percent (%)",
        main = paste("Variable importance:", species),
        xlim = c(0, 100),
        names.arg = merged$name,
        legend.text = c(
          "Percent contribution",
          "Permutation importance"
        ),
        args.legend = list(
          x = "bottomright",
          bty = "n",
          cex = 0.8
        )
      )
    }
  )

  invisible(png_path)
}
