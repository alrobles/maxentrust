# Issue #17 (v0.2-A): Cached LazyRaster handles, tile-sorted CRS point extraction,
# true out-of-core f32 GeoTIFF row-strip projection, polygon M-masking & previews.

build_v02a_env_rasters <- function(n_rows = 300L, n_cols = 80L) {
  n_cells <- n_rows * n_cols
  idx <- seq_len(n_cells)
  row_id <- ((idx - 1L) %/% n_cols) + 1L
  col_id <- ((idx - 1L) %% n_cols) + 1L

  bio1 <- 12.0 + 15.0 * (row_id / n_rows) + 3.0 * cos(col_id * 0.2)
  bio12 <- 400.0 + 1400.0 * (col_id / n_cols) + 60.0 * sin(row_id * 0.15)

  # Deterministic NODATA holes
  na_mask <- (row_id %% 37L == 0L) & (col_id %% 19L == 0L)
  bio1[na_mask] <- NA_real_
  bio12[na_mask] <- NA_real_

  mat <- cbind(bio1 = bio1, bio12 = bio12)
  MaxentRaster$from_cells_matrix(
    as.double(mat),
    as.integer(n_rows),
    as.integer(n_cols),
    2L,
    -105.0,
    15.0,
    0.1,
    0.1,
    -9999.0,
    "EPSG:4326",
    c("bio1", "bio12")
  )
}

lonlat_to_mercator <- function(lon, lat) {
  origin_shift <- 20037508.342789244
  mx <- lon * origin_shift / 180.0
  my <- log(tan((90.0 + lat) * pi / 360.0)) / (pi / 180.0)
  my <- my * origin_shift / 180.0
  cbind(mx, my)
}

test_that("LazyRaster handle cache reuses file reader and supports tile-sorted CRS extraction", {
  skip_if(
    !requireNamespace("terrio", quietly = TRUE) && !requireNamespace("terra", quietly = TRUE),
    "Requires terrio or terra for GeoTIFF I/O and CRS transforms"
  )
  r_mem <- build_v02a_env_rasters(n_rows = 160L, n_cols = 140L)
  tif1 <- tempfile(fileext = ".tif")
  tif2 <- tempfile(fileext = ".tif")
  on.exit(unlink(c(tif1, tif2)), add = TRUE)

  # Multi-band GeoTIFF written via terrio and reopened lazily
  maxent_write_rast(r_mem, tif1)
  r_lazy <- maxent_rast(tif1)
  expect_true(r_mem$is_in_memory())
  expect_false(r_lazy$is_in_memory())

  # Repeated row-strip reads reuse cached LazyRaster handle deterministically
  s1 <- maxent_rast_values(r_lazy, row_off = 0L, nrows = 64L)
  s2 <- maxent_rast_values(r_lazy, row_off = 64L, nrows = 64L)
  s3 <- maxent_rast_values(r_lazy, row_off = 128L, nrows = 32L)
  expect_equal(unname(rbind(s1, s2, s3)), unname(maxent_rast_values(r_mem)), tolerance = 1e-10)

  # Scrambled occurrence coordinates across multiple 64x64 blocks + duplicates + OOB
  lons <- c(-92.15, -104.85, -98.35, -104.85, -91.05, -150.0, -96.45)
  lats <- c(16.15, 30.85, 22.45, 30.85, 29.95, 20.0, 18.75)
  pts_wgs84 <- data.frame(x = lons, y = lats)

  ext_mem <- maxent_rast_extract(r_mem, pts_wgs84)
  ext_lazy <- maxent_rast_extract(r_lazy, pts_wgs84)
  expect_equal(unname(ext_lazy), unname(ext_mem), tolerance = 1e-10)
  expect_true(all(is.na(ext_lazy[6L, ])))
  expect_equal(ext_lazy[2L, ], ext_lazy[4L, ])

  # On-the-fly CRS transformation (EPSG:3857 -> EPSG:4326) during point extraction
  pts_3857 <- lonlat_to_mercator(lons, lats)
  ext_3857 <- maxent_rast_extract(r_lazy, pts_3857, xy_crs = "EPSG:3857")
  expect_equal(ext_3857, ext_lazy, tolerance = 1e-7)
})

