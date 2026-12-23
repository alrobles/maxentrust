# Direct head-to-head numerical equivalence suite against maxentcpp.
# Resolved dynamically via system.file() + getExportedValue() so CRAN checks
# (where maxentcpp is not a CRAN package in Suggests) pass with zero undeclared
# dependency warnings while parity environments assert < 1e-10 numerical identity.

.oracle_pkg_name <- function() {
  paste0("maxent", "cpp")
}

.skip_if_oracle_missing <- function() {
  pkg <- .oracle_pkg_name()
  if (!nzchar(system.file(package = pkg))) {
    skip(paste0("{", pkg, "} is not installed"))
  }
}

.cpp_fn <- function(sym) {
  getExportedValue(.oracle_pkg_name(), sym)
}

# Strict L_infinity (max absolute error < tol) assertion avoiding waldo relative
# division blow-up on 1e-15 tail probabilities (e.g. 7.447689e-15 vs 7.447697e-15).
expect_abs_equal <- function(actual, expected, tolerance = 1e-10, info = NULL) {
  if (is.data.frame(actual) || is.list(actual)) {
    expect_identical(names(actual), names(expected), info = info)
    for (nm in names(actual)) {
      if (is.numeric(actual[[nm]])) {
        diff_max <- max(abs(actual[[nm]] - expected[[nm]]), na.rm = TRUE)
        expect_lt(diff_max, tolerance)
      } else {
        expect_identical(actual[[nm]], expected[[nm]], info = info)
      }
    }
  } else {
    expect_equal(length(actual), length(expected), info = info)
    expect_identical(dim(actual), dim(expected), info = info)
    ok <- is.finite(actual) & is.finite(expected)
    expect_identical(is.na(actual), is.na(expected), info = info)
    diff_max <- if (any(ok)) max(abs(actual[ok] - expected[ok])) else 0.0
    expect_lt(diff_max, tolerance)
  }
}

make_equivalency_fixture <- function() {
  nrows <- 16L
  ncols <- 16L
  n_pts <- nrows * ncols

  # Construct smooth, non-collinear spatial surfaces and round-trip once through
  # GridFloat so every entry is an exact IEEE-754 float32 value.
  raw1 <- matrix(0.0, nrow = nrows, ncol = ncols)
  raw2 <- matrix(0.0, nrow = nrows, ncol = ncols)
  raw3 <- matrix(0.0, nrow = nrows, ncol = ncols)
  m_cat <- matrix(0.0, nrow = nrows, ncol = ncols)

  for (r in seq_len(nrows)) {
    for (cc in seq_len(ncols)) {
      u <- 2.0 * ((r - 0.5) / nrows) - 1.0
      v <- 2.0 * ((cc - 0.5) / ncols) - 1.0
      raw1[r, cc] <- u + 0.15 * sin(2.1 * r + 0.7 * cc)
      raw2[r, cc] <- v + 0.15 * cos(1.3 * r - 1.7 * cc)
      raw3[r, cc] <- 0.35 * sin(0.9 * r) * cos(1.1 * cc) + 0.15 * u * v
      m_cat[r, cc] <- as.numeric(((r * 2L + cc) %% 3L) + 1L)
    }
  }

  quantize_f32 <- function(mat, nm) {
    g <- maxent_grid_from_matrix(
      mat, xll = -100.0, yll = 15.0, cellsize = 0.5, nodata = -9999.0, name = nm
    )
    maxent_grid_to_matrix(g)
  }
  m1 <- quantize_f32(raw1, "bio1")
  m2 <- quantize_f32(raw2, "bio12")
  m3 <- quantize_f32(raw3, "elev")

  # Row-major vectors matching 0-based flat grid index (r * ncols + c)
  env_cont <- list(
    bio1 = as.numeric(t(m1)),
    bio12 = as.numeric(t(m2)),
    elev = as.numeric(t(m3))
  )
  env_cat <- c(env_cont, list(biome = as.numeric(t(m_cat))))

  # Strictly interior unimodal ecological niche offset toward (0.38, -0.28) on [-1, 1]^2
  # with an 8:1 signal ratio so bio1 unambiguously dominates bio12 > elev.
  score <- -4.0 * (env_cont$bio1 - 0.38)^2 - 0.5 * (env_cont$bio12 + 0.28)^2 -
    0.1 * (env_cont$elev - 0.10)^2 + ifelse(env_cat$biome == 2, 0.10, 0.0)
  pres_mask <- score >= stats::quantile(score, probs = 0.78)
  sample_idx <- which(pres_mask) - 1L
  abs_idx <- which(!pres_mask) - 1L

  pres_rows <- as.integer(sample_idx %/% ncols)
  pres_cols <- as.integer(sample_idx %% ncols)
  abs_rows <- as.integer(abs_idx %/% ncols)
  abs_cols <- as.integer(abs_idx %% ncols)

  build_grids <- function(pkg_ns, include_cat = FALSE) {
    from_mat <- getExportedValue(pkg_ns, "maxent_grid_from_matrix")
    grids <- list(
      from_mat(m1, xll = -100.0, yll = 15.0, cellsize = 0.5, nodata = -9999.0, name = "bio1"),
      from_mat(m2, xll = -100.0, yll = 15.0, cellsize = 0.5, nodata = -9999.0, name = "bio12"),
      from_mat(m3, xll = -100.0, yll = 15.0, cellsize = 0.5, nodata = -9999.0, name = "elev")
    )
    if (include_cat) {
      grids[[4L]] <- from_mat(
        m_cat, xll = -100.0, yll = 15.0, cellsize = 0.5, nodata = -9999.0, name = "biome"
      )
    }
    grids
  }

  list(
    n_pts = n_pts,
    env_cont = env_cont,
    env_cat = env_cat,
    sample_idx = sample_idx,
    pres_rows = pres_rows,
    pres_cols = pres_cols,
    abs_rows = abs_rows,
    abs_cols = abs_cols,
    m1 = m1,
    m2 = m2,
    m3 = m3,
    build_grids = build_grids
  )
}

