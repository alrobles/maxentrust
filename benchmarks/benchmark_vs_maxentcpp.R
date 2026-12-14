#!/usr/bin/env Rscript
# Reproducible Head-to-Head Benchmark: maxentrust vs maxentcpp (and maxnet)
#
# Usage (after installing maxentrust and maxentcpp into R_LIBS):
#   Rscript benchmarks/benchmark_vs_maxentcpp.R

suppressPackageStartupMessages({
  library(maxentrust)
})

if (!requireNamespace("maxentcpp", quietly = TRUE)) {
  stop("Package 'maxentcpp' must be installed in .libPaths() to run head-to-head benchmarks.")
}
has_maxnet <- requireNamespace("maxnet", quietly = TRUE)
has_terra <- requireNamespace("terra", quietly = TRUE)

time_reps_ms <- function(n_reps, expr_fn, inner_loops = 1L) {
  # One warm-up evaluation outside timing
  invisible(expr_fn())
  gc(verbose = FALSE)
  times <- numeric(n_reps)
  for (i in seq_len(n_reps)) {
    t0 <- Sys.time()
    for (k in seq_len(inner_loops)) {
      invisible(expr_fn())
    }
    t1 <- Sys.time()
    times[i] <- (as.numeric(difftime(t1, t0, units = "secs")) * 1000.0) / inner_loops
  }
  list(
    median_ms = stats::median(times),
    mean_ms = mean(times),
    min_ms = min(times),
    iqr_ms = stats::IQR(times)
  )
}

load_abeillia_matrices <- function() {
  stack_path <- system.file("extdata", "stack_1_12_crop.rds", package = "maxentrust")
  if (!nzchar(stack_path)) {
    stop("Bundled extdata/stack_1_12_crop.rds not found in installed maxentrust.")
  }
  packed <- readRDS(stack_path)
  if (has_terra && exists("unwrap", envir = asNamespace("terra"))) {
    r <- terra::unwrap(packed)
    nr <- terra::nrow(r)
    nc <- terra::ncol(r)
    ext <- as.vector(terra::ext(r))
    cs <- terra::res(r)[1L]
    v <- terra::values(r, mat = TRUE)
    m1 <- matrix(v[, 1L], nrow = nr, ncol = nc, byrow = TRUE)
    m2 <- matrix(v[, 2L], nrow = nr, ncol = nc, byrow = TRUE)
    xll <- ext[1L]
    yll <- ext[3L]
  } else {
    def <- methods::slot(packed, "definition")
    vals <- methods::slot(packed, "values")
    nr <- as.integer(def[1L])
    nc <- as.integer(def[2L])
    xll <- as.numeric(def[4L])
    yll <- as.numeric(def[6L])
    cs <- (as.numeric(def[5L]) - xll) / nc
    m1 <- matrix(vals[, 1L], nrow = nr, ncol = nc, byrow = TRUE)
    m2 <- matrix(vals[, 2L], nrow = nr, ncol = nc, byrow = TRUE)
  }
  m1[is.nan(m1)] <- NA_real_
  m2[is.nan(m2)] <- NA_real_

  env_e <- new.env(parent = emptyenv())
  utils::data("example_occ_df", package = "maxentrust", envir = env_e)
  occ_df <- env_e$example_occ_df

  list(
    m1 = m1,
    m2 = m2,
    nrows = nr,
    ncols = nc,
    xll = xll,
    yll = yll,
    cellsize = cs,
    occ_df = occ_df
  )
}

cat("=== System & Runtime Environment ===\n")
cat(sprintf("R version     : %s\n", R.version.string))
cat(sprintf("Platform      : %s (%s)\n", R.version$platform, Sys.info()[["sysname"]]))
cat(sprintf("maxentrust    : %s\n", as.character(utils::packageVersion("maxentrust"))))
cat(sprintf("maxentcpp     : %s\n", as.character(utils::packageVersion("maxentcpp"))))
cat(sprintf(
  "maxnet        : %s\n",
  if (has_maxnet) as.character(utils::packageVersion("maxnet")) else "not installed"
))
cat("\n")

# =============================================================================
# 1. Empirical Abeillia abeillei SDM Fit (LQH features, 50 reps)
# =============================================================================
ab <- load_abeillia_matrices()

