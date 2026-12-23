# ============================================================================
# Low-level FeaturedSpace FFI wrappers (1:1 maxentcpp parity)
# ============================================================================

#' Create a FeaturedSpace Object (Low-Level)
#'
#' Constructs a MaxEnt `FeaturedSpace` from background point count,
#' 0-based occurrence sample indices, and a list of `MaxentFeature` pointers.
#'
#' @param num_points Integer: number of background points.
#' @param sample_indices Integer vector: 0-based indices of occurrence samples
#'   in the background array.
#' @param feature_ptrs List of external pointers to `MaxentFeature` objects.
#' @param bias_weights Optional numeric vector of per-point bias weights
#'   (length `num_points`). Pass an empty vector (default) for uniform prior.
#' @return External pointer to a `MaxentFeaturedSpace` object.
#' @export
maxent_featured_space_create <- function(
    num_points,
    sample_indices,
    feature_ptrs,
    bias_weights = numeric(0)) {
  if (!is.list(feature_ptrs)) {
    stop("feature_ptrs must be a list of Feature external pointers", call. = FALSE)
  }
  bw <- if (is.null(bias_weights)) numeric(0) else as.double(bias_weights)
  ffi_featured_space_create(
    as.integer(num_points)[1L],
    as.integer(sample_indices),
    feature_ptrs,
    bw
  )
}

#' Train a FeaturedSpace Model (`goodAlpha` Coordinate Sweep)
#'
#' Runs the legacy sequential `goodAlpha` coordinate-ascent MaxEnt sweep over
#' all features. For full Java Maxent 3.4.4 `density.Sequential` optimization,
#' prefer [maxent_fit()] or [maxent_sequential_fit()].
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param max_iter Maximum number of training iterations (default `500L`).
#' @param convergence Convergence threshold (default `1e-5`).
#' @param beta_multiplier Regularization multiplier (default `1.0`).
#' @param min_deviation Minimum sample deviation floor (default `0.001`).
#' @return Named list with elements: `loss`, `entropy`, `iterations`,
#'   `converged`, and `lambdas`.
#' @export
maxent_train <- function(
    fs_ptr,
    max_iter = 500L,
    convergence = 1e-5,
    beta_multiplier = 1.0,
    min_deviation = 0.001) {
  ffi_train(
    fs_ptr,
    as.integer(max_iter)[1L],
    as.double(convergence)[1L],
    as.double(beta_multiplier)[1L],
    as.double(min_deviation)[1L]
  )
}

#' Predict with a Trained FeaturedSpace Model (Low-Level)
#'
#' Computes unnormalized raw Gibbs distribution scores `exp(lp - lpNorm)` for
#' pre-evaluated feature values.
#'
#' @param fs_ptr External pointer to a trained `MaxentFeaturedSpace` object.
#' @param new_data Numeric matrix with one row per new point and one column
#'   per feature (values must be pre-evaluated).
#' @return Numeric vector of unnormalized raw Gibbs scores.
#' @export
maxent_predict <- function(fs_ptr, new_data) {
  mat <- as.matrix(new_data)
  storage.mode(mat) <- "double"
  ffi_predict(fs_ptr, mat)
}

#' Get Current Distribution Weights from a FeaturedSpace
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @return Numeric vector of normalized weights (sums to `1`).
#' @export
maxent_get_weights <- function(fs_ptr) {
  ffi_get_weights(fs_ptr)
}

#' Get Entropy of a FeaturedSpace Distribution
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @return Shannon entropy (non-negative numeric scalar).
#' @export
maxent_get_entropy <- function(fs_ptr) {
  ffi_get_entropy(fs_ptr)
}

#' Get Current Loss of a FeaturedSpace
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @return Scalar negative log-likelihood loss value.
#' @export
maxent_get_loss <- function(fs_ptr) {
  ffi_get_loss(fs_ptr)
}

#' Write Feature Lambdas to a File
#'
#' Saves trained model coefficients in CSV format compatible with the original
#' Java Maxent `.lambdas` file format (17 significant digits).
#'
#' @param fs_ptr External pointer to a trained `MaxentFeaturedSpace` object.
#' @param filename Character: path to the output file.
#' @param format Character: `".lambdas"` output format, either `"maxentcpp"`
#'   (default) or `"java"` (Classic Java Maxent 3.4.4 syntax).
#' @return Invisibly returns `NULL`.
#' @export
maxent_write_lambdas <- function(
    fs_ptr,
    filename,
    format = getOption("maxentrust.lambdas_format", "maxentcpp")) {
  format <- match.arg(format, c("maxentcpp", "java"))
  invisible(ffi_write_lambdas(
    fs_ptr,
    path.expand(as.character(filename)[1L]),
    identical(format, "java")
  ))
}

