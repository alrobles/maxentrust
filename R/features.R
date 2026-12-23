# ============================================================================
# Low-level feature constructors & accessors (1:1 maxentcpp parity)
# ============================================================================

#' Create a LinearFeature Object
#'
#' Creates a linear (normalized) feature:
#' `eval(i) = (values[i] - min_val) / (max_val - min_val)`.
#' Returns `0` when `min_val == max_val`.
#'
#' @param values Numeric vector of environmental variable values.
#' @param name Character string: feature name/identifier.
#' @param min_val Minimum value for normalization.
#' @param max_val Maximum value for normalization.
#' @return External pointer to a `MaxentFeature` Rust object.
#' @export
create_linear_feature <- function(values, name, min_val, max_val) {
  ffi_create_linear_feature(
    as.double(values),
    as.character(name)[1L],
    as.double(min_val)[1L],
    as.double(max_val)[1L]
  )
}

#' Create a QuadraticFeature Object
#'
#' Creates a quadratic feature: `eval(i) = linear_val^2` where
#' `linear_val = (values[i] - min_val) / (max_val - min_val)`.
#'
#' @param values Numeric vector of environmental variable values.
#' @param name Character string: feature name/identifier.
#' @param min_val Minimum value for normalization.
#' @param max_val Maximum value for normalization.
#' @return External pointer to a `MaxentFeature` Rust object.
#' @export
create_quadratic_feature <- function(values, name, min_val, max_val) {
  ffi_create_quadratic_feature(
    as.double(values),
    as.character(name)[1L],
    as.double(min_val)[1L],
    as.double(max_val)[1L]
  )
}

#' Create a ProductFeature Object
#'
#' Creates a product (interaction) feature between two environmental variables:
#' `eval(i) = norm(values1[i]) * norm(values2[i])`.
#'
#' @param values1 Numeric vector for the first environmental variable.
#' @param values2 Numeric vector for the second environmental variable.
#' @param name Character string: feature name/identifier.
#' @param min1 Minimum of the first variable.
#' @param max1 Maximum of the first variable.
#' @param min2 Minimum of the second variable.
#' @param max2 Maximum of the second variable.
#' @return External pointer to a `MaxentFeature` Rust object.
#' @export
create_product_feature <- function(values1, values2, name, min1, max1, min2, max2) {
  ffi_create_product_feature(
    as.double(values1),
    as.double(values2),
    as.character(name)[1L],
    as.double(min1)[1L],
    as.double(max1)[1L],
    as.double(min2)[1L],
    as.double(max2)[1L]
  )
}

#' Create a ThresholdFeature Object
#'
#' Creates a binary step feature: `eval(i) = 1.0` if `values[i] >= threshold`,
#' else `0.0` (non-strict comparison matching Java Maxent).
#'
#' @param values Numeric vector of environmental variable values.
#' @param name Character string: feature name/identifier.
#' @param threshold Numeric threshold knot value.
#' @return External pointer to a `MaxentFeature` Rust object.
#' @export
create_threshold_feature <- function(values, name, threshold) {
  ffi_create_threshold_feature(
    as.double(values),
    as.character(name)[1L],
    as.double(threshold)[1L]
  )
}

#' Create a HingeFeature Object
#'
#' Creates a piecewise-linear hinge feature.
#' Forward hinge: `eval(i) = (values[i] > min_knot) ? (values[i] - min_knot) / (max_knot - min_knot) : 0`.
#' Reverse hinge: `eval(i) = (values[i] < max_knot) ? (max_knot - values[i]) / (max_knot - min_knot) : 0`.
#'
#' @param values Numeric vector of environmental variable values.
#' @param name Character string: feature name/identifier.
#' @param min_knot Lower knot of the hinge.
#' @param max_knot Upper knot of the hinge (must be strictly greater than `min_knot`).
#' @param is_reverse Logical; if `TRUE`, use reverse hinge; if `FALSE` (default),
#'   use forward hinge.
#' @return External pointer to a `MaxentFeature` Rust object.
#' @export
create_hinge_feature <- function(values, name, min_knot, max_knot, is_reverse = FALSE) {
  ffi_create_hinge_feature(
    as.double(values),
    as.character(name)[1L],
    as.double(min_knot)[1L],
    as.double(max_knot)[1L],
    as.logical(is_reverse)[1L]
  )
}