g1_rust <- maxentrust::maxent_grid_from_matrix(
  ab$m1, xll = ab$xll, yll = ab$yll, cellsize = ab$cellsize, name = "bio1"
)
g2_rust <- maxentrust::maxent_grid_from_matrix(
  ab$m2, xll = ab$xll, yll = ab$yll, cellsize = ab$cellsize, name = "bio12"
)
g1_cpp <- maxentcpp::maxent_grid_from_matrix(
  ab$m1, xll = ab$xll, yll = ab$yll, cellsize = ab$cellsize, name = "bio1"
)
g2_cpp <- maxentcpp::maxent_grid_from_matrix(
  ab$m2, xll = ab$xll, yll = ab$yll, cellsize = ab$cellsize, name = "bio12"
)

dim_rust <- maxentrust::maxent_dimension(
  nrows = ab$nrows, ncols = ab$ncols, xll = ab$xll, yll = ab$yll, cellsize = ab$cellsize
)
occ_ab <- maxentrust::maxent_read_occurrences(
  ab$occ_df, dim_rust, lon_col = "long", lat_col = "lat"
)
bg_ab <- maxentrust::maxent_background_indices(g1_rust, n = 10000L, seed = 42L)

all_rows <- c(bg_ab$rows, occ_ab$rows)
all_cols <- c(bg_ab$cols, occ_ab$cols)
b1_all <- maxentrust::grid_get_values_batch(g1_rust, all_rows, all_cols)
b2_all <- maxentrust::grid_get_values_batch(g2_rust, all_rows, all_cols)
valid_ab <- is.finite(b1_all) & is.finite(b2_all)

n_bg_raw <- length(bg_ab$rows)
is_pres_raw <- c(rep(FALSE, n_bg_raw), rep(TRUE, length(occ_ab$rows)))
is_pres_ab <- is_pres_raw[valid_ab]
env_ab <- list(bio1 = b1_all[valid_ab], bio12 = b2_all[valid_ab])
n_total_ab <- length(env_ab$bio1)
sample_idx_ab <- which(is_pres_ab) - 1L

run_ab_rust <- function() {
  feats <- maxentrust::maxent_generate_features(
    env_ab, types = c("linear", "quadratic", "hinge"), n_hinges = 15L
  )
  fs <- maxentrust::maxent_featured_space(n_total_ab, sample_idx_ab, feats)
  fit <- maxentrust::maxent_fit(fs, max_iter = 500L, convergence = 1e-5, beta_multiplier = 1.0)
  list(fs = fs, feats = feats, fit = fit)
}

run_ab_cpp <- function() {
  feats <- maxentcpp::maxent_generate_features(
    env_ab, types = c("linear", "quadratic", "hinge"), n_hinges = 15L
  )
  fs <- maxentcpp::maxent_featured_space(n_total_ab, sample_idx_ab, feats)
  fit <- maxentcpp::maxent_fit(fs, max_iter = 500L, convergence = 1e-5, beta_multiplier = 1.0)
  list(fs = fs, feats = feats, fit = fit)
}

t_ab_rust <- time_reps_ms(50L, run_ab_rust)
t_ab_cpp <- time_reps_ms(50L, run_ab_cpp)
t_ab_maxnet <- if (has_maxnet) {
  ab_df <- as.data.frame(env_ab)
  p_vec <- as.integer(is_pres_ab)
  f_mn <- maxnet::maxnet.formula(p_vec, ab_df, classes = "lqh")
  time_reps_ms(50L, function() maxnet::maxnet(p_vec, ab_df, f = f_mn))
} else {
  NULL
}

m_ab_rust <- run_ab_rust()
m_ab_cpp <- run_ab_cpp()

lam_ab_rust <- vapply(
  m_ab_rust$feats, function(f) maxentrust::maxent_feature_info(f)$lambda, numeric(1)
)
lam_ab_cpp <- vapply(
  m_ab_cpp$feats, function(f) maxentcpp::maxent_feature_info(f)$lambda, numeric(1)
)
set.seed(101L)
feat_mat_ab <- matrix(stats::runif(200L * length(m_ab_rust$feats)),
                      nrow = 200L, ncol = length(m_ab_rust$feats))
pred_ab_rust <- maxentrust::maxent_predict_model(m_ab_rust$fs, feat_mat_ab)
pred_ab_cpp <- maxentcpp::maxent_predict_model(m_ab_cpp$fs, feat_mat_ab)