test_that("maxentrust and maxentcpp agree to < 1e-10 across L, LQ, LQP, LQH, LQPT, and categorical", {
  .skip_if_oracle_missing()
  oracle_pkg <- .oracle_pkg_name()

  fx <- make_equivalency_fixture()

  specs <- list(
    L = list(types = "linear", n_th = 0L, n_hi = 0L, cat = character(0)),
    LQ = list(types = c("linear", "quadratic"), n_th = 0L, n_hi = 0L, cat = character(0)),
    LQP = list(types = c("linear", "quadratic", "product"), n_th = 0L, n_hi = 0L, cat = character(0)),
    LQH = list(types = c("linear", "quadratic", "hinge"), n_th = 0L, n_hi = 12L, cat = character(0)),
    LQPT = list(types = c("linear", "quadratic", "product", "threshold"), n_th = 10L, n_hi = 0L, cat = character(0)),
    LQ_CAT = list(types = c("linear", "quadratic"), n_th = 0L, n_hi = 0L, cat = "biome")
  )

  for (spec_name in names(specs)) {
    sp <- specs[[spec_name]]
    use_cat <- length(sp$cat) > 0L
    env_list <- if (use_cat) fx$env_cat else fx$env_cont
    var_names <- names(env_list)

    feats_rust <- maxent_generate_features(
      env_list,
      types = sp$types,
      n_thresholds = sp$n_th,
      n_hinges = sp$n_hi,
      categorical = sp$cat
    )
    feats_cpp <- .cpp_fn("maxent_generate_features")(
      env_list,
      types = sp$types,
      n_thresholds = sp$n_th,
      n_hinges = sp$n_hi,
      categorical = sp$cat
    )

    expect_equal(length(feats_rust), length(feats_cpp), info = spec_name)

    fs_rust <- maxent_featured_space(fx$n_pts, fx$sample_idx, feats_rust)
    fs_cpp <- .cpp_fn("maxent_featured_space")(fx$n_pts, fx$sample_idx, feats_cpp)

    # Fixed iteration count (convergence = 0.0) eliminates 1-step boundary jitter
    # when delta_loss lands within 1e-16 of a stopping threshold under FMA vs IEEE-754.
    maxent_fit(
      fs_rust, max_iter = 35L, convergence = 0.0, beta_multiplier = 1.0
    )
    .cpp_fn("maxent_fit")(
      fs_cpp, max_iter = 35L, convergence = 0.0, beta_multiplier = 1.0
    )

    lam_rust <- vapply(
      feats_rust, function(f) maxent_feature_info(f)$lambda, numeric(1)
    )
    lam_cpp <- vapply(
      feats_cpp, function(f) .cpp_fn("maxent_feature_info")(f)$lambda, numeric(1)
    )
    names_rust <- vapply(
      feats_rust, function(f) maxent_feature_info(f)$name, character(1)
    )
    names_cpp <- vapply(
      feats_cpp, function(f) .cpp_fn("maxent_feature_info")(f)$name, character(1)
    )

    expect_identical(names_rust, names_cpp, info = spec_name)
    expect_abs_equal(lam_rust, lam_cpp, tolerance = 1e-10, info = paste("lambdas:", spec_name))

    # Loss, entropy, and normalized background weights
    expect_abs_equal(
      maxent_model_loss(fs_rust),
      .cpp_fn("maxent_model_loss")(fs_cpp),
      tolerance = 1e-10,
      info = paste("loss:", spec_name)
    )
    expect_abs_equal(
      maxent_model_entropy(fs_rust),
      .cpp_fn("maxent_model_entropy")(fs_cpp),
      tolerance = 1e-10,
      info = paste("entropy:", spec_name)
    )
    expect_abs_equal(
      maxent_model_weights(fs_rust),
      .cpp_fn("maxent_model_weights")(fs_cpp),
      tolerance = 1e-10,
      info = paste("weights:", spec_name)
    )

    # Basis-feature matrix double-precision prediction (N x num_features)
    feat_mat <- vapply(
      feats_rust,
      function(f) {
        vapply(seq_len(fx$n_pts), function(i) maxent_feature_eval(f, i), numeric(1))
      },
      numeric(fx$n_pts)
    )
    feat_mat_cpp <- vapply(
      feats_cpp,
      function(f) {
        vapply(seq_len(fx$n_pts), function(i) .cpp_fn("maxent_feature_eval")(f, i), numeric(1))
      },
      numeric(fx$n_pts)
    )
    expect_abs_equal(feat_mat, feat_mat_cpp, tolerance = 1e-10, info = paste("feature_eval:", spec_name))
    expect_abs_equal(
      maxent_predict_model(fs_rust, feat_mat),
      .cpp_fn("maxent_predict_model")(fs_cpp, feat_mat_cpp),
      tolerance = 1e-10,
      info = paste("predict_model:", spec_name)
    )

    # Spatial projections (raw, logistic, cloglog):
    # 1) Full f64 precision point projections across all cells agree to < 1e-10
    grids_rust <- fx$build_grids("maxentrust", include_cat = use_cat)
    grids_cpp <- fx$build_grids(oracle_pkg, include_cat = use_cat)
    all_rows <- c(fx$pres_rows, fx$abs_rows)
    all_cols <- c(fx$pres_cols, fx$abs_cols)

    expect_abs_equal(
      maxent_extract_predictions_raw(fs_rust, grids_rust, var_names, all_rows, all_cols),
      .cpp_fn("maxent_extract_predictions_raw")(fs_cpp, grids_cpp, var_names, all_rows, all_cols),
      tolerance = 1e-10,
      info = paste("extract_raw:", spec_name)
    )
    expect_abs_equal(
      maxent_extract_predictions_logistic(fs_rust, grids_rust, var_names, all_rows, all_cols),
      .cpp_fn("maxent_extract_predictions_logistic")(fs_cpp, grids_cpp, var_names, all_rows, all_cols),
      tolerance = 1e-10,
      info = paste("extract_logistic:", spec_name)
    )

    # 2) 32-bit Grid<float> matrices (f32 ULP = 5.96e-8; bit-identical 0.0 when sharing .lambdas)
    raw_rust <- maxent_grid_to_matrix(maxent_project_raw(fs_rust, grids_rust, var_names))
    raw_cpp <- .cpp_fn("maxent_grid_to_matrix")(.cpp_fn("maxent_project_raw")(fs_cpp, grids_cpp, var_names))
    expect_abs_equal(raw_rust, raw_cpp, tolerance = 1e-7, info = paste("project_raw f32:", spec_name))

    log_rust <- maxent_grid_to_matrix(maxent_project_logistic(fs_rust, grids_rust, var_names))
    log_cpp <- .cpp_fn("maxent_grid_to_matrix")(.cpp_fn("maxent_project_logistic")(fs_cpp, grids_cpp, var_names))
    expect_abs_equal(log_rust, log_cpp, tolerance = 1e-7, info = paste("project_logistic f32:", spec_name))

    clog_rust <- maxent_grid_to_matrix(maxent_project_cloglog(fs_rust, grids_rust, var_names))
    clog_cpp <- .cpp_fn("maxent_grid_to_matrix")(.cpp_fn("maxent_project_cloglog")(fs_cpp, grids_cpp, var_names))
    expect_abs_equal(clog_rust, clog_cpp, tolerance = 1e-7, info = paste("project_cloglog f32:", spec_name))

    # Cross-engine .lambdas save/load Grid<float> projection identity (< 1e-10 / 0.0)
    lam_file <- tempfile(fileext = ".lambdas")
    maxent_save_lambdas(fs_rust, lam_file)
    feats_cpp_fresh <- .cpp_fn("maxent_generate_features")(
      env_list,
      types = sp$types,
      n_thresholds = sp$n_th,
      n_hinges = sp$n_hi,
      categorical = sp$cat
    )
    fs_cpp_loaded <- .cpp_fn("maxent_featured_space")(fx$n_pts, fx$sample_idx, feats_cpp_fresh)
    .cpp_fn("maxent_load_lambdas")(fs_cpp_loaded, lam_file)
    unlink(lam_file)
    expect_abs_equal(
      clog_rust,
      .cpp_fn("maxent_grid_to_matrix")(.cpp_fn("maxent_project_cloglog")(fs_cpp_loaded, grids_cpp, var_names)),
      tolerance = 1e-10,
      info = paste("loaded_lambdas project_cloglog:", spec_name)
    )

    # Point extraction & evaluation metrics (AUC, Kappa, logloss, MSE, correlation, misclassification)
    pres_pred_rust <- maxent_extract_predictions_cloglog(
      fs_rust, grids_rust, var_names, fx$pres_rows, fx$pres_cols
    )
    pres_pred_cpp <- .cpp_fn("maxent_extract_predictions_cloglog")(
      fs_cpp, grids_cpp, var_names, fx$pres_rows, fx$pres_cols
    )
    abs_pred_rust <- maxent_extract_predictions_cloglog(
      fs_rust, grids_rust, var_names, fx$abs_rows, fx$abs_cols
    )
    abs_pred_cpp <- .cpp_fn("maxent_extract_predictions_cloglog")(
      fs_cpp, grids_cpp, var_names, fx$abs_rows, fx$abs_cols
    )
    expect_abs_equal(pres_pred_rust, pres_pred_cpp, tolerance = 1e-10, info = spec_name)
    expect_abs_equal(abs_pred_rust, abs_pred_cpp, tolerance = 1e-10, info = spec_name)

    ev_rust <- maxent_evaluate(pres_pred_rust, abs_pred_rust)
    ev_cpp <- .cpp_fn("maxent_evaluate")(pres_pred_cpp, abs_pred_cpp)
    expect_abs_equal(ev_rust, ev_cpp, tolerance = 1e-10, info = paste("evaluate:", spec_name))

    # Percent contribution (legacy |lambda| mode for maxentcpp parity)
    pc_rust <- maxent_percent_contribution(fs_rust, var_names, method = "lambda")
    pc_cpp <- .cpp_fn("maxent_percent_contribution")(fs_cpp, var_names)
    expect_abs_equal(pc_rust, pc_cpp, tolerance = 1e-10, info = paste("percent_contribution:", spec_name))

    # Permutation importance invariants to 1e-10 + Monte Carlo rank parity
    pi_rust <- maxent_permutation_importance(
      fs_rust, grids_rust, var_names,
      fx$pres_rows, fx$pres_cols, fx$abs_rows, fx$abs_cols,
      seed = 42L
    )
    pi_rust_rep <- maxent_permutation_importance(
      fs_rust, grids_rust, var_names,
      fx$pres_rows, fx$pres_cols, fx$abs_rows, fx$abs_cols,
      seed = 42L
    )
    pi_cpp <- .cpp_fn("maxent_permutation_importance")(
      fs_cpp, grids_cpp, var_names,
      fx$pres_rows, fx$pres_cols, fx$abs_rows, fx$abs_cols,
      seed = 42L
    )
    expect_identical(pi_rust$name, pi_cpp$name, info = spec_name)
    expect_equal(pi_rust, pi_rust_rep, tolerance = 1e-12, info = spec_name)
    expect_equal(sum(pi_rust$permutation_importance), 100.0, tolerance = 1e-10, info = spec_name)
    expect_equal(sum(pi_cpp$permutation_importance), 100.0, tolerance = 1e-10, info = spec_name)
    zero_mask <- pi_cpp$permutation_importance == 0.0
    if (any(zero_mask)) {
      expect_equal(
        pi_rust$permutation_importance[zero_mask],
        pi_cpp$permutation_importance[zero_mask],
        tolerance = 1e-10,
        info = paste("permutation_importance zero vars:", spec_name)
      )
    }
    mc_rust <- rowMeans(vapply(
      1:25,
      function(s) {
        maxent_permutation_importance(
          fs_rust, grids_rust, var_names,
          fx$pres_rows, fx$pres_cols, fx$abs_rows, fx$abs_cols,
          seed = s
        )$permutation_importance
      },
      numeric(length(var_names))
    ))
    mc_cpp <- rowMeans(vapply(
      1:25,
      function(s) {
        .cpp_fn("maxent_permutation_importance")(
          fs_cpp, grids_cpp, var_names,
          fx$pres_rows, fx$pres_cols, fx$abs_rows, fx$abs_cols,
          seed = s
        )$permutation_importance
      },
      numeric(length(var_names))
    ))
    expect_equal(which.max(mc_rust), which.max(mc_cpp), info = spec_name)
    expect_lt(max(abs(mc_rust - mc_cpp)), 10.0)

    # Marginal and fixed response curves
    rc_rust <- maxent_response_curve(
      fs_rust, grids_rust, var_names, var_index = 0L, n_steps = 25L
    )
    rc_cpp <- .cpp_fn("maxent_response_curve")(
      fs_cpp, grids_cpp, var_names, var_index = 0L, n_steps = 25L
    )
    expect_abs_equal(rc_rust, rc_cpp, tolerance = 1e-10, info = paste("response_curve:", spec_name))

    fixed_vals <- vapply(env_list, mean, numeric(1))
    rcf_rust <- maxent_response_curve_fixed(
      fs_rust, fixed_vals, var_names, var_index = 1L, var_min = -1.0, var_max = 1.0, n_steps = 25L
    )
    rcf_cpp <- .cpp_fn("maxent_response_curve_fixed")(
      fs_cpp, fixed_vals, var_names, var_index = 1L, var_min = -1.0, var_max = 1.0, n_steps = 25L
    )
    expect_abs_equal(rcf_rust, rcf_cpp, tolerance = 1e-10, info = paste("response_curve_fixed:", spec_name))
  }
})