#' Create a BinaryFeature Object (Categorical Indicator)
#'
#' Creates a binary feature that evaluates to `1.0` when the underlying value
#' equals the target category value, `0.0` otherwise.
#'
#' @param values Numeric vector of categorical variable values.
#' @param name Character string: feature name/identifier.
#' @param target Numeric category value to test for.
#' @return External pointer to a `MaxentFeature` Rust object.
#' @export
create_binary_feature <- function(values, name, target) {
  ffi_create_binary_feature(
    as.double(values),
    as.character(name)[1L],
    as.double(target)[1L]
  )
}

#' Evaluate a Feature at a Given 0-Based Index
#'
#' @param feature_ptr External pointer to a `MaxentFeature` object.
#' @param index 0-based integer index into the data vector.
#' @return Feature value at that index (numeric scalar).
#' @export
feature_eval <- function(feature_ptr, index) {
  ffi_feature_eval(feature_ptr, as.integer(index)[1L])
}

#' Get Feature Metadata
#'
#' Returns a named list with `name`, `type`, `lambda`, `min`, `max`, and `size`.
#'
#' @param feature_ptr External pointer to a `MaxentFeature` object.
#' @return Named list with feature properties.
#' @export
feature_get_info <- function(feature_ptr) {
  ffi_feature_get_info(feature_ptr)
}

.resolve_feature_types <- function(feature_types, n_samples = NULL) {
  if (length(feature_types) == 1L && identical(feature_types, "auto")) {
    if (is.null(n_samples)) {
      stop("n_samples must be provided when types = 'auto'", call. = FALSE)
    }
    return(ffi_autofeature_types(as.integer(n_samples)[1L], FALSE))
  }
  if (length(feature_types) == 1L && identical(feature_types, "auto_3.3")) {
    if (is.null(n_samples)) {
      stop("n_samples must be provided when types = 'auto_3.3'", call. = FALSE)
    }
    return(ffi_autofeature_types(as.integer(n_samples)[1L], TRUE))
  }
  as.character(feature_types)
}

#' Generate Features from a List of Environmental Variable Vectors
#'
#' Generates all configured feature types (`"linear"`, `"quadratic"`, `"product"`,
#' `"threshold"`, `"hinge"`) from the supplied data vectors. Categorical variables
#' are expanded into binary indicator features (one per distinct level) instead of
#' continuous feature types.
#'
#' @param data_list Named list of numeric vectors, one per environmental variable.
#' @param feature_types Character vector of feature types to generate.
#'   Valid values: `"linear"`, `"quadratic"`, `"product"`, `"threshold"`, `"hinge"`.
#'   Defaults to all types.
#' @param n_thresholds Number of threshold knots per variable (default: `10L`).
#' @param n_hinges Number of hinge knots per variable (default: `10L`).
#' @param categorical_indices Integer vector of 0-based indices identifying
#'   which variables in `data_list` are categorical (default: empty).
#' @param n_samples Optional integer sample count used when `feature_types` is
#'   `"auto"` or `"auto_3.3"`.
#' @param java_compat Logical: if `TRUE`, use Classic Java Maxent 3.4.4 post-operation
#'   quadratic/product scaling, unique midpoint thresholds (when `n_thresholds` is
#'   omitted), and 49 hinge knots (when `n_hinges` is omitted).
#' @return Named list of external pointers to `MaxentFeature` objects.
#' @export
generate_features <- function(
    data_list,
    feature_types = c("linear", "quadratic", "product", "threshold", "hinge"),
    n_thresholds = 10L,
    n_hinges = 10L,
    categorical_indices = integer(0),
    n_samples = NULL,
    java_compat = getOption("maxentrust.java_compat", FALSE)) {
  if (!is.list(data_list)) {
    stop("data_list must be a list of numeric vectors", call. = FALSE)
  }
  nms <- names(data_list)
  if (is.null(nms)) {
    nms <- rep("", length(data_list))
  }
  vals_list <- lapply(data_list, as.double)
  names(vals_list) <- as.character(nms)
  ftypes <- .resolve_feature_types(feature_types, n_samples = n_samples)
  jc <- isTRUE(java_compat)
  eff_hinges <- if (jc && missing(n_hinges)) 49L else as.integer(n_hinges)[1L]
  ffi_generate_features(
    vals_list,
    ftypes,
    as.integer(n_thresholds)[1L],
    eff_hinges,
    as.integer(categorical_indices),
    jc,
    jc && missing(n_thresholds)
  )
}