#' Read Feature Lambdas from a File
#'
#' Restores model coefficients and normalizer metadata from a `.lambdas` file.
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param filename Character: path to the `.lambdas` file.
#' @return Invisibly returns `NULL`.
#' @export
maxent_read_lambdas <- function(fs_ptr, filename) {
  invisible(ffi_read_lambdas(fs_ptr, path.expand(as.character(filename)[1L])))
}

#' Set Sample Expectations for a FeaturedSpace
#'
#' Computes empirical occurrence sample expectations and regularization
#' deviation bounds for each feature.
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param beta_multiplier Regularization multiplier (default `1.0`).
#' @param min_deviation Minimum sample deviation floor (default `0.001`).
#' @param reg_schedule Character: regularization schedule, `"uniform"` (default)
#'   or `"java"` (Phillips & Dudik 2008 Table I sample-size-dependent schedule).
#' @return Invisibly returns `NULL`.
#' @export
maxent_set_sample_expectations <- function(
    fs_ptr,
    beta_multiplier = 1.0,
    min_deviation = 0.001,
    reg_schedule = getOption("maxentrust.reg_schedule", "uniform")) {
  reg_schedule <- match.arg(reg_schedule, c("uniform", "java"))
  invisible(ffi_set_sample_expectations(
    fs_ptr,
    as.double(beta_multiplier)[1L],
    as.double(min_deviation)[1L],
    identical(reg_schedule, "java")
  ))
}

#' Get FeaturedSpace Metadata
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @return Named list with `num_points`, `num_samples`, `num_features`,
#'   `density_normalizer`, `linear_predictor_normalizer`, and `has_bias`.
#' @export
maxent_featured_space_info <- function(fs_ptr) {
  ffi_featured_space_info(fs_ptr)
}

#' Enable or Disable Streaming-Eval Mode on a FeaturedSpace
#'
#' @param fs_ptr External pointer to a `MaxentFeaturedSpace` object.
#' @param enabled Logical flag.
#' @return Invisibly returns `NULL`.
#' @keywords internal
maxent_set_streaming_eval <- function(fs_ptr, enabled = TRUE) {
  invisible(ffi_set_streaming_eval(fs_ptr, isTRUE(enabled)))
}

# ============================================================================
# High-level R user API (1:1 maxentcpp parity)
# ============================================================================

#' Create a FeaturedSpace Object
#'
#' Constructs a MaxEnt `FeaturedSpace` from background point data, occurrence
#' sample indices, and a list of pre-built Feature objects.
#'
#' @param num_points Integer: total number of background points.
#' @param sample_indices Integer vector: 0-based indices (into the background
#'   array) of the occurrence sample locations.
#' @param features List of external pointers to Feature objects, as returned by
#'   [maxent_linear_feature()], [maxent_hinge_feature()],
#'   [maxent_generate_features()], etc.
#' @param bias_weights Optional numeric vector of per-point bias weights
#'   (length `num_points`). Pass `NULL` (default) for uniform background.
#' @param prior_offsets Optional numeric vector of per-point prior log-offsets
#'   (length `num_points`, finite) added to the linear predictor
#'   \eqn{\eta_i = o_i + \sum_j \lambda_j f_j(x_i)}. Pass `NULL` (default) for
#'   zero offset with zero runtime overhead.
#' @return External pointer to a `MaxentFeaturedSpace` Rust object.
#' @export
maxent_featured_space <- function(
    num_points,
    sample_indices,
    features,
    bias_weights = NULL,
    prior_offsets = NULL) {
  if (!is.list(features)) {
    stop("features must be a list of Feature external pointers")
  }
  bw <- if (is.null(bias_weights)) numeric(0) else as.numeric(bias_weights)
  fs <- maxent_featured_space_create(
    as.integer(num_points),
    as.integer(sample_indices),
    features,
    bw
  )
  if (!is.null(prior_offsets)) {
    maxent_set_prior_offsets(fs, prior_offsets)
  }
  fs
}