test_that("Out-of-core f32 GeoTIFF row-strip projection matches in-memory projection", {
  skip_if(
    !requireNamespace("terrio", quietly = TRUE) && !requireNamespace("terra", quietly = TRUE),
    "Requires terrio or terra for GeoTIFF I/O"
  )
  # >256 rows exercises multi-strip GeoTiffWriter streaming (DEFAULT_TERRIO_STRIP_ROWS = 256)
  r_mem <- build_v02a_env_rasters(n_rows = 310L, n_cols = 40L)
  env_b1 <- tempfile(pattern = "bio1_", fileext = ".tif")
  env_b12 <- tempfile(pattern = "bio12_", fileext = ".tif")
  out_clog <- tempfile(fileext = ".tif")
  out_raw <- tempfile(fileext = ".tiff")
  out_asc <- tempfile(fileext = ".asc")
  on.exit(unlink(c(env_b1, env_b12, out_clog, out_raw, out_asc)), add = TRUE)

  vals <- maxent_rast_values(r_mem)
  r_b1 <- MaxentRaster$from_cells_matrix(
    as.double(vals[, 1L]), 310L, 40L, 1L, -105.0, 15.0, 0.1, 0.1, -9999.0, "EPSG:4326", "bio1"
  )
  r_b12 <- MaxentRaster$from_cells_matrix(
    as.double(vals[, 2L]), 310L, 40L, 1L, -105.0, 15.0, 0.1, 0.1, -9999.0, "EPSG:4326", "bio12"
  )
  maxent_write_rast(r_b1, env_b1)
  maxent_write_rast(r_b12, env_b12)

  stack_lazy <- maxent_rast(c(env_b1, env_b12))
  # Rename layer stems back to canonical variable names
  inf <- maxent_rast_info(stack_lazy)
  expect_false(stack_lazy$is_in_memory())

  # Fit directly on r_mem (named bio1, bio12)
  sample_idx <- c(5L, 42L, 180L, 512L, 1024L, 2500L, 6000L, 9500L)
  fs <- maxent_featured_space_from_rast(
    rast = r_mem,
    sample_indices = sample_idx,
    feature_types = c("linear", "quadratic", "hinge"),
    n_hinges = 8L
  )
  fit_res <- maxent_fit(fs, max_iter = 40L)
  expect_gt(fit_res$iterations, 0L)

  pred_mem <- maxent_project_rast(fs, r_mem, scale = "cloglog")
  pred_tif <- maxent_project_rast(fs, r_mem, scale = "cloglog", filename = out_clog)
  expect_true(file.exists(out_clog))
  expect_true(pred_mem$is_in_memory())
  expect_false(pred_tif$is_in_memory())
  expect_equal(maxent_rast_info(pred_tif)$names, "cloglog")

  v_mem <- maxent_rast_values(pred_mem)[, 1L]
  v_tif <- maxent_rast_values(pred_tif)[, 1L]
  expect_identical(is.na(v_tif), is.na(v_mem))
  expect_equal(v_tif, v_mem, tolerance = 1e-6)

  # Verify .tiff extension and raw scale + .asc fallback
  pred_raw_mem <- maxent_project_rast(fs, r_mem, scale = "raw")
  pred_raw_tif <- maxent_project_rast(fs, r_mem, scale = "raw", filename = out_raw)
  expect_false(pred_raw_tif$is_in_memory())
  expect_equal(
    maxent_rast_values(pred_raw_tif)[, 1L],
    maxent_rast_values(pred_raw_mem)[, 1L],
    tolerance = 1e-6
  )

  pred_asc <- maxent_project_rast(fs, r_mem, scale = "logistic", filename = out_asc)
  expect_true(file.exists(out_asc))
  expect_equal(
    maxent_rast_values(pred_asc)[, 1L],
    maxent_rast_values(maxent_project_rast(fs, r_mem, scale = "logistic"))[, 1L],
    tolerance = 1e-6
  )
})

