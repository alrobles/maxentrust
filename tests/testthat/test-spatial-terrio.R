test_that("Rust + savvy backend initializes without GDAL and detects terrio when installed", {
  info <- maxentrust_backend_info()
  expected_engine <- if (requireNamespace("terrio", quietly = TRUE)) {
    "rust+savvy+terrio"
  } else {
    "rust+savvy"
  }
  expect_equal(info$engine, expected_engine)
  expect_true(info$gdal_free)
})

test_that("MaxentRaster reads ESRI ASCII golden fixtures and extracts coordinates", {
  bio1_path <- system.file("extdata", "golden", "asym", "bio1.asc", package = "maxentrust")
  bio2_path <- system.file("extdata", "golden", "asym", "bio2.asc", package = "maxentrust")
  skip_if(!nzchar(bio1_path) || !nzchar(bio2_path), "Golden ASC fixtures not installed")

  stack <- maxent_rast(c(bio1_path, bio2_path))
  expect_s3_class(stack, "MaxentRaster")

  inf <- maxent_rast_info(stack)
  expect_equal(inf$nrows, 10L)
  expect_equal(inf$ncols, 10L)
  expect_equal(inf$nlyrs, 2L)
  expect_equal(inf$names, c("bio1", "bio2"))

  vals <- maxent_rast_values(stack)
  expect_equal(dim(vals), c(100L, 2L))
  expect_false(all(is.na(vals)))

  # Center of top-left cell (row 0, col 0)
  cx <- inf$xmin + 0.5 * inf$res[1L]
  cy <- inf$ymax - 0.5 * inf$res[2L]
  pt_vals <- maxent_rast_extract(stack, cbind(cx, cy))
  expect_equal(dim(pt_vals), c(1L, 2L))
  expect_equal(as.numeric(pt_vals[1L, ]), as.numeric(vals[1L, ]), tolerance = 1e-6)
})

test_that("MaxentRaster writes and reloads multi-layer GeoTIFF and single-layer ASC", {
  skip_if(
    !requireNamespace("terrio", quietly = TRUE) && !requireNamespace("terra", quietly = TRUE),
    "Requires terrio or terra for GeoTIFF I/O"
  )
  m <- matrix(c(1.5, 2.5, NA_real_, 4.5, 5.5, 6.5), nrow = 2L, ncol = 3L, byrow = TRUE)
  r <- maxent_rast(m, xmin = -105, ymin = 18, res = 0.25, names = "suitability")
  inf <- maxent_rast_info(r)
  expect_equal(inf$nrows, 2L)
  expect_equal(inf$ncols, 3L)
  expect_equal(inf$xmax, -104.25)
  expect_equal(inf$ymax, 18.5)

  tmp_tif <- tempfile(fileext = ".tif")
  tmp_asc <- tempfile(fileext = ".asc")
  on.exit(unlink(c(tmp_tif, tmp_asc)), add = TRUE)

  maxent_write_rast(r, tmp_tif)
  expect_true(file.exists(tmp_tif))
  r_tif <- maxent_rast(tmp_tif)
  vals_tif <- maxent_rast_values(r_tif)
  expect_equal(as.numeric(vals_tif[, 1L]), c(1.5, 2.5, NA_real_, 4.5, 5.5, 6.5), tolerance = 1e-6)

  maxent_write_rast(r, tmp_asc)
  expect_true(file.exists(tmp_asc))
  r_asc <- maxent_rast(tmp_asc)
  vals_asc <- maxent_rast_values(r_asc)
  expect_equal(as.numeric(vals_asc[, 1L]), c(1.5, 2.5, NA_real_, 4.5, 5.5, 6.5), tolerance = 1e-6)
})

test_that("MaxentRaster interoperates seamlessly with terra::SpatRaster when terra is available", {
  skip_if_not_installed("terra")
  bio1_path <- system.file("extdata", "golden", "asym", "bio1.asc", package = "maxentrust")
  skip_if(!nzchar(bio1_path), "Golden ASC fixture not installed")

  tr_disk <- terra::rast(bio1_path)
  mr_disk <- maxent_rast(tr_disk)
  expect_equal(
    as.numeric(maxent_rast_values(mr_disk)[, 1L]),
    as.numeric(terra::values(tr_disk, mat = TRUE)[, 1L]),
    tolerance = 1e-6
  )

  # In-memory transformed SpatRaster path
  tr_mem <- tr_disk * 2
  mr_mem <- maxent_rast(tr_mem)
  expect_equal(
    as.numeric(maxent_rast_values(mr_mem)[, 1L]),
    as.numeric(terra::values(tr_mem, mat = TRUE)[, 1L]),
    tolerance = 1e-6
  )
})

test_that("maxent_rast_crop subsets multi-layer stacks via pure-Rust window reads", {
  bio1_path <- system.file("extdata", "golden", "asym", "bio1.asc", package = "maxentrust")
  bio2_path <- system.file("extdata", "golden", "asym", "bio2.asc", package = "maxentrust")
  skip_if(!nzchar(bio1_path) || !nzchar(bio2_path), "Golden ASC fixtures not installed")

  stack <- maxent_rast(c(bio1_path, bio2_path))
  cropped <- maxent_rast_crop(stack, c(2, 6, 3, 8))
  expect_s3_class(cropped, "MaxentRaster")

  inf <- maxent_rast_info(cropped)
  expect_equal(inf$nrows, 5L)
  expect_equal(inf$ncols, 4L)
  expect_equal(inf$nlyrs, 2L)
  expect_equal(inf$xmin, 2)
  expect_equal(inf$xmax, 6)
  expect_equal(inf$ymin, 3)
  expect_equal(inf$ymax, 8)

  # Point extraction at (3.5, 6.5) matches full vs cropped raster
  pts <- cbind(c(2.5, 4.5, 5.5), c(7.5, 5.5, 3.5))
  expect_equal(
    maxent_rast_extract(cropped, pts),
    maxent_rast_extract(stack, pts),
    tolerance = 1e-6
  )

  # Cropping with named list and MaxentRaster template also matches
  cropped_list <- maxent_rast_crop(stack, list(xmin = 2, xmax = 6, ymin = 3, ymax = 8))
  cropped_tmpl <- maxent_rast_crop(stack, cropped)
  expect_equal(maxent_rast_values(cropped_list), maxent_rast_values(cropped))
  expect_equal(maxent_rast_values(cropped_tmpl), maxent_rast_values(cropped))

  expect_error(maxent_rast_crop(stack, c(50, 60, 50, 60)), "overlap")
})