# ============================================================================
# High-level R user API (1:1 maxentcpp parity)
# ============================================================================

#' Create a Linear Feature
#'
#' Creates a linear (normalized) feature that evaluates to
#' `(values[i] - min) / (max - min)`. Returns `0` when `min == max`.
#'
#' @param values Numeric vector of environmental variable values.
#' @param name Character string: feature name/identifier.
#' @param min_val Minimum value for normalization. If `NULL` (default),
#'   computed as `min(values)`.
#' @param max_val Maximum value for normalization. If `NULL` (default),
#'   computed as `max(values)`.
#' @return External pointer to a `MaxentFeature` Rust object.
#' @export
#' @examples
#' vals <- c(0, 5, 10, 3)
#' f <- maxent_linear_feature(vals, "temperature")
#' maxent_feature_eval(f, 1)
maxent_linear_feature <- function(values, name, min_val = NULL, max_val = NULL) {
  values <- as.numeric(values)
  if (is.null(min_val)) min_val <- min(values)
  if (is.null(max_val)) max_val <- max(values)
  create_linear_feature(values, name, min_val, max_val)
}

#' Create a Quadratic Feature
#'
#' Creates a quadratic feature that evaluates to `linear_val^2` where
#' `linear_val = (values[i] - min) / (max - min)`.
#'
#' @param values Numeric vector of environmental variable values.
#' @param name Character string: feature name/identifier.
#' @param min_val Minimum value for normalization. If `NULL` (default),
#'   computed as `min(values)`.
#' @param max_val Maximum value for normalization. If `NULL` (default),
#'   computed as `max(values)`.
#' @return External pointer to a `MaxentFeature` Rust object.
#' @export
#' @examples
#' vals <- c(0, 5, 10)
#' f <- maxent_quadratic_feature(vals, "temperature_sq")
#' maxent_feature_eval(f, 2)
maxent_quadratic_feature <- function(values, name, min_val = NULL, max_val = NULL) {
  values <- as.numeric(values)
  if (is.null(min_val)) min_val <- min(values)
  if (is.null(max_val)) max_val <- max(values)
  create_quadratic_feature(values, name, min_val, max_val)
}

#' Create a Product Feature
#'
#' Creates an interaction feature between two environmental variables:
#' `eval(i) = norm(values1[i]) * norm(values2[i])`.
#'
#' @param values1 Numeric vector for the first environmental variable.
#' @param values2 Numeric vector for the second environmental variable
#'   (must have the same length as `values1`).
#' @param name Character string: feature name/identifier.
#' @param min1 Minimum of the first variable. If `NULL` (default),
#'   computed as `min(values1)`.
#' @param max1 Maximum of the first variable. If `NULL` (default),
#'   computed as `max(values1)`.
#' @param min2 Minimum of the second variable. If `NULL` (default),
#'   computed as `min(values2)`.
#' @param max2 Maximum of the second variable. If `NULL` (default),
#'   computed as `max(values2)`.
#' @return External pointer to a `MaxentFeature` Rust object.
#' @export
#' @examples
#' temp <- c(0, 5, 10)
#' prec <- c(100, 200, 150)
#' f <- maxent_product_feature(temp, prec, "temp_x_prec")
maxent_product_feature <- function(values1, values2, name,
                                   min1 = NULL, max1 = NULL,
                                   min2 = NULL, max2 = NULL) {
  values1 <- as.numeric(values1)
  values2 <- as.numeric(values2)
  if (length(values1) != length(values2)) {
    stop("values1 and values2 must have the same length")
  }
  if (is.null(min1)) min1 <- min(values1)
  if (is.null(max1)) max1 <- max(values1)
  if (is.null(min2)) min2 <- min(values2)
  if (is.null(max2)) max2 <- max(values2)
  create_product_feature(values1, values2, name, min1, max1, min2, max2)
}