# =============================================================================
# 2. Medium-Scale Synthetic Benchmark (N = 10,000 bg, m = 150 pres, K = 6, LQPH, 20 reps)
# =============================================================================
set.seed(202607L)
n_bg_syn <- 10000L
n_pres_syn <- 150L
n_tot_syn <- n_bg_syn + n_pres_syn
k_vars <- 6L

syn_mat <- matrix(stats::runif(n_tot_syn * k_vars, min = -2.0, max = 2.0),
                  nrow = n_tot_syn, ncol = k_vars)
colnames(syn_mat) <- paste0("var", seq_len(k_vars))

# Shift presence rows along a realistic nonlinear ecological niche
pres_rows_syn <- seq.int(n_bg_syn + 1L, n_tot_syn)
syn_mat[pres_rows_syn, 1L] <- stats::rnorm(n_pres_syn, mean = 0.75, sd = 0.45)
syn_mat[pres_rows_syn, 2L] <- stats::rnorm(n_pres_syn, mean = -0.50, sd = 0.50)
syn_mat[pres_rows_syn, 3L] <- 0.5 * syn_mat[pres_rows_syn, 1L] + stats::rnorm(n_pres_syn, sd = 0.35)

env_syn <- lapply(seq_len(k_vars), function(j) syn_mat[, j])
names(env_syn) <- colnames(syn_mat)
sample_idx_syn <- pres_rows_syn - 1L

run_syn_rust <- function() {
  feats <- maxentrust::maxent_generate_features(
    env_syn, types = c("linear", "quadratic", "product", "hinge"), n_hinges = 15L
  )
  fs <- maxentrust::maxent_featured_space(n_tot_syn, sample_idx_syn, feats)
  fit <- maxentrust::maxent_fit(fs, max_iter = 500L, convergence = 1e-5, beta_multiplier = 1.0)
  list(fs = fs, feats = feats, fit = fit)
}

run_syn_cpp <- function() {
  feats <- maxentcpp::maxent_generate_features(
    env_syn, types = c("linear", "quadratic", "product", "hinge"), n_hinges = 15L
  )
  fs <- maxentcpp::maxent_featured_space(n_tot_syn, sample_idx_syn, feats)
  fit <- maxentcpp::maxent_fit(fs, max_iter = 500L, convergence = 1e-5, beta_multiplier = 1.0)
  list(fs = fs, feats = feats, fit = fit)
}

t_syn_rust <- time_reps_ms(20L, run_syn_rust)
t_syn_cpp <- time_reps_ms(20L, run_syn_cpp)
t_syn_maxnet <- if (has_maxnet) {
  syn_df <- as.data.frame(env_syn)
  p_syn <- c(rep(0L, n_bg_syn), rep(1L, n_pres_syn))
  f_syn <- maxnet::maxnet.formula(p_syn, syn_df, classes = "lqph")
  time_reps_ms(20L, function() maxnet::maxnet(p_syn, syn_df, f = f_syn))
} else {
  NULL
}

m_syn_rust <- run_syn_rust()
m_syn_cpp <- run_syn_cpp()

lam_syn_rust <- vapply(
  m_syn_rust$feats, function(f) maxentrust::maxent_feature_info(f)$lambda, numeric(1)
)
lam_syn_cpp <- vapply(
  m_syn_cpp$feats, function(f) maxentcpp::maxent_feature_info(f)$lambda, numeric(1)
)
set.seed(202L)
feat_mat_syn <- matrix(stats::runif(200L * length(m_syn_rust$feats)),
                       nrow = 200L, ncol = length(m_syn_rust$feats))
pred_syn_rust <- maxentrust::maxent_predict_model(m_syn_rust$fs, feat_mat_syn)
pred_syn_cpp <- maxentcpp::maxent_predict_model(m_syn_cpp$fs, feat_mat_syn)

# =============================================================================
# 3. Spatial Projection (cloglog), MESS, and Raster Read/Write (30 reps)
# =============================================================================
ab_vars <- c("bio1", "bio12")
grids_ab_rust <- list(g1_rust, g2_rust)
grids_ab_cpp <- list(g1_cpp, g2_cpp)

