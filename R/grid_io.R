#' Read an ESRI ASCII Grid (`.asc`) File (Low-Level)
#'
#' @param filename Path to the `.asc` file.
#' @return External-pointer `GridFloat` object.
#' @export
grid_read_asc <- function(filename) {
  path <- path.expand(as.character(filename)[1L])
  .tag_extptr(GridFloat$read_asc(path))
}

#' Write a Float Grid to an ESRI ASCII (`.asc`) File (Low-Level)
#'
#' @param grid_ptr External-pointer `GridFloat` object.
#' @param filename Output file path.
#' @param scientific Logical: use scientific notation (default `TRUE`).
#' @return Called for side effects; returns invisibly.
#' @export
grid_write_asc <- function(grid_ptr, filename, scientific = TRUE) {
  if (!inherits(grid_ptr, "maxentrust::GridFloat")) {
    stop("Expected GridFloat object.", call. = FALSE)
  }
  path <- path.expand(as.character(filename)[1L])
  grid_ptr$write_asc(path, as.logical(scientific)[1L])
  invisible(NULL)
}

#' Read a Grid from File (Auto-Detect Format via Native ASC or `terrio`)
#'
#' Supports ESRI ASCII (`.asc`) natively and single-band GeoTIFF (`.tif`),
#' Cloud Optimized GeoTIFF, BIL, and VRT via pure-Rust `terrio`.
#'
#' @param filename Path to the grid file.
#' @return External-pointer `GridFloat` object.
#' @export
grid_read_file <- function(filename) {
  path <- path.expand(as.character(filename)[1L])
  if (grepl("\\.asc$", path, ignore.case = TRUE)) {
    return(.tag_extptr(GridFloat$read_file(path)))
  }
  mr <- maxent_rast(path)
  inf <- mr$info()
  if (inf$nlyrs != 1L) {
    stop(sprintf(
      "grid_read_file expects a single-band raster, but '%s' has %d bands (use maxent_rast() for multi-band stacks).",
      path, inf$nlyrs
    ), call. = FALSE)
  }
  if (abs(inf$res[1L] - inf$res[2L]) > 1e-7 * max(inf$res)) {
    stop(sprintf(
      "Grid cells in '%s' must be square (got res = (%g, %g)).",
      path, inf$res[1L], inf$res[2L]
    ), call. = FALSE)
  }
  vals <- maxent_rast_values(mr)[, 1L]
  mat <- matrix(vals, nrow = inf$nrows, ncol = inf$ncols, byrow = TRUE)
  nd <- if (is.finite(inf$nodata)) inf$nodata else -9999.0
  grid_float_from_matrix(
    mat,
    xll = inf$xmin,
    yll = inf$ymin,
    cellsize = inf$res[1L],
    nodata = nd,
    name = maxent_layer_name(path)
  )
}

#' Get Grid Information for a `GridFloat` (Low-Level)
#'
#' @param grid_ptr External-pointer `GridFloat` object.
#' @return Named list with `nrows`, `ncols`, `xll`, `yll`, `cellsize`, `nodata`,
#'   `name`, and `count_data`.
#' @export
grid_float_info <- function(grid_ptr) {
  if (!inherits(grid_ptr, "maxentrust::GridFloat")) {
    stop("Expected GridFloat object.", call. = FALSE)
  }
  grid_ptr$info()
}

#' Extract Data from a `GridFloat` as an R Matrix (Low-Level)
#'
#' @param grid_ptr External-pointer `GridFloat` object.
#' @return Numeric matrix (`nrows x ncols`) with NODATA cells set to `NA`.
#' @export
grid_float_to_matrix <- function(grid_ptr) {
  if (!inherits(grid_ptr, "maxentrust::GridFloat")) {
    stop("Expected GridFloat object.", call. = FALSE)
  }
  grid_ptr$to_matrix_na()
}