#' Create a Threshold Feature
#'
#' Creates a binary step feature: `eval(i) = 1` if
#' `values[i] >= threshold`, else `0`.
#'
#' @param values Numeric vector of environmental variable values.
#' @param name Character string: feature name/identifier.
#' @param threshold The threshold value.
#' @return External pointer to a `MaxentFeature` Rust object.
#' @export
#' @examples
#' vals <- c(1, 5, 10, 3)
#' f <- maxent_threshold_feature(vals, "temperature_threshold", threshold = 5)
#' maxent_feature_eval(f, 3)
maxent_threshold_feature <- function(values, name, threshold) {
  values <- as.numeric(values)
  create_threshold_feature(values, name, threshold)
}

#' Create a Hinge Feature
#'
#' Creates a piecewise-linear hinge feature.
#'
#' **Forward hinge** (`reverse = FALSE`):
#' `eval(i) = max(0, (values[i] - min_knot) / (max_knot - min_knot))`
#'
#' **Reverse hinge** (`reverse = TRUE`):
#' `eval(i) = max(0, (max_knot - values[i]) / (max_knot - min_knot))`
#'
#' @param values Numeric vector of environmental variable values.
#' @param name Character string: feature name/identifier.
#' @param min_knot Lower knot of the hinge.
#' @param max_knot Upper knot of the hinge (must be strictly greater than
#'   `min_knot`).
#' @param reverse Logical; if `TRUE`, use reverse hinge. Default is
#'   `FALSE` (forward hinge).
#' @return External pointer to a `MaxentFeature` Rust object.
#' @export
#' @examples
#' vals <- c(0, 5, 10, 3)
#' f <- maxent_hinge_feature(vals, "temperature_hinge", min_knot = 2, max_knot = 8)
#' maxent_feature_eval(f, 2)
maxent_hinge_feature <- function(values, name, min_knot, max_knot, reverse = FALSE) {
  values <- as.numeric(values)
  if (min_knot >= max_knot) {
    stop("min_knot must be strictly less than max_knot")
  }
  create_hinge_feature(values, name, min_knot, max_knot, reverse)
}

#' Evaluate a Feature at a Given 1-Based Index
#'
#' Evaluates the feature function at the specified index (1-based, as is
#' standard in R). Internally converts to 0-based indexing for Rust.
#'
#' @param feature External pointer to a `MaxentFeature` object.
#' @param index 1-based integer index into the data vector.
#' @return Numeric scalar: the feature value at that index.
#' @export
#' @examples
#' vals <- c(0, 5, 10)
#' f <- maxent_linear_feature(vals, "temp")
#' maxent_feature_eval(f, 2)
maxent_feature_eval <- function(feature, index) {
  if (length(index) != 1L || is.na(index) || !is.finite(index)) {
    stop("index must be a single finite value")
  }

  index_int <- as.integer(index)
  if (!identical(as.numeric(index_int), as.numeric(index))) {
    stop("index must be a whole number")
  }

  size <- maxent_feature_info(feature)$size
  if (index_int < 1L || index_int > size) {
    stop(sprintf("index must be between 1 and %d", size))
  }

  feature_eval(feature, index_int - 1L)
}