t_proj_rust <- time_reps_ms(30L, function() {
  maxentrust::maxent_project_cloglog(m_ab_rust$fs, grids_ab_rust, ab_vars)
}, inner_loops = 5L)
t_proj_cpp <- time_reps_ms(30L, function() {
  maxentcpp::maxent_project_cloglog(m_ab_cpp$fs, grids_ab_cpp, ab_vars)
}, inner_loops = 5L)

tmp_rast_dir <- tempfile(pattern = "bench_terrio_dir_")
dir.create(tmp_rast_dir, recursive = TRUE)
tif_b1 <- file.path(tmp_rast_dir, "bio1.tif")
tif_b2 <- file.path(tmp_rast_dir, "bio12.tif")
maxentrust::maxent_write_rast(maxentrust::maxent_rast(g1_rust, names = "bio1"), tif_b1)
maxentrust::maxent_write_rast(maxentrust::maxent_rast(g2_rust, names = "bio12"), tif_b2)
rast_ab <- maxentrust::maxent_rast(c(tif_b1, tif_b2))
t_proj_terrio <- time_reps_ms(30L, function() {
  maxentrust::maxent_project_rast(m_ab_rust$fs, rast_ab, scale = "cloglog")
}, inner_loops = 5L)

proj_mat_rust <- maxentrust::maxent_grid_to_matrix(
  maxentrust::maxent_project_cloglog(m_ab_rust$fs, grids_ab_rust, ab_vars)
)
proj_mat_cpp <- maxentcpp::maxent_grid_to_matrix(
  maxentcpp::maxent_project_cloglog(m_ab_cpp$fs, grids_ab_cpp, ab_vars)
)

ref_ab <- list(
  env_ab$bio1[is_pres_ab],
  env_ab$bio12[is_pres_ab]
)
t_mess_rust <- time_reps_ms(30L, function() {
  maxentrust::maxent_mess(grids_ab_rust, ref_ab, ab_vars)
}, inner_loops = 5L)
t_mess_cpp <- time_reps_ms(30L, function() {
  maxentcpp::maxent_mess(grids_ab_cpp, ref_ab, ab_vars)
}, inner_loops = 5L)

mess_mat_rust <- maxentrust::maxent_grid_to_matrix(
  maxentrust::maxent_mess(grids_ab_rust, ref_ab, ab_vars)$mess_grid
)
mess_mat_cpp <- maxentcpp::maxent_grid_to_matrix(
  maxentcpp::maxent_mess(grids_ab_cpp, ref_ab, ab_vars)$mess_grid
)

asc_rust_file <- tempfile(pattern = "bench_rust_", fileext = ".asc")
asc_cpp_file <- tempfile(pattern = "bench_cpp_", fileext = ".asc")
tif_terrio_file <- tempfile(pattern = "bench_terrio_", fileext = ".tif")
on.exit(unlink(c(tmp_rast_dir, asc_rust_file, asc_cpp_file, tif_terrio_file), recursive = TRUE), add = TRUE)

t_asc_write_rust <- time_reps_ms(20L, function() {
  maxentrust::maxent_write_asc(g1_rust, asc_rust_file)
}, inner_loops = 5L)
t_asc_write_cpp <- time_reps_ms(20L, function() {
  maxentcpp::maxent_write_asc(g1_cpp, asc_cpp_file)
}, inner_loops = 5L)
t_asc_read_rust <- time_reps_ms(20L, function() {
  maxentrust::maxent_read_asc(asc_rust_file)
}, inner_loops = 5L)
t_asc_read_cpp <- time_reps_ms(20L, function() {
  maxentcpp::maxent_read_asc(asc_cpp_file)
}, inner_loops = 5L)
t_tif_write_terrio <- time_reps_ms(20L, function() {
  maxentrust::maxent_write_rast(rast_ab, tif_terrio_file)
}, inner_loops = 5L)
t_tif_read_terrio <- time_reps_ms(20L, function() {
  r <- maxentrust::maxent_rast(tif_terrio_file)
  maxentrust::maxent_rast_values(r)
}, inner_loops = 5L)