#' Create a `GridFloat` from an R Matrix (Low-Level)
#'
#' @param mat Numeric matrix with grid data (`NA` becomes `nodata`).
#' @param xll X coordinate of lower-left corner.
#' @param yll Y coordinate of lower-left corner.
#' @param cellsize Cell size.
#' @param nodata NODATA sentinel value (default `-9999.0`).
#' @param name Grid name (default `""`).
#' @return External-pointer `GridFloat` object.
#' @export
grid_float_from_matrix <- function(mat,
                                   xll,
                                   yll,
                                   cellsize,
                                   nodata = -9999.0,
                                   name = "") {
  mat <- as.matrix(mat)
  nr <- nrow(mat)
  nc <- ncol(mat)
  storage.mode(mat) <- "double"
  obj <- GridFloat$from_matrix_col_major(
    mat,
    as.integer(nr),
    as.integer(nc),
    as.double(xll)[1L],
    as.double(yll)[1L],
    as.double(cellsize)[1L],
    as.double(nodata)[1L],
    as.character(name)[1L]
  )
  .tag_extptr(obj)
}

#' Open a CSV File for Streaming Reading (Low-Level)
#'
#' @param filename Path to the CSV file.
#' @param has_header Logical: first line contains column names (default `TRUE`).
#' @return External-pointer `CsvReader` object.
#' @export
csv_open <- function(filename, has_header = TRUE) {
  path <- path.expand(as.character(filename)[1L])
  .tag_extptr(CsvReader$open(path, as.logical(has_header)[1L]))
}

#' Get CSV Column Headers (Low-Level)
#'
#' @param reader_ptr External-pointer `CsvReader` object.
#' @return Character vector of header names.
#' @export
csv_headers <- function(reader_ptr) {
  if (!inherits(reader_ptr, "maxentrust::CsvReader")) {
    stop("Expected CsvReader object.", call. = FALSE)
  }
  reader_ptr$headers()
}

#' Read the Next CSV Record (Low-Level)
#'
#' @param reader_ptr External-pointer `CsvReader` object.
#' @return Character vector of field values, or `NULL` on EOF.
#' @export
csv_next_record <- function(reader_ptr) {
  if (!inherits(reader_ptr, "maxentrust::CsvReader")) {
    stop("Expected CsvReader object.", call. = FALSE)
  }
  reader_ptr$next_record()
}

#' Read an Entire Named Column as Doubles (Low-Level)
#'
#' Reads from the current file position to EOF.
#'
#' @param reader_ptr External-pointer `CsvReader` object.
#' @param field Column name.
#' @return Numeric vector.
#' @export
csv_read_double_column <- function(reader_ptr, field) {
  if (!inherits(reader_ptr, "maxentrust::CsvReader")) {
    stop("Expected CsvReader object.", call. = FALSE)
  }
  reader_ptr$read_double_column(as.character(field)[1L])
}

#' Close a `CsvReader` (Low-Level)
#'
#' @param reader_ptr External-pointer `CsvReader` object.
#' @return Called for side effects; returns invisibly.
#' @export
csv_close <- function(reader_ptr) {
  if (!inherits(reader_ptr, "maxentrust::CsvReader")) {
    stop("Expected CsvReader object.", call. = FALSE)
  }
  reader_ptr$close()
  invisible(NULL)
}

#' Open a CSV File for Streaming Writing (Low-Level)
#'
#' @param filename Path to the output CSV file.
#' @param append Logical: append to existing file (default `FALSE`).
#' @param precision Number of decimal places for doubles (default `4L`).
#' @return External-pointer `CsvWriter` object.
#' @export
csv_writer_open <- function(filename, append = FALSE, precision = 4L) {
  path <- path.expand(as.character(filename)[1L])
  .tag_extptr(CsvWriter$open(
    path,
    as.logical(append)[1L],
    as.integer(precision)[1L]
  ))
}

#' Write a String Value into the Current Row of a CSV (Low-Level)
#'
#' @param writer_ptr External-pointer `CsvWriter` object.
#' @param column Column name.
#' @param value Character value to write.
#' @return Called for side effects; returns invisibly.
#' @export
csv_writer_print <- function(writer_ptr, column, value) {
  if (!inherits(writer_ptr, "maxentrust::CsvWriter")) {
    stop("Expected CsvWriter object.", call. = FALSE)
  }
  writer_ptr$print_str(as.character(column)[1L], as.character(value)[1L])
  invisible(NULL)
}

#' Write a Numeric Value into the Current Row of a CSV (Low-Level)
#'
#' @param writer_ptr External-pointer `CsvWriter` object.
#' @param column Column name.
#' @param value Numeric value.
#' @return Called for side effects; returns invisibly.
#' @export
csv_writer_print_double <- function(writer_ptr, column, value) {
  if (!inherits(writer_ptr, "maxentrust::CsvWriter")) {
    stop("Expected CsvWriter object.", call. = FALSE)
  }
  writer_ptr$print_double(as.character(column)[1L], as.double(value)[1L])
  invisible(NULL)
}