test_that("maxent_rast_mask clips and masks accessible area M from WKT, GeoJSON, files, and cross-CRS", {
  skip_if(
    !requireNamespace("terrio", quietly = TRUE) && !requireNamespace("terra", quietly = TRUE),
    "Requires terrio or terra for vector masking"
  )
  r_mem <- build_v02a_env_rasters(n_rows = 40L, n_cols = 50L)
  tif_path <- tempfile(fileext = ".tif")
  geojson_path <- tempfile(fileext = ".geojson")
  proj_tif <- tempfile(fileext = ".tif")
  on.exit(unlink(c(tif_path, geojson_path, proj_tif)), add = TRUE)

  maxent_write_rast(r_mem, tif_path)
  r_lazy <- maxent_rast(tif_path)

  # Raster extent is [-105, -100] x [15, 19] (res = 0.1)
  wkt_tri <- "POLYGON ((-104.0 16.0, -101.0 16.0, -104.0 18.0, -104.0 16.0))"

  m_crop <- maxent_rast_mask(r_lazy, wkt_tri, crop = TRUE, touches = FALSE)
  m_nocrop <- maxent_rast_mask(r_lazy, wkt_tri, crop = FALSE, touches = FALSE)
  m_touch <- maxent_rast_mask(r_lazy, wkt_tri, crop = TRUE, touches = TRUE)

  inf_crop <- maxent_rast_info(m_crop)
  inf_full <- maxent_rast_info(m_nocrop)
  expect_lt(inf_crop$nrows, inf_full$nrows)
  expect_lt(inf_crop$ncols, inf_full$ncols)
  expect_equal(inf_crop$xmin, -104.0, tolerance = 1e-9)
  expect_equal(inf_crop$xmax, -101.0, tolerance = 1e-9)
  expect_equal(inf_crop$ymin, 16.0, tolerance = 1e-9)
  expect_equal(inf_crop$ymax, 18.0, tolerance = 1e-9)

  # Same number of valid cells inside M whether cropped or uncropped
  n_valid_crop <- length(maxent_rast_cells(m_crop))
  n_valid_full <- length(maxent_rast_cells(m_nocrop))
  n_valid_touch <- length(maxent_rast_cells(m_touch))
  expect_gt(n_valid_crop, 0L)
  expect_equal(n_valid_crop, n_valid_full)
  expect_gte(n_valid_touch, n_valid_crop)

  # Inline GeoJSON and on-disk .geojson file produce identical M-masked stacks
  geojson_str <- paste0(
    '{"type":"FeatureCollection","features":[{"type":"Feature","properties":{},',
    '"geometry":{"type":"Polygon","coordinates":[[[-104.0,16.0],[-101.0,16.0],[-104.0,18.0],[-104.0,16.0]]]}}]}'
  )
  writeLines(geojson_str, geojson_path)

  m_gjson_inline <- maxent_rast_mask(r_lazy, geojson_str, crop = TRUE)
  m_gjson_file <- maxent_rast_mask(r_lazy, geojson_path, crop = TRUE)
  expect_equal(maxent_rast_values(m_gjson_inline), maxent_rast_values(m_crop))
  expect_equal(maxent_rast_values(m_gjson_file), maxent_rast_values(m_crop))

  # Cross-CRS polygon reprojection (polygon in EPSG:3857 -> raster in EPSG:4326)
  ring_ll <- rbind(
    c(-104.0, 16.0),
    c(-101.0, 16.0),
    c(-104.0, 18.0),
    c(-104.0, 16.0)
  )
  ring_3857 <- lonlat_to_mercator(ring_ll[, 1L], ring_ll[, 2L])
  coords_txt <- paste(sprintf("%.6f %.6f", ring_3857[, 1L], ring_3857[, 2L]), collapse = ", ")
  wkt_3857 <- sprintf("POLYGON ((%s))", coords_txt)

  m_reproj <- maxent_rast_mask(r_lazy, wkt_3857, crs = "EPSG:3857", crop = TRUE)
  expect_equal(maxent_rast_values(m_reproj), maxent_rast_values(m_crop), tolerance = 1e-8)

  # End-to-end BAM M-calibration + streaming GeoTIFF projection
  fs_m <- maxent_featured_space_from_rast(
    rast = r_mem |> maxent_rast_mask(wkt_tri),
    sample_indices = c(1L, 5L, 12L, 25L, 40L),
    feature_types = c("linear", "quadratic")
  )
  maxent_fit(fs_m, max_iter = 30L)
  pred_m <- maxent_project_rast(fs_m, r_mem |> maxent_rast_mask(wkt_tri), filename = proj_tif)
  expect_false(pred_m$is_in_memory())
  expect_equal(length(maxent_rast_cells(pred_m)), n_valid_crop)

  # Disjoint polygon errors cleanly
  expect_error(
    maxent_rast_mask(r_lazy, "POLYGON ((10 10, 12 10, 12 12, 10 12, 10 10))"),
    "overlap"
  )
})

