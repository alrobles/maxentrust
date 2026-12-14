test_that("maxent_grid_from_terra creates grid from SpatRaster", {
  skip_if_no_proj()

  r <- terra::rast(
    xmin = -120, xmax = -116,
    ymin = 35, ymax = 40, res = 1,
    crs = "EPSG:4326"
  )
  terra::values(r) <- seq_len(terra::nrow(r) * terra::ncol(r))
  names(r) <- "test_layer"

  g <- maxent_grid_from_terra(r)
  info <- maxent_grid_info(g)

  expect_equal(info$nrows, 5)
  expect_equal(info$ncols, 4)
  expect_equal(info$xll, -120)
  expect_equal(info$yll, 35)
  expect_equal(info$cellsize, 1.0)
  expect_equal(info$name, "test_layer")
  expect_equal(info$count_data, 20)
})

test_that("maxent_grid_to_terra creates SpatRaster from grid", {
  skip_if_no_proj()

  mat <- matrix(c(1, 2, 3, 4, NA, 6), nrow = 2, byrow = TRUE)
  g <- maxent_grid_from_matrix(
    mat, xll = -120, yll = 35,
    cellsize = 0.5, name = "bio1"
  )

  r <- maxent_grid_to_terra(g)

  expect_true(inherits(r, "SpatRaster"))
  expect_equal(terra::nrow(r), 2)
  expect_equal(terra::ncol(r), 3)
  expect_equal(names(r), "bio1")

  e <- terra::ext(r)
  expect_equal(as.numeric(e[1]), -120)
  expect_equal(as.numeric(e[2]), -118.5)
  expect_equal(as.numeric(e[3]), 35)
  expect_equal(as.numeric(e[4]), 36)

  vals <- terra::as.matrix(r, wide = TRUE)
  expect_equal(vals[1, 1], 1)
  expect_equal(vals[1, 3], 3)
  expect_equal(vals[2, 3], 6)
  expect_true(is.na(vals[2, 2]))
})

test_that("terra round-trip preserves values", {
  skip_if_no_proj()

  r_orig <- terra::rast(
    nrows = 3, ncols = 4,
    xmin = 0, xmax = 4,
    ymin = 0, ymax = 3,
    crs = "EPSG:4326"
  )
  vals <- c(1.5, 2.5, NA, 4.5, 5.5, 6.5, 7.5, 8.5, 9.5, 10.5, 11.5, 12.5)
  terra::values(r_orig) <- vals
  names(r_orig) <- "roundtrip"

  g <- maxent_grid_from_terra(r_orig)
  r_back <- maxent_grid_to_terra(g)

  mat_orig <- terra::as.matrix(r_orig, wide = TRUE)
  mat_back <- terra::as.matrix(r_back, wide = TRUE)

  for (i in 1:3) {
    for (j in 1:4) {
      if (is.na(mat_orig[i, j])) {
        expect_true(is.na(mat_back[i, j]))
      } else {
        expect_equal(mat_back[i, j], mat_orig[i, j], tolerance = 1e-5)
      }
    }
  }
})

test_that("maxent_grid_from_terra rejects multi-layer raster", {
  skip_if_no_terra()

  r <- terra::rast(
    nrows = 2, ncols = 2, nlyr = 2,
    xmin = 0, xmax = 2, ymin = 0, ymax = 2
  )
  terra::values(r) <- 1:8

  expect_error(maxent_grid_from_terra(r), "exactly one layer")
})

test_that("maxent_grid_from_terra rejects non-SpatRaster", {
  expect_error(
    maxent_grid_from_terra(matrix(1:4, 2, 2)),
    "SpatRaster"
  )
})

test_that("maxent_grid_from_terra and maxent_rast interoperate without terra", {
  mat <- matrix(c(2.0, 4.0, NA, 8.0), nrow = 2, ncol = 2, byrow = TRUE)
  mr <- maxent_rast(mat, xmin = -110, ymin = 25, res = 0.5, names = "bio12")

  g <- maxent_grid_from_terra(mr)
  inf <- maxent_grid_info(g)
  expect_equal(inf$nrows, 2)
  expect_equal(inf$ncols, 2)
  expect_equal(inf$xll, -110)
  expect_equal(inf$yll, 25)
  expect_equal(inf$cellsize, 0.5)
  expect_equal(inf$name, "bio12")
  expect_equal(inf$count_data, 3)

  mr_back <- maxent_rast(g)
  expect_s3_class(mr_back, "MaxentRaster")
  expect_equal(
    as.numeric(maxent_rast_values(mr_back)[, 1L]),
    c(2.0, 4.0, NA_real_, 8.0),
    tolerance = 1e-6
  )
})