#' Flush the Current CSV Row to Disk (Low-Level)
#'
#' @param writer_ptr External-pointer `CsvWriter` object.
#' @return Called for side effects; returns invisibly.
#' @export
csv_writer_println <- function(writer_ptr) {
  if (!inherits(writer_ptr, "maxentrust::CsvWriter")) {
    stop("Expected CsvWriter object.", call. = FALSE)
  }
  writer_ptr$println()
  invisible(NULL)
}

#' Close a `CsvWriter` (Low-Level)
#'
#' @param writer_ptr External-pointer `CsvWriter` object.
#' @return Called for side effects; returns invisibly.
#' @export
csv_writer_close <- function(writer_ptr) {
  if (!inherits(writer_ptr, "maxentrust::CsvWriter")) {
    stop("Expected CsvWriter object.", call. = FALSE)
  }
  writer_ptr$close()
  invisible(NULL)
}

#' Create a Layer Metadata Object (Low-Level)
#'
#' @param name Layer name.
#' @param type_str Type string: `"Continuous"`, `"Categorical"`, `"Bias"`,
#'   `"Mask"`, `"Probability"`, `"Cumulative"`, `"DebiasAvg"`, or `"Unknown"`.
#' @return External-pointer `Layer` object.
#' @export
create_layer <- function(name, type_str) {
  .tag_extptr(Layer$create(as.character(name)[1L], as.character(type_str)[1L]))
}

#' Get Layer Metadata (Low-Level)
#'
#' @param layer_ptr External-pointer `Layer` object.
#' @return Named list with `name` and `type`.
#' @export
get_layer_info <- function(layer_ptr) {
  if (!inherits(layer_ptr, "maxentrust::Layer")) {
    stop("Expected Layer object.", call. = FALSE)
  }
  layer_ptr$info()
}

#' Extract a Layer Name from a File Path (Low-Level)
#'
#' Strips directory and extension, e.g. `"/data/bio1.asc"` -> `"bio1"`.
#'
#' @param path File path.
#' @return Character scalar layer name.
#' @export
layer_name_from_path <- function(path) {
  rust_layer_name_from_path(as.character(path)[1L])
}

#' Read an ESRI ASCII Grid File
#'
#' Reads a `.asc` raster file into a `GridFloat` object.
#'
#' @param filename Character: path to the `.asc` file.
#' @return `GridFloat` object.
#' @export
maxent_read_asc <- function(filename) {
  grid_read_asc(as.character(filename))
}

#' Read a Grid File (Auto-Detect Format)
#'
#' Reads a raster grid file. Supports `.asc` (ESRI ASCII Grid) and single-band
#' GeoTIFF / COG / BIL / VRT via pure-Rust `terrio`.
#'
#' @param filename Character: path to the grid file.
#' @return `GridFloat` object.
#' @export
maxent_read_grid <- function(filename) {
  grid_read_file(as.character(filename))
}

#' Write a Grid to ESRI ASCII Format
#'
#' Writes a `GridFloat` to a `.asc` file.
#'
#' @param grid A `GridFloat` object.
#' @param filename Character: output file path.
#' @param scientific Logical: use scientific notation for floating-point values
#'   (default `TRUE`).
#' @return Invisibly returns the output file path.
#' @export
maxent_write_asc <- function(grid, filename, scientific = TRUE) {
  grid_write_asc(grid, as.character(filename), as.logical(scientific))
  invisible(filename)
}

#' Get Grid Information
#'
#' Returns metadata about a `GridFloat` object.
#'
#' @param grid A `GridFloat` object.
#' @return Named list with `nrows`, `ncols`, `xll`, `yll`, `cellsize`, `nodata`,
#'   `name`, and `count_data`.
#' @export
maxent_grid_info <- function(grid) {
  grid_float_info(grid)
}

#' Convert Grid to R Matrix
#'
#' Extracts the data from a `GridFloat` as an R numeric matrix. NODATA cells are
#' converted to `NA`.
#'
#' @param grid A `GridFloat` object.
#' @return Numeric matrix (`nrows x ncols`).
#' @export
maxent_grid_to_matrix <- function(grid) {
  grid_float_to_matrix(grid)
}