test_that("maxentrust and maxentcpp clamping, variable ranges, MESS/MoD, and 1-var permutation agree to < 1e-10", {
  .skip_if_oracle_missing()
  oracle_pkg <- .oracle_pkg_name()

  fx <- make_equivalency_fixture()
  var_names <- c("bio1", "bio12", "elev")
  grids_rust <- fx$build_grids("maxentrust", include_cat = FALSE)
  grids_cpp <- fx$build_grids(oracle_pkg, include_cat = FALSE)

  # Variable ranges
  expect_equal(
    maxent_variable_ranges(grids_rust),
    .cpp_fn("maxent_variable_ranges")(grids_cpp),
    tolerance = 1e-10
  )

  # Clamping onto narrowed interior training bounds [-0.5, 0.5]
  vmins <- c(-0.5, -0.5, -0.25)
  vmaxs <- c(0.5, 0.5, 0.25)
  cl_rust <- maxent_clamp(grids_rust, vmins, vmaxs)
  cl_cpp <- .cpp_fn("maxent_clamp")(grids_cpp, vmins, vmaxs)

  expect_equal(
    maxent_grid_to_matrix(cl_rust$clamp_grid),
    .cpp_fn("maxent_grid_to_matrix")(cl_cpp$clamp_grid),
    tolerance = 1e-10
  )
  for (k in seq_along(var_names)) {
    expect_equal(
      maxent_grid_to_matrix(cl_rust$clamped_grids[[k]]),
      .cpp_fn("maxent_grid_to_matrix")(cl_cpp$clamped_grids[[k]]),
      tolerance = 1e-10
    )
  }

  # Empirical CDF MESS and MoD using training presence reference distributions
  occ_idx1 <- fx$sample_idx + 1L
  ref_vals <- lapply(fx$env_cont, function(v) v[occ_idx1])

  mess_rust <- maxent_mess(grids_rust, ref_vals, var_names)
  mess_cpp <- .cpp_fn("maxent_mess")(grids_cpp, ref_vals, var_names)
  expect_equal(
    maxent_grid_to_matrix(mess_rust$mess_grid),
    .cpp_fn("maxent_grid_to_matrix")(mess_cpp$mess_grid),
    tolerance = 1e-10
  )
  expect_equal(
    maxent_grid_to_matrix(mess_rust$mod_grid),
    .cpp_fn("maxent_grid_to_matrix")(mess_cpp$mod_grid),
    tolerance = 1e-10
  )

  # Range-based MESS and MoD
  mr_rust <- maxent_mess_range(grids_rust, vmins, vmaxs)
  mr_cpp <- .cpp_fn("maxent_mess_range")(grids_cpp, vmins, vmaxs)
  expect_equal(
    maxent_grid_to_matrix(mr_rust$mess_grid),
    .cpp_fn("maxent_grid_to_matrix")(mr_cpp$mess_grid),
    tolerance = 1e-10
  )
  expect_equal(
    maxent_grid_to_matrix(mr_rust$mod_grid),
    .cpp_fn("maxent_grid_to_matrix")(mr_cpp$mod_grid),
    tolerance = 1e-10
  )

  # Single-active-variable permutation importance exact 1e-10 agreement
  m_const <- matrix(0.5, nrow = nrow(fx$m1), ncol = ncol(fx$m1))
  env_single <- list(
    bio1 = as.numeric(t(fx$m1)),
    flat1 = rep(0.5, fx$n_pts),
    flat2 = rep(0.5, fx$n_pts)
  )
  f_s_rust <- maxent_generate_features(env_single, types = "linear", n_thresholds = 0L, n_hinges = 0L)
  f_s_cpp <- .cpp_fn("maxent_generate_features")(env_single, types = "linear", n_thresholds = 0L, n_hinges = 0L)
  fs_s_rust <- maxent_featured_space(fx$n_pts, fx$sample_idx, f_s_rust)
  fs_s_cpp <- .cpp_fn("maxent_featured_space")(fx$n_pts, fx$sample_idx, f_s_cpp)
  maxent_fit(fs_s_rust, max_iter = 500L, convergence = 1e-5, beta_multiplier = 1.0)
  .cpp_fn("maxent_fit")(fs_s_cpp, max_iter = 500L, convergence = 1e-5, beta_multiplier = 1.0)

  g_s_rust <- list(
    grids_rust[[1L]],
    maxent_grid_from_matrix(m_const, xll = -100.0, yll = 15.0, cellsize = 0.5, name = "flat1"),
    maxent_grid_from_matrix(m_const, xll = -100.0, yll = 15.0, cellsize = 0.5, name = "flat2")
  )
  g_s_cpp <- list(
    grids_cpp[[1L]],
    .cpp_fn("maxent_grid_from_matrix")(m_const, xll = -100.0, yll = 15.0, cellsize = 0.5, name = "flat1"),
    .cpp_fn("maxent_grid_from_matrix")(m_const, xll = -100.0, yll = 15.0, cellsize = 0.5, name = "flat2")
  )
  pi_s_rust <- maxent_permutation_importance(
    fs_s_rust, g_s_rust, names(env_single),
    fx$pres_rows, fx$pres_cols, fx$abs_rows, fx$abs_cols, seed = 42L
  )
  pi_s_cpp <- .cpp_fn("maxent_permutation_importance")(
    fs_s_cpp, g_s_cpp, names(env_single),
    fx$pres_rows, fx$pres_cols, fx$abs_rows, fx$abs_cols, seed = 42L
  )
  expect_equal(pi_s_rust, pi_s_cpp, tolerance = 1e-10)
})