# =============================================================================
# 4. Print Structured Benchmark Summary
# =============================================================================
cat("=== Table 1: Model Training & Spatial Operations (Median ms) ===\n")
fmt_row <- function(label, tr, tc, tm = NULL) {
  spd <- tc$median_ms / tr$median_ms
  mn_str <- if (!is.null(tm)) sprintf("%.2f", tm$median_ms) else "N/A"
  cat(sprintf(
    "%-46s | rust=%8.2f ms | cpp=%8.2f ms | speedup=%5.2fx | maxnet=%s ms\n",
    label, tr$median_ms, tc$median_ms, spd, mn_str
  ))
}

fmt_row(
  sprintf("1. Empirical Abeillia LQH (N=%d, F=%d, 50x)", n_total_ab, length(m_ab_rust$feats)),
  t_ab_rust, t_ab_cpp, t_ab_maxnet
)
fmt_row(
  sprintf("2. Synthetic LQPH (N=%d, K=6, F=%d, 20x)", n_tot_syn, length(m_syn_rust$feats)),
  t_syn_rust, t_syn_cpp, t_syn_maxnet
)
fmt_row(
  sprintf("3a. Spatial cloglog GridFloat (%dx%d, 30x)", ab$nrows, ab$ncols),
  t_proj_rust, t_proj_cpp
)
cat(sprintf(
  "%-46s | rust=%8.2f ms (terrio MaxentRaster streaming)\n",
  sprintf("3b. Spatial cloglog MaxentRaster (%dx%d, 30x)", ab$nrows, ab$ncols),
  t_proj_terrio$median_ms
))
fmt_row(
  sprintf("3c. Empirical CDF MESS + MoD (%dx%d, 30x)", ab$nrows, ab$ncols),
  t_mess_rust, t_mess_cpp
)
fmt_row("3d. ESRI ASCII (.asc) write (20x)", t_asc_write_rust, t_asc_write_cpp)
fmt_row("3e. ESRI ASCII (.asc) read (20x)", t_asc_read_rust, t_asc_read_cpp)
cat(sprintf(
  "%-46s | write=%7.2f ms | read+values=%7.2f ms\n",
  "3f. GDAL-free terrio 2-band GeoTIFF I/O (20x)",
  t_tif_write_terrio$median_ms, t_tif_read_terrio$median_ms
))

cat("\n=== Table 2: Numerical Equivalence Discrepancies (maxentrust vs maxentcpp) ===\n")
max_abs_diff <- function(a, b) {
  ok <- is.finite(a) & is.finite(b)
  max(abs(a[ok] - b[ok]))
}
cat(sprintf("Empirical Abeillia max(|lambda_rust - lambda_cpp|)    : %.3e\n",
            max_abs_diff(lam_ab_rust, lam_ab_cpp)))
cat(sprintf("Empirical Abeillia |loss_rust - loss_cpp|             : %.3e\n",
            abs(m_ab_rust$fit$loss - m_ab_cpp$fit$loss)))
cat(sprintf("Empirical Abeillia |entropy_rust - entropy_cpp|       : %.3e\n",
            abs(m_ab_rust$fit$entropy - m_ab_cpp$fit$entropy)))
cat(sprintf("Empirical Abeillia max(|pred64_rust - pred64_cpp|)    : %.3e\n",
            max_abs_diff(pred_ab_rust, pred_ab_cpp)))
cat(sprintf("Empirical Abeillia max(|grid32_rust - grid32_cpp|)    : %.3e\n",
            max_abs_diff(proj_mat_rust, proj_mat_cpp)))
cat(sprintf("Empirical Abeillia max(|mess_rust - mess_cpp|)        : %.3e\n",
            max_abs_diff(mess_mat_rust, mess_mat_cpp)))
cat(sprintf("Synthetic LQPH     max(|lambda_rust - lambda_cpp|)    : %.3e\n",
            max_abs_diff(lam_syn_rust, lam_syn_cpp)))
cat(sprintf("Synthetic LQPH     |loss_rust - loss_cpp|             : %.3e\n",
            abs(m_syn_rust$fit$loss - m_syn_cpp$fit$loss)))
cat(sprintf("Synthetic LQPH     |entropy_rust - entropy_cpp|       : %.3e\n",
            abs(m_syn_rust$fit$entropy - m_syn_cpp$fit$entropy)))
cat(sprintf("Synthetic LQPH     max(|pred64_rust - pred64_cpp|)    : %.3e\n",
            max_abs_diff(pred_syn_rust, pred_syn_cpp)))