#' Create a Grid from an R Matrix
#'
#' Builds a `GridFloat` from a numeric matrix and spatial parameters. `NA`
#' values in the matrix are stored as the `nodata` value.
#'
#' @param mat Numeric matrix.
#' @param xll X coordinate of lower-left corner.
#' @param yll Y coordinate of lower-left corner.
#' @param cellsize Cell size.
#' @param nodata NODATA sentinel value (default `-9999`).
#' @param name Grid name (default `""`).
#' @return `GridFloat` object.
#' @export
maxent_grid_from_matrix <- function(mat,
                                    xll,
                                    yll,
                                    cellsize,
                                    nodata = -9999,
                                    name = "") {
  grid_float_from_matrix(
    as.matrix(mat),
    as.double(xll),
    as.double(yll),
    as.double(cellsize),
    as.double(nodata),
    as.character(name)
  )
}

#' Convert a `terra::SpatRaster` or `MaxentRaster` to a `GridFloat`
#'
#' Converts a single-layer `terra::SpatRaster` or pure-Rust `MaxentRaster` into
#' a `GridFloat` object. The raster must have exactly one layer and square cells
#' (equal x and y resolution).
#'
#' @param r A single-layer `terra::SpatRaster` or `MaxentRaster` object.
#' @param name Character: grid name (default: layer name from the raster).
#' @return `GridFloat` object.
#' @export
maxent_grid_from_terra <- function(r, name = NULL) {
  if (inherits(r, "MaxentRaster") || inherits(r, "terrio_rast")) {
    r <- maxent_rast(r)
    inf <- maxent_rast_info(r)
    if (inf$nlyrs != 1L) {
      stop("'r' must have exactly one layer; got ", inf$nlyrs)
    }
    if (abs(inf$res[1L] - inf$res[2L]) > 1e-10 * max(inf$res)) {
      stop("Grid cells must be square (equal x and y resolution)")
    }
    if (is.null(name)) {
      name <- inf$names[1L]
    }
    vals <- maxent_rast_values(r)[, 1L]
    mat <- matrix(vals, nrow = inf$nrows, ncol = inf$ncols, byrow = TRUE)
    return(maxent_grid_from_matrix(
      mat,
      xll = inf$xmin,
      yll = inf$ymin,
      cellsize = inf$res[1L],
      nodata = -9999,
      name = name
    ))
  }

  if (!inherits(r, "SpatRaster")) {
    stop("'r' must be a terra::SpatRaster or MaxentRaster object")
  }
  if (!requireNamespace("terra", quietly = TRUE)) {
    stop("Package 'terra' is required. Install it with install.packages('terra').")
  }
  if (terra::nlyr(r) != 1L) {
    stop("'r' must have exactly one layer; got ", terra::nlyr(r))
  }

  res_xy <- terra::res(r)
  if (abs(res_xy[1L] - res_xy[2L]) > 1e-10 * max(res_xy)) {
    stop("Grid cells must be square (equal x and y resolution)")
  }
  cellsize <- res_xy[1L]

  e <- terra::ext(r)
  xll <- as.numeric(e[1L])
  yll <- as.numeric(e[3L])

  if (is.null(name)) {
    name <- names(r)[1L]
  }

  mat <- terra::as.matrix(r, wide = TRUE)
  maxent_grid_from_matrix(
    mat,
    xll = xll,
    yll = yll,
    cellsize = cellsize,
    nodata = -9999,
    name = name
  )
}

#' Convert a `GridFloat` (or `MaxentRaster`) to a `terra::SpatRaster`
#'
#' Creates a `terra::SpatRaster` from a `GridFloat` or `MaxentRaster` object.
#'
#' @param grid A `GridFloat` or single-layer `MaxentRaster` object.
#' @param crs Character: coordinate reference system string (default
#'   `"EPSG:4326"`).
#' @return A single-layer `terra::SpatRaster`.
#' @export
maxent_grid_to_terra <- function(grid, crs = "EPSG:4326") {
  if (!requireNamespace("terra", quietly = TRUE)) {
    stop("Package 'terra' is required. Install it with install.packages('terra').")
  }

  if (inherits(grid, "MaxentRaster")) {
    grid <- maxent_grid_from_terra(grid)
  }

  info <- maxent_grid_info(grid)
  mat <- maxent_grid_to_matrix(grid)

  xmin <- info$xll
  xmax <- info$xll + info$ncols * info$cellsize
  ymin <- info$yll
  ymax <- info$yll + info$nrows * info$cellsize

  r <- terra::rast(
    nrows = info$nrows,
    ncols = info$ncols,
    xmin = xmin,
    xmax = xmax,
    ymin = ymin,
    ymax = ymax,
    crs = crs
  )
  names(r) <- info$name
  terra::values(r) <- as.vector(t(mat))
  r
}

