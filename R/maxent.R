# Tag a savvy wrapper object so `inherits(x, "externalptr")` holds for 1:1 parity.
.tag_extptr <- function(obj, extra_class = NULL) {
  class(obj) <- unique(c(extra_class, class(obj), "externalptr"))
  obj
}

#' Create a GridDimension Object
#'
#' Creates a grid dimension specifying the spatial extent and resolution.
#'
#' @param nrows Number of rows.
#' @param ncols Number of columns.
#' @param xll X coordinate of lower-left corner.
#' @param yll Y coordinate of lower-left corner.
#' @param cellsize Cell size (assumed square cells).
#' @return External-pointer `GridDimension` object.
#' @export
create_grid_dimension <- function(nrows, ncols, xll, yll, cellsize) {
  obj <- GridDimension$create(
    as.integer(nrows)[1L],
    as.integer(ncols)[1L],
    as.double(xll)[1L],
    as.double(yll)[1L],
    as.double(cellsize)[1L]
  )
  .tag_extptr(obj)
}

#' Get Grid Dimension Properties
#'
#' @param dim_ptr External-pointer `GridDimension` object.
#' @return Named list with `nrows`, `ncols`, `xll`, `yll`, `cellsize`, and `size`.
#' @export
get_grid_dimension_info <- function(dim_ptr) {
  if (!inherits(dim_ptr, "maxentrust::GridDimension")) {
    stop("Expected GridDimension object.", call. = FALSE)
  }
  dim_ptr$info()
}

#' Convert Geographic Coordinates to Row and Column Indices
#'
#' @param dim_ptr External-pointer `GridDimension` object.
#' @param lon Longitude coordinate.
#' @param lat Latitude coordinate.
#' @return Integer vector `c(row, col)` (0-based).
#' @export
coords_to_rowcol <- function(dim_ptr, lon, lat) {
  if (!inherits(dim_ptr, "maxentrust::GridDimension")) {
    stop("Expected GridDimension object.", call. = FALSE)
  }
  dim_ptr$coords_to_rowcol(as.double(lon)[1L], as.double(lat)[1L])
}

#' Create a Sample Object
#'
#' Creates a species occurrence sample point.
#'
#' @param point Point identifier.
#' @param row Zero-based row index in grid.
#' @param col Zero-based column index in grid.
#' @param lat Latitude coordinate.
#' @param lon Longitude coordinate.
#' @param name Sample name or identifier.
#' @return External-pointer `Sample` object of S3 class `"maxent_sample"`.
#' @export
create_sample <- function(point, row, col, lat, lon, name) {
  obj <- Sample$create(
    as.integer(point)[1L],
    as.integer(row)[1L],
    as.integer(col)[1L],
    as.double(lat)[1L],
    as.double(lon)[1L],
    as.character(name)[1L]
  )
  .tag_extptr(obj, "maxent_sample")
}

#' Get Sample Properties
#'
#' @param sample_ptr External-pointer `Sample` object.
#' @return Named list with `point`, `row`, `col`, `lat`, `lon`, and `name`.
#' @export
get_sample_info <- function(sample_ptr) {
  if (!inherits(sample_ptr, "maxentrust::Sample")) {
    stop("Expected Sample object.", call. = FALSE)
  }
  sample_ptr$info()
}

#' Set Feature Value on a Sample
#'
#' @param sample_ptr External-pointer `Sample` object.
#' @param feature_name Character feature name.
#' @param value Numeric feature value.
#' @return Called for side effects; returns invisibly.
#' @export
sample_set_feature <- function(sample_ptr, feature_name, value) {
  if (!inherits(sample_ptr, "maxentrust::Sample")) {
    stop("Expected Sample object.", call. = FALSE)
  }
  sample_ptr$set_feature(as.character(feature_name)[1L], as.double(value)[1L])
  invisible(NULL)
}