#' Set Per-Point Prior Log-Offsets on a FeaturedSpace
#'
#' Sets (or clears when `prior_offsets = NULL`) per-point prior log-offsets
#' \eqn{o_i} on a `MaxentFeaturedSpace` in-place, updating the linear predictor
#' \eqn{\eta_i = o_i + \sum_j \lambda_j f_j(x_i)} and refreshing Gibbs density
#' weights (e.g., for physiological fundamental-niche priors from `xnicher` or
#' log-effort offsets from `xplus`).
#'
#' @param featured_space External pointer to a `MaxentFeaturedSpace` object.
#' @param prior_offsets Finite numeric vector of length `num_points`, or `NULL`
#'   / `numeric(0)` to clear offsets back to uniform zero.
#' @return Invisibly returns `featured_space` (updated in-place).
#' @export
maxent_set_prior_offsets <- function(featured_space, prior_offsets) {
  po <- if (is.null(prior_offsets)) numeric(0) else as.double(prior_offsets)
  ffi_set_prior_offsets(featured_space, po)
  invisible(featured_space)
}

#' Serialize a Fitted MaxEnt Model to a Raw Byte Vector
#'
#' Encodes the fitted model parameters, feature specifications, knots/bounds,
#' normalizers, entropy, and feature contributions into a compact deterministic
#' little-endian `MXRS\x01` `raw` vector suitable for cross-session persistence.
#' Note that fitted `MaxentFeaturedSpace` pointers also carry an embedded
#' `"maxentrust_raw"` attribute so [base::saveRDS()] and [base::readRDS()] work
#' transparently without manual serialization calls.
#'
#' @param featured_space External pointer to a `MaxentFeaturedSpace` object (or
#'   a fit/run result list containing `$model`).
#' @return A `raw` vector containing the serialized `MXRS\x01` model state.
#' @seealso [maxent_unserialize_model()]
#' @export
maxent_serialize_model <- function(featured_space) {
  fs_ptr <- if (is.list(featured_space) && !is.null(featured_space$model)) {
    featured_space$model
  } else {
    featured_space
  }
  ffi_serialize_model(fs_ptr)
}

#' Unserialize a Fitted MaxEnt Model from a Raw Byte Vector
#'
#' Reconstructs a live env-only `MaxentFeaturedSpace` external pointer from a
#' `raw` vector produced by [maxent_serialize_model()], ready immediately for
#' spatial projection, `predict_from_env`, marginal response curves, variable
#' importance, `.lambdas` export, and model metadata queries.
#'
#' @param raw_bytes A `raw` vector produced by [maxent_serialize_model()].
#' @return External pointer to a live `MaxentFeaturedSpace` object.
#' @seealso [maxent_serialize_model()]
#' @export
maxent_unserialize_model <- function(raw_bytes) {
  if (!is.raw(raw_bytes)) {
    stop("`raw_bytes` must be a raw vector produced by maxent_serialize_model().", call. = FALSE)
  }
  ffi_unserialize_model(raw_bytes)
}

#' Train a MaxEnt Model
#'
#' Runs the Java-equivalent sequential coordinate-ascent MaxEnt optimizer
#' (`density.Sequential`) on a `FeaturedSpace`.
#'
#' @param featured_space External pointer to a `MaxentFeaturedSpace` object.
#' @param max_iter Maximum number of training iterations (default `500L`).
#' @param convergence Convergence threshold: stop when the per-20-iteration
#'   loss improvement is below this value (default `1e-5`).
#' @param beta_multiplier Regularization multiplier (default `1.0`).
#' @param min_deviation Minimum sample deviation floor used in regularization
#'   (default `0.001`).
#' @param reg_schedule Character: regularization schedule, `"uniform"` (default)
#'   or `"java"` (Phillips & Dudik 2008 Table I sample-size-dependent schedule).
#' @return Named list with `loss`, `entropy`, `iterations`, `converged`,
#'   `lambdas`, and `trajectory`.
#' @export
maxent_fit <- function(
    featured_space,
    max_iter = 500L,
    convergence = 1e-5,
    beta_multiplier = 1.0,
    min_deviation = 0.001,
    reg_schedule = getOption("maxentrust.reg_schedule", "uniform")) {
  reg_schedule <- match.arg(reg_schedule, c("uniform", "java"))
  maxent_sequential_fit(
    featured_space,
    max_iter = as.integer(max_iter),
    convergence = as.double(convergence),
    beta_multiplier = as.double(beta_multiplier),
    min_deviation = as.double(min_deviation),
    reg_schedule = reg_schedule
  )
}