test_that("file-backed multi-band SpatRaster preserves names, band subsets, and windows", {
  skip_if_no_proj()

  tf <- tempfile(fileext = ".tif")
  on.exit(unlink(tf), add = TRUE)

  nr <- 8L
  nc <- 8L
  r0 <- terra::rast(
    nrows = nr, ncols = nc, nlyrs = 3L,
    xmin = -100, xmax = -92, ymin = 16, ymax = 24,
    crs = "EPSG:4326"
  )
  idx <- seq_len(nr * nc)
  terra::values(r0) <- cbind(
    10 + 0.3 * idx + sin(idx * 0.5),
    500 + 8.0 * idx + cos(idx * 0.7),
    200 + 2.0 * idx
  )
  names(r0) <- c("bio1", "bio12", "elev")
  r_disk <- terra::writeRaster(r0, tf, overwrite = TRUE)
  expect_false(any(terra::inMemory(r_disk)))

  # (a) maxent_train_terra + maxent_project_rast round-trips cleanly on file-backed SpatRaster
  occ <- data.frame(
    longitude = c(-99.5, -97.5, -95.5, -94.5, -93.5, -98.5),
    latitude  = c(23.5,  21.5,  19.5,  18.5,  17.5,  20.5)
  )
  fit <- maxent_train_terra(
    r_disk,
    occ,
    feature_types = c("linear", "quadratic"),
    max_iter = 40L
  )
  pred <- maxent_project_rast(fit$model, r_disk, scale = "cloglog")
  expect_s3_class(pred, "MaxentRaster")
  expect_equal(nrow(maxent_rast_values(pred)), nr * nc)

  # (b) Reordered/subsetted bands r[[c(3, 1)]], duplicate bands, renamed layers, and virtual window
  r_sub <- r_disk[[c(3L, 1L)]]
  mr_sub <- maxent_rast(r_sub)
  expect_equal(maxent_rast_info(mr_sub)$names, c("elev", "bio1"))
  expect_equal(
    unname(maxent_rast_values(mr_sub)),
    unname(terra::values(r_sub, mat = TRUE)),
    tolerance = 1e-6
  )

  r_dup <- c(r_disk[[2L]], r_disk[[2L]])
  names(r_dup) <- c("b12_a", "b12_b")
  mr_dup <- maxent_rast(r_dup)
  expect_equal(maxent_rast_info(mr_dup)$names, c("b12_a", "b12_b"))
  expect_equal(
    unname(maxent_rast_values(mr_dup)),
    unname(terra::values(r_dup, mat = TRUE)),
    tolerance = 1e-6
  )

  r_ren <- r_disk[[c(2L, 1L)]]
  names(r_ren) <- c("precip_custom", "temp_custom")
  mr_ren <- maxent_rast(r_ren)
  expect_equal(maxent_rast_info(mr_ren)$names, c("precip_custom", "temp_custom"))
  expect_equal(
    unname(maxent_rast_values(mr_ren)),
    unname(terra::values(r_ren, mat = TRUE)),
    tolerance = 1e-6
  )

  r_win <- r_disk
  terra::window(r_win) <- terra::ext(-98, -94, 18, 22)
  mr_win <- maxent_rast(r_win)
  expect_equal(maxent_rast_info(mr_win)$nrows, terra::nrow(r_win))
  expect_equal(maxent_rast_info(mr_win)$ncols, terra::ncol(r_win))
  expect_equal(
    unname(maxent_rast_values(mr_win)),
    unname(terra::values(r_win, mat = TRUE)),
    tolerance = 1e-6
  )

  # (c) Explicit `names =` argument honored across MaxentRaster, character paths, and SpatRaster
  mr_from_path <- maxent_rast(tf, names = c("p1", "p2", "p3"))
  expect_equal(maxent_rast_info(mr_from_path)$names, c("p1", "p2", "p3"))

  mr_copy_renamed <- maxent_rast(mr_from_path, names = c("q1", "q2", "q3"))
  expect_equal(maxent_rast_info(mr_copy_renamed)$names, c("q1", "q2", "q3"))
  expect_equal(maxent_rast_info(mr_from_path)$names, c("p1", "p2", "p3"))

  mr_sr_override <- maxent_rast(r_sub, names = c("ov1", "ov2"))
  expect_equal(maxent_rast_info(mr_sr_override)$names, c("ov1", "ov2"))
})

test_that("CRS validation rejects CRS reprojection onto CRS-less rasters and CRS mismatches", {
  mat <- matrix(as.double(1:16), nrow = 4, ncol = 4, byrow = TRUE)
  mr_nocrs <- maxent_rast(mat, xmin = 0, ymin = 0, res = 1, crs = "")
  expect_error(
    maxent_rast_extract(mr_nocrs, cbind(1.5, 1.5), xy_crs = "EPSG:3857"),
    "no CRS defined"
  )
  expect_error(
    maxent_rast_mask(mr_nocrs, "POLYGON ((0 0, 2 0, 2 2, 0 2, 0 0))", crs = "EPSG:3857"),
    "no CRS defined"
  )

  tf1 <- tempfile(fileext = ".tif")
  tf2 <- tempfile(fileext = ".tif")
  on.exit(unlink(c(tf1, tf2)), add = TRUE)
  r4326 <- maxent_rast(mat, xmin = 0, ymin = 0, res = 1, crs = "EPSG:4326", names = "a")
  r3857 <- maxent_rast(mat, xmin = 0, ymin = 0, res = 1, crs = "EPSG:3857", names = "b")
  maxent_write_rast(r4326, tf1)
  maxent_write_rast(r3857, tf2)
  expect_error(maxent_rast(c(tf1, tf2)), "CRS does not match")
})