#' Get Feature Value from a Sample
#'
#' @param sample_ptr External-pointer `Sample` object.
#' @param feature_name Character feature name.
#' @param default_val Numeric default value if feature is not found (default `0.0`).
#' @return Numeric feature value.
#' @export
sample_get_feature <- function(sample_ptr, feature_name, default_val = 0.0) {
  if (!inherits(sample_ptr, "maxentrust::Sample")) {
    stop("Expected Sample object.", call. = FALSE)
  }
  sample_ptr$get_feature(
    as.character(feature_name)[1L],
    as.double(default_val)[1L]
  )
}

#' Create a Float Grid Object
#'
#' Creates a raster grid for environmental variables.
#'
#' @param dim_ptr External-pointer `GridDimension` object.
#' @param name Grid layer name.
#' @param nodata_value Numeric value representing missing data (default `-9999.0`).
#' @return External-pointer `GridFloat` object.
#' @export
create_grid_float <- function(dim_ptr, name, nodata_value = -9999.0) {
  obj <- GridFloat$create(
    dim_ptr,
    as.character(name)[1L],
    as.double(nodata_value)[1L]
  )
  .tag_extptr(obj)
}

#' Get Grid Value
#'
#' @param grid_ptr External-pointer `GridFloat` object.
#' @param row Zero-based row index.
#' @param col Zero-based column index.
#' @return Numeric grid value.
#' @export
grid_get_value <- function(grid_ptr, row, col) {
  if (!inherits(grid_ptr, "maxentrust::GridFloat")) {
    stop("Expected GridFloat object.", call. = FALSE)
  }
  grid_ptr$get_value(as.integer(row)[1L], as.integer(col)[1L])
}

#' Set Grid Value
#'
#' @param grid_ptr External-pointer `GridFloat` object.
#' @param row Zero-based row index.
#' @param col Zero-based column index.
#' @param value Numeric value to set.
#' @return Called for side effects; returns invisibly.
#' @export
grid_set_value <- function(grid_ptr, row, col, value) {
  if (!inherits(grid_ptr, "maxentrust::GridFloat")) {
    stop("Expected GridFloat object.", call. = FALSE)
  }
  grid_ptr$set_value(
    as.integer(row)[1L],
    as.integer(col)[1L],
    as.double(value)[1L]
  )
  invisible(NULL)
}

#' Check if Grid Cell Has Valid Data
#'
#' @param grid_ptr External-pointer `GridFloat` object.
#' @param row Zero-based row index.
#' @param col Zero-based column index.
#' @return Logical `TRUE` if cell has valid data, `FALSE` otherwise.
#' @export
grid_has_data <- function(grid_ptr, row, col) {
  if (!inherits(grid_ptr, "maxentrust::GridFloat")) {
    stop("Expected GridFloat object.", call. = FALSE)
  }
  grid_ptr$has_data(as.integer(row)[1L], as.integer(col)[1L])
}

#' Get Grid as Raw Numeric Matrix
#'
#' @param grid_ptr External-pointer `GridFloat` object.
#' @return Numeric matrix of grid values (preserving raw `nodata` sentinel).
#' @export
grid_to_matrix <- function(grid_ptr) {
  if (!inherits(grid_ptr, "maxentrust::GridFloat")) {
    stop("Expected GridFloat object.", call. = FALSE)
  }
  grid_ptr$to_matrix_raw()
}

#' Extract Multiple Values from a Grid at Given Row/Col Indices (Batch)
#'
#' @param grid_ptr External-pointer `GridFloat` object.
#' @param rows Integer vector of 0-based row indices.
#' @param cols Integer vector of 0-based column indices.
#' @return Numeric vector of extracted values (`NA` for NODATA cells).
#' @export
grid_get_values_batch <- function(grid_ptr, rows, cols) {
  if (!inherits(grid_ptr, "maxentrust::GridFloat")) {
    stop("Expected GridFloat object.", call. = FALSE)
  }
  grid_ptr$get_values_batch(as.integer(rows), as.integer(cols))
}

#' Set Grid Values In-Place from a Matrix
#'
#' @param grid_ptr External-pointer `GridFloat` object.
#' @param mat Numeric matrix of values matching the grid dimensions.
#' @return Called for side effects; returns invisibly.
#' @export
grid_from_matrix <- function(grid_ptr, mat) {
  if (!inherits(grid_ptr, "maxentrust::GridFloat")) {
    stop("Expected GridFloat object.", call. = FALSE)
  }
  mat <- as.matrix(mat)
  nr <- nrow(mat)
  nc <- ncol(mat)
  storage.mode(mat) <- "double"
  grid_ptr$set_from_matrix_col_major(mat, as.integer(nr), as.integer(nc))
  invisible(NULL)
}