#' Open a CSV File for Reading
#'
#' Opens a CSV file and reads column headers.
#'
#' @param filename Character: path to the CSV file.
#' @param has_header Logical: first line is header (default `TRUE`).
#' @return `CsvReader` object.
#' @export
maxent_csv_open <- function(filename, has_header = TRUE) {
  csv_open(as.character(filename), as.logical(has_header))
}

#' Get CSV Column Headers
#'
#' @param reader A `CsvReader` object.
#' @return Character vector of column names.
#' @export
maxent_csv_headers <- function(reader) {
  csv_headers(reader)
}

#' Read the Next CSV Record
#'
#' @param reader A `CsvReader` object.
#' @return Character vector of field values, or `NULL` on EOF.
#' @export
maxent_csv_next <- function(reader) {
  csv_next_record(reader)
}

#' Read an Entire Column as Doubles
#'
#' Reads from the current file position to EOF.
#'
#' @param reader A `CsvReader` object.
#' @param field Character: column name.
#' @return Numeric vector.
#' @export
maxent_csv_read_column <- function(reader, field) {
  csv_read_double_column(reader, as.character(field))
}

#' Close a CSV Reader
#'
#' @param reader A `CsvReader` object.
#' @return Invisibly returns `NULL`.
#' @export
maxent_csv_close <- function(reader) {
  csv_close(reader)
  invisible(NULL)
}

#' Create a Layer Metadata Object
#'
#' @param name Character: layer name.
#' @param type Character: layer type (`"Continuous"`, `"Categorical"`, `"Bias"`,
#'   `"Mask"`, `"Probability"`, `"Cumulative"`, `"DebiasAvg"`, or `"Unknown"`).
#' @return `Layer` object.
#' @export
maxent_layer <- function(name, type = "Continuous") {
  create_layer(as.character(name), as.character(type))
}

#' Get Layer Metadata
#'
#' @param layer A `Layer` object.
#' @return Named list with `name` and `type`.
#' @export
maxent_layer_info <- function(layer) {
  get_layer_info(layer)
}

#' Extract Layer Name from a File Path
#'
#' Strips directory prefix and extension.
#'
#' @param path Character: file path.
#' @return Character scalar layer name.
#' @export
maxent_layer_name <- function(path) {
  layer_name_from_path(as.character(path))
}

#' Open a CSV File for Writing
#'
#' @param filename Character: output file path.
#' @param append Logical: append to an existing file (default `FALSE`).
#' @param precision Integer: number of decimal places for numeric values
#'   (default `4L`).
#' @return `CsvWriter` object.
#' @export
maxent_csv_write_open <- function(filename, append = FALSE, precision = 4L) {
  csv_writer_open(
    as.character(filename),
    as.logical(append),
    as.integer(precision)
  )
}

#' Write a String Value to the Current CSV Row
#'
#' @param writer A `CsvWriter` object.
#' @param column Character: column name.
#' @param value Character: value to write.
#' @return Invisibly returns `writer`.
#' @export
maxent_csv_write <- function(writer, column, value) {
  csv_writer_print(writer, as.character(column), as.character(value))
  invisible(writer)
}

#' Write a Numeric Value to the Current CSV Row
#'
#' @param writer A `CsvWriter` object.
#' @param column Character: column name.
#' @param value Numeric: value to write.
#' @return Invisibly returns `writer`.
#' @export
maxent_csv_write_num <- function(writer, column, value) {
  csv_writer_print_double(writer, as.character(column), as.double(value))
  invisible(writer)
}

#' Flush the Current Row to the CSV File
#'
#' @param writer A `CsvWriter` object.
#' @return Invisibly returns `writer`.
#' @export
maxent_csv_write_row <- function(writer) {
  csv_writer_println(writer)
  invisible(writer)
}

#' Close a CSV Writer
#'
#' @param writer A `CsvWriter` object.
#' @return Invisibly returns `NULL`.
#' @export
maxent_csv_write_close <- function(writer) {
  csv_writer_close(writer)
  invisible(NULL)
}