#' Predict with a Trained MaxEnt Model
#'
#' Computes raw Gibbs distribution scores for new environmental data using the
#' feature lambdas stored in the trained `FeaturedSpace`.
#'
#' @param featured_space External pointer to a trained `MaxentFeaturedSpace` object.
#' @param newdata Numeric matrix: one row per new point, one column per feature
#'   (already-evaluated feature values).
#' @return Numeric vector of raw (unnormalized) prediction scores.
#' @export
maxent_predict_model <- function(featured_space, newdata) {
  newdata <- as.matrix(newdata)
  maxent_predict(featured_space, newdata)
}

#' Get Model Distribution Weights
#'
#' @param featured_space External pointer to a `MaxentFeaturedSpace` object.
#' @return Numeric vector of weights that sum to `1`.
#' @export
maxent_model_weights <- function(featured_space) {
  maxent_get_weights(featured_space)
}

#' Get Model Entropy
#'
#' @param featured_space External pointer to a `MaxentFeaturedSpace` object.
#' @return Scalar Shannon entropy (non-negative).
#' @export
maxent_model_entropy <- function(featured_space) {
  maxent_get_entropy(featured_space)
}

#' Get Model Loss
#'
#' @param featured_space External pointer to a `MaxentFeaturedSpace` object.
#' @return Scalar negative log-likelihood loss value.
#' @export
maxent_model_loss <- function(featured_space) {
  maxent_get_loss(featured_space)
}

#' Save Model Lambdas to File
#'
#' @param featured_space External pointer to a trained `MaxentFeaturedSpace` object.
#' @param file Character: path to the output `.lambdas` file.
#' @param format Character: `".lambdas"` output format, either `"maxentcpp"`
#'   (default) or `"java"` (Classic Java Maxent 3.4.4 syntax).
#' @return Invisibly returns `file`.
#' @export
maxent_save_lambdas <- function(
    featured_space,
    file,
    format = getOption("maxentrust.lambdas_format", "maxentcpp")) {
  maxent_write_lambdas(featured_space, as.character(file), format = format)
  invisible(file)
}

#' Load Model Lambdas from File
#'
#' @param featured_space External pointer to a `MaxentFeaturedSpace` object.
#' @param file Character: path to the `.lambdas` file.
#' @return Invisibly returns `featured_space` (updated in-place).
#' @export
maxent_load_lambdas <- function(featured_space, file) {
  maxent_read_lambdas(featured_space, as.character(file))
  invisible(featured_space)
}

#' Get FeaturedSpace Information
#'
#' @param featured_space External pointer to a `MaxentFeaturedSpace` object.
#' @return Named list with `num_points`, `num_samples`, `num_features`,
#'   `density_normalizer`, `linear_predictor_normalizer`, and `has_bias`.
#' @export
maxent_space_info <- function(featured_space) {
  maxent_featured_space_info(featured_space)
}

#' Extract Lambda Values from a Maxent Run Result
#'
#' Retrieves the trained lambda (weight) coefficients from a result list
#' containing a `model` `FeaturedSpace` pointer, returning them as a named
#' numeric vector indexed by feature name.
#'
#' @param run_result Named list containing an element `model` holding a
#'   `FeaturedSpace` external pointer.
#' @return Named numeric vector of lambda values, one per feature.
#' @export
maxent_extract_lambdas <- function(run_result) {
  if (!is.list(run_result) || !"model" %in% names(run_result)) {
    stop("'run_result' must be the list returned by maxent_run()")
  }

  # Transparently rehydrate dead `<pointer: (nil)>` model & feature_ptrs after readRDS()
  if (inherits(run_result$model, "MaxentFeaturedSpace")) {
    invisible(ffi_featured_space_info(run_result$model))
  }

  feature_ptrs <- attr(run_result$model, "feature_ptrs")
  if (is.null(feature_ptrs)) {
    stop(
      "'run_result$model' has no 'feature_ptrs' attribute; ",
      "was it created by maxent_run() or maxent_featured_space()?"
    )
  }

  n <- length(feature_ptrs)
  feat_names <- character(n)
  lambdas <- numeric(n)

  for (i in seq_len(n)) {
    info <- feature_get_info(feature_ptrs[[i]])
    feat_names[i] <- info$name
    lambdas[i] <- info$lambda
  }

  names(lambdas) <- feat_names
  lambdas
}