#' Create a MaxEnt Sample Object
#'
#' Creates a sample point representing a species occurrence location.
#'
#' @param lon Longitude coordinate.
#' @param lat Latitude coordinate.
#' @param name Sample identifier or name.
#' @param dim Optional `GridDimension` object to calculate 0-based row/col indices.
#' @return External-pointer `Sample` object of S3 class `"maxent_sample"`.
#' @export
maxent_sample <- function(lon, lat, name = "", dim = NULL) {
  if (is.null(dim)) {
    create_sample(0L, 0L, 0L, lat, lon, name)
  } else {
    rc <- coords_to_rowcol(dim, lon, lat)
    create_sample(0L, rc[1L], rc[2L], lat, lon, name)
  }
}

#' Create a Grid Dimension Object
#'
#' Defines the spatial extent and resolution of a raster grid.
#'
#' @param nrows Number of rows.
#' @param ncols Number of columns.
#' @param xll X coordinate of lower-left corner.
#' @param yll Y coordinate of lower-left corner.
#' @param cellsize Cell size (square cells).
#' @return `GridDimension` object.
#' @export
maxent_dimension <- function(nrows, ncols, xll, yll, cellsize) {
  create_grid_dimension(nrows, ncols, xll, yll, cellsize)
}

#' Create a Grid Object
#'
#' Creates a raster grid for storing environmental variable data.
#'
#' @param dim `GridDimension` object defining spatial extent.
#' @param name Grid layer name.
#' @param nodata_value Value representing missing data (default `-9999`).
#' @return `GridFloat` object.
#' @export
maxent_grid <- function(dim, name = "", nodata_value = -9999) {
  create_grid_float(dim, name, nodata_value)
}

#' Get Grid Information (Internal Legacy Helper)
#'
#' @param grid Grid object.
#' @return List with grid properties.
#' @keywords internal
grid_info <- function(grid) {
  tryCatch({
    list(
      name = "grid",
      rows = attr(grid, "rows"),
      cols = attr(grid, "cols")
    )
  }, error = function(e) {
    list(error = "Could not retrieve grid info")
  })
}

#' Convert Grid to Raster Matrix (Internal Helper)
#'
#' @param grid Grid object.
#' @return Numeric matrix.
#' @keywords internal
as_matrix <- function(grid) {
  grid_to_matrix(grid)
}

#' Set Grid from Matrix (Internal Helper)
#'
#' @param grid Grid object.
#' @param mat Numeric matrix of values.
#' @return Invisibly returns `grid`.
#' @keywords internal
set_grid_matrix <- function(grid, mat) {
  grid_from_matrix(grid, mat)
  invisible(grid)
}

#' Print Sample Information
#'
#' @param x A `maxent_sample` object.
#' @param ... Additional arguments (ignored).
#' @return Invisibly returns `x`.
#' @export
print.maxent_sample <- function(x, ...) {
  info <- get_sample_info(x)
  cat("MaxEnt Sample\n")
  cat(sprintf("  Name: %s\n", info$name))
  cat(sprintf("  Location: (%.4f, %.4f)\n", info$lon, info$lat))
  cat(sprintf("  Grid indices: [%d, %d]\n", info$row, info$col))
  invisible(x)
}