test_that("maxent_rast_warp reprojects and resamples via terrio or terra without system GDAL/PROJ when terrio is used", {
  skip_if(
    !requireNamespace("terrio", quietly = TRUE) && !requireNamespace("terra", quietly = TRUE),
    "Requires terrio or terra for CRS warping"
  )
  m <- matrix(seq(10, 88, by = 2), nrow = 5L, ncol = 8L, byrow = TRUE)
  r_geo <- maxent_rast(
    m,
    xmin = -105.0,
    ymin = 19.0,
    res = 0.25,
    crs = "EPSG:4326",
    names = "bio1"
  )

  # Warp WGS84 -> Web Mercator (EPSG:3857)
  r_merc <- maxent_rast_warp(r_geo, crs = "EPSG:3857", res = 25000, method = "bilinear")
  expect_s3_class(r_merc, "MaxentRaster")
  inf_merc <- maxent_rast_info(r_merc)
  expect_gt(inf_merc$nrows, 0L)
  expect_gt(inf_merc$ncols, 0L)
  expect_equal(inf_merc$res, c(25000, 25000))
  expect_equal(inf_merc$names, "bio1")

  # Warp back to EPSG:4326 and verify interior value range is preserved
  r_round <- maxent_rast_warp(r_merc, crs = "EPSG:4326", res = 0.25, method = "nearest")
  vals_round <- maxent_rast_values(r_round)[, 1L]
  valid_round <- vals_round[!is.na(vals_round)]
  expect_gt(length(valid_round), 10L)
  expect_gte(min(valid_round), 10 - 1e-3)
  expect_lte(max(valid_round), 88 + 1e-3)
})

test_that("maxent_rast_cells returns 1-based valid cell indices and coordinate cell indices", {
  m <- matrix(c(10, 20, NA_real_, 40, 50, 60), nrow = 2L, ncol = 3L, byrow = TRUE)
  r <- maxent_rast(m, xmin = 0, ymin = 0, res = 1, names = "env1")

  # All valid finite non-NaN 1-based cell indices (row 1 col 3 = cell 3 is NA)
  valid_cells <- maxent_rast_cells(r)
  expect_identical(valid_cells, c(1L, 2L, 4L, 5L, 6L))

  # Coordinate lookup (cell 1 center = (0.5, 1.5), cell 3 = (2.5, 1.5), cell 6 = (2.5, 0.5), OOB = (-5, -5))
  xy_df <- data.frame(x = c(0.5, 2.5, 2.5, -5.0), y = c(1.5, 1.5, 0.5, -5.0))
  expect_identical(maxent_rast_cells(r, xy_df), c(1L, 3L, 6L, NA_integer_))
  expect_identical(
    maxent_rast_cells(r, as.matrix(xy_df), valid_only = TRUE),
    c(1L, NA_integer_, 6L, NA_integer_)
  )
})

test_that("MaxentRaster interoperates directly with Package: terrio (terrio_rast and terrio_vect)", {
  skip_if_not_installed("terrio")

  m1 <- matrix(seq(10, 24, length.out = 20), nrow = 4L, ncol = 5L, byrow = TRUE)
  m2 <- matrix(seq(500, 1200, length.out = 20), nrow = 4L, ncol = 5L, byrow = TRUE)
  arr <- array(c(m1, m2), dim = c(4L, 5L, 2L))
  tr <- terrio::tr_raster(
    arr,
    ext = c(xmin = -105, ymin = 15, xmax = -100, ymax = 19),
    crs = "EPSG:4326",
    names = c("bio1", "bio12")
  )
  tv <- terrio::tr_vector(
    "POLYGON ((-104 16, -101 16, -101 18, -104 18, -104 16))",
    crs = "EPSG:4326"
  )

  mr <- maxent_rast(tr)
  expect_s3_class(mr, "MaxentRaster")
  expect_equal(maxent_rast_info(mr)$names, c("bio1", "bio12"))

  masked <- maxent_rast_mask(tr, tv, crop = TRUE)
  expect_s3_class(masked, "MaxentRaster")
  expect_lt(maxent_rast_info(masked)$nrows, 4L)

  occ_xy <- cbind(c(-103.5, -102.5, -101.5), c(17.5, 16.5, 17.5))
  cells <- maxent_rast_cells(tr, occ_xy)
  samp_idx <- maxent_raster_sample_indices(tr, cells)
  fs <- maxent_featured_space_from_rast(
    tr,
    sample_indices = samp_idx,
    feature_types = "linear"
  )
  maxent_fit(fs, max_iter = 20L)

  tmp_tif <- tempfile(fileext = ".tif")
  on.exit(unlink(tmp_tif), add = TRUE)
  pred <- maxent_project_rast(fs, tr, scale = "cloglog", filename = tmp_tif)
  expect_false(pred$is_in_memory())
  expect_equal(maxent_rast_info(pred)$names, "cloglog")
  expect_equal(dim(maxent_rast_values(pred)), c(20L, 1L))
})