test_that("maxent_rast_preview generates aspect-preserving overview thumbnails", {
  skip_if(
    !requireNamespace("terrio", quietly = TRUE) && !requireNamespace("terra", quietly = TRUE),
    "Requires terrio or terra for GeoTIFF I/O"
  )
  r_mem <- build_v02a_env_rasters(n_rows = 120L, n_cols = 240L)
  tif_path <- tempfile(fileext = ".tif")
  on.exit(unlink(tif_path), add = TRUE)
  maxent_write_rast(r_mem, tif_path)
  r_lazy <- maxent_rast(tif_path)

  prev <- maxent_rast_preview(r_lazy, max_dim = 48L, method = "bilinear")
  expect_s3_class(prev, "MaxentRaster")
  inf_orig <- maxent_rast_info(r_lazy)
  inf_prev <- maxent_rast_info(prev)

  expect_equal(inf_prev$ncols, 48L)
  expect_equal(inf_prev$nrows, 24L)
  expect_equal(inf_prev$nlyrs, 2L)
  expect_equal(inf_prev$xmin, inf_orig$xmin, tolerance = 1e-9)
  expect_equal(inf_prev$xmax, inf_orig$xmax, tolerance = 1e-9)
  expect_equal(inf_prev$ymin, inf_orig$ymin, tolerance = 1e-9)
  expect_equal(inf_prev$ymax, inf_orig$ymax, tolerance = 1e-9)
  expect_equal(inf_prev$names, inf_orig$names)

  # Rasters already <= max_dim retain native dimensions
  prev_native <- maxent_rast_preview(prev, max_dim = 256L, method = "nearest")
  expect_equal(maxent_rast_info(prev_native)$ncols, 48L)
  expect_equal(maxent_rast_info(prev_native)$nrows, 24L)

  expect_error(maxent_rast_preview(r_lazy, max_dim = 0L), "max_dim")
})

test_that("maxent_rast_mask and maxent_rast_extract interoperate with terra::SpatVector when available", {
  skip_if_not_installed("terra")
  r_mem <- build_v02a_env_rasters(n_rows = 30L, n_cols = 30L)

  wkt_poly <- "POLYGON ((-104.5 15.5, -102.5 15.5, -102.5 17.5, -104.5 17.5, -104.5 15.5))"
  sv_poly <- terra::vect(wkt_poly, crs = "EPSG:4326")
  sv_poly_3857 <- terra::project(sv_poly, "EPSG:3857")

  m_wkt <- maxent_rast_mask(r_mem, wkt_poly)
  m_sv <- maxent_rast_mask(r_mem, sv_poly)
  m_sv_3857 <- maxent_rast_mask(r_mem, sv_poly_3857)
  expect_equal(maxent_rast_values(m_sv), maxent_rast_values(m_wkt))
  expect_equal(maxent_rast_values(m_sv_3857), maxent_rast_values(m_wkt), tolerance = 1e-7)

  pts_mat <- cbind(c(-104.25, -103.15), c(16.25, 17.15))
  sv_pts <- terra::vect(pts_mat, type = "points", crs = "EPSG:4326")
  sv_pts_3857 <- terra::project(sv_pts, "EPSG:3857")
  expect_equal(maxent_rast_extract(r_mem, sv_pts), maxent_rast_extract(r_mem, pts_mat))
  expect_equal(
    maxent_rast_extract(r_mem, sv_pts_3857),
    maxent_rast_extract(r_mem, pts_mat),
    tolerance = 1e-7
  )
})