#' Read Species Occurrence Data
#'
#' Reads species presence records from a CSV file or an R `data.frame` and
#' converts them to 0-based row/column and flat indices suitable for MaxEnt
#' feature spaces.
#'
#' @param file_or_df Either a character path to a CSV file, or a `data.frame`.
#' @param dim A `GridDimension` object (from [maxent_dimension()]) defining the
#'   study area grid.
#' @param lon_col Character: name of the longitude column (default `"longitude"`).
#' @param lat_col Character: name of the latitude column (default `"latitude"`).
#' @param name_col Character or `NULL`: column for sample names. If `NULL`
#'   (default), sequential names `"occ_1"`, `"occ_2"`, ... are generated.
#' @return Named list with `samples`, `rows` (0-based), `cols` (0-based), and
#'   `indices` (0-based flat indices `row * ncols + col`).
#' @export
maxent_read_occurrences <- function(file_or_df,
                                    dim,
                                    lon_col = "longitude",
                                    lat_col = "latitude",
                                    name_col = NULL) {
  if (is.character(file_or_df) && length(file_or_df) == 1L) {
    df <- utils::read.csv(file_or_df, stringsAsFactors = FALSE)
  } else if (is.data.frame(file_or_df)) {
    df <- file_or_df
  } else {
    stop("'file_or_df' must be a file path (character) or a data.frame")
  }

  if (!lon_col %in% names(df)) {
    stop("Column '", lon_col, "' not found in data")
  }
  if (!lat_col %in% names(df)) {
    stop("Column '", lat_col, "' not found in data")
  }

  lons <- as.numeric(df[[lon_col]])
  lats <- as.numeric(df[[lat_col]])

  valid <- !is.na(lons) & !is.na(lats)
  lons <- lons[valid]
  lats <- lats[valid]

  if (length(lons) == 0L) {
    stop("No valid occurrence records after removing NA coordinates")
  }

  if (!is.null(name_col) && name_col %in% names(df)) {
    sample_names <- as.character(df[[name_col]][valid])
  } else {
    sample_names <- paste0("occ_", seq_along(lons))
  }

  dim_info <- get_grid_dimension_info(dim)
  ncols <- dim_info$ncols

  samples <- vector("list", length(lons))
  rows_vec <- integer(length(lons))
  cols_vec <- integer(length(lons))
  indices <- integer(length(lons))

  for (i in seq_along(lons)) {
    rc <- coords_to_rowcol(dim, lons[i], lats[i])
    rows_vec[i] <- rc[1L]
    cols_vec[i] <- rc[2L]
    indices[i] <- rc[1L] * ncols + rc[2L]
    samples[[i]] <- create_sample(
      0L,
      rc[1L],
      rc[2L],
      lats[i],
      lons[i],
      sample_names[i]
    )
  }

  list(
    samples = samples,
    rows = rows_vec,
    cols = cols_vec,
    indices = indices
  )
}

#' Generate Background Sample Indices
#'
#' Randomly selects valid (non-NODATA) cells from a reference grid for use as
#' background points in MaxEnt modeling. When `seed` is supplied, sampling uses
#' a deterministic Rust PRNG so the caller's `.Random.seed` is left untouched.
#'
#' @param grid A `GridFloat` object used as a reference environmental layer.
#' @param n Integer: number of background points to sample (default `10000L`).
#' @param seed Integer or `NULL`: random seed for reproducibility. If `NULL`
#'   (default), uses the active RNG stream without resetting the seed.
#' @return Named list with `rows` (0-based), `cols` (0-based), and `indices`
#'   (0-based flat indices `row * ncols + col`).
#' @export
maxent_background_indices <- function(grid, n = 10000L, seed = NULL) {
  info <- maxent_grid_info(grid)
  ncols <- info$ncols

  mat <- maxent_grid_to_matrix(grid)
  valid_cells <- which(!is.na(mat), arr.ind = TRUE)
  if (nrow(valid_cells) == 0L) {
    stop("No valid (non-NODATA) cells in the grid")
  }

  n <- min(as.integer(n)[1L], nrow(valid_cells))

  chosen <- if (is.null(seed)) {
    sample.int(nrow(valid_cells), size = n)
  } else {
    ffi_seeded_sample_int(
      as.integer(nrow(valid_cells)),
      as.integer(n),
      FALSE,
      as.integer(seed)[1L]
    )
  }

  rows_0 <- as.integer(valid_cells[chosen, 1L] - 1L)
  cols_0 <- as.integer(valid_cells[chosen, 2L] - 1L)
  flat <- rows_0 * ncols + cols_0

  list(
    rows = rows_0,
    cols = cols_0,
    indices = flat
  )
}