#' Get Feature Properties
#'
#' Returns a list of metadata for a feature object.
#'
#' @param feature External pointer to a `MaxentFeature` object.
#' @return Named list with elements: `name`, `type`, `lambda`,
#'   `min`, `max`, `size`.
#' @export
#' @examples
#' vals <- c(0, 5, 10)
#' f <- maxent_linear_feature(vals, "temp")
#' maxent_feature_info(f)
maxent_feature_info <- function(feature) {
  feature_get_info(feature)
}

#' Generate Features from Environmental Variable Data
#'
#' Automatically generates all configured feature types from one or more
#' environmental variable vectors. Categorical variables are expanded
#' into binary indicator features (one per distinct level) instead of
#' continuous feature types.
#'
#' @param data Named list of numeric vectors, one per environmental variable.
#' @param types Character vector of feature types to generate. Valid values:
#'   `"linear"`, `"quadratic"`, `"product"`, `"threshold"`, `"hinge"`.
#'   Defaults to all types.
#' @param n_thresholds Integer; number of threshold knots per variable
#'   (default: `10L`).
#' @param n_hinges Integer; number of hinge knots per variable (default: `10L`).
#' @param categorical Character vector of variable names that should be
#'   treated as categorical. These variables will produce binary indicator
#'   features (one per distinct level) instead of continuous feature types.
#'   Default is `NULL` (all variables are continuous).
#' @param n_samples Optional integer sample count used when `types` is
#'   `"auto"` or `"auto_3.3"`.
#' @param java_compat Logical: if `TRUE`, use Classic Java Maxent 3.4.4 post-operation
#'   quadratic/product scaling, unique midpoint thresholds (when `n_thresholds` is
#'   omitted), and 49 hinge knots (when `n_hinges` is omitted).
#' @return Named list of external pointers to `MaxentFeature` objects.
#' @export
#' @examples
#' data <- list(
#'   temperature   = c(15, 20, 25, 18, 22),
#'   precipitation = c(100, 200, 150, 80, 300),
#'   landcover     = c(1, 2, 3, 1, 2)
#' )
#' features <- maxent_generate_features(
#'   data,
#'   types = c("linear", "hinge"),
#'   categorical = "landcover"
#' )
#' length(features)
maxent_generate_features <- function(
    data,
    types = c("linear", "quadratic", "product", "threshold", "hinge"),
    n_thresholds = 10L,
    n_hinges = 10L,
    categorical = NULL,
    n_samples = NULL,
    java_compat = getOption("maxentrust.java_compat", FALSE)) {
  if (!is.list(data) || is.null(names(data))) {
    stop("data must be a named list of numeric vectors")
  }
  data <- lapply(data, as.numeric)

  cat_idx <- integer(0)
  if (!is.null(categorical)) {
    nms <- names(data)
    cat_idx <- match(categorical, nms) - 1L
    bad <- is.na(cat_idx)
    if (any(bad)) {
      stop(
        "categorical variable(s) not found in data: ",
        paste(categorical[bad], collapse = ", ")
      )
    }
  }
  jc <- isTRUE(java_compat)
  eff_hinges <- if (jc && missing(n_hinges)) 49L else as.integer(n_hinges)
  generate_features(
    data,
    types,
    as.integer(n_thresholds),
    eff_hinges,
    as.integer(cat_idx),
    n_samples = n_samples,
    java_compat = jc
  )
}

#' Create a Binary (Categorical Indicator) Feature
#'
#' Creates a binary feature that evaluates to `1.0` when the underlying
#' value equals the target category, `0.0` otherwise. Matches Java Maxent's
#' `BinaryFeature` class.
#'
#' @param values Numeric vector of categorical variable values.
#' @param name Character string: feature name/identifier.
#' @param target The category value to test for.
#' @return External pointer to a `MaxentFeature` Rust object.
#' @export
#' @examples
#' vals <- c(1, 2, 3, 1, 2)
#' f <- maxent_binary_feature(vals, "(landcover=1)", target = 1)
#' maxent_feature_eval(f, 1)
#' maxent_feature_eval(f, 2)
maxent_binary_feature <- function(values, name, target) {
  values <- as.numeric(values)
  create_binary_feature(values, name, as.numeric(target))
}
