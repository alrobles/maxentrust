# Tests for environmental clamping, variable ranges, MESS, and 1-based MoD novelty surfaces.

test_that("Clamping works correctly via high-level and low-level R wrappers", {
  dim <- maxent_dimension(nrows = 1, ncols = 3, xll = 0, yll = 0, cellsize = 1)
  g0 <- maxent_grid(dim, "temp")
  grid_set_value(g0, 0, 0, -5.0)  # below min by 5
  grid_set_value(g0, 0, 1, 10.0)  # within range
  grid_set_value(g0, 0, 2, 30.0)  # above max by 10

  result <- maxent_clamp(list(g0), c(0.0), c(20.0))

  expect_true("clamped_grids" %in% names(result))
  expect_true("clamp_grid" %in% names(result))
  expect_length(result$clamped_grids, 1L)
  expect_true(inherits(result$clamped_grids[[1L]], "externalptr"))
  expect_true(inherits(result$clamp_grid, "externalptr"))

  clamped_mat <- grid_float_to_matrix(result$clamped_grids[[1L]])
  expect_equal(clamped_mat[1L, 1L], 0.0, tolerance = 1e-6)
  expect_equal(clamped_mat[1L, 2L], 10.0, tolerance = 1e-6)
  expect_equal(clamped_mat[1L, 3L], 20.0, tolerance = 1e-6)

  clamp_mat <- grid_float_to_matrix(result$clamp_grid)
  expect_equal(clamp_mat[1L, 1L], 5.0, tolerance = 1e-6)
  expect_equal(clamp_mat[1L, 2L], 0.0, tolerance = 1e-6)
  expect_equal(clamp_mat[1L, 3L], 10.0, tolerance = 1e-6)
})

test_that("Multi-variable clamping sums clamping deltas and propagates partial NODATA", {
  dim <- maxent_dimension(nrows = 2, ncols = 2, xll = 0, yll = 0, cellsize = 1)
  g0 <- maxent_grid(dim, "temp")
  g1 <- maxent_grid(dim, "precip")

  # (0, 0): both out of bounds -> delta = (0 - (-4)) + (250 - 200) = 54
  grid_set_value(g0, 0, 0, -4.0)
  grid_set_value(g1, 0, 0, 250.0)
  # (0, 1): both in bounds -> delta = 0
  grid_set_value(g0, 0, 1, 15.0)
  grid_set_value(g1, 0, 1, 120.0)
  # (1, 0): g0 out of bounds (40 -> 30, delta 10), g1 in bounds
  grid_set_value(g0, 1, 0, 40.0)
  grid_set_value(g1, 1, 0, 100.0)
  # (1, 1): g0 valid (-10 -> clamped to 0), g1 NODATA -> clamp_grid is NA
  grid_set_value(g0, 1, 1, -10.0)

  res <- clamp_grids(list(g0, g1), c(0.0, 50.0), c(30.0, 200.0))
  cg <- maxent_grid_to_matrix(res$clamp_grid)
  c0 <- maxent_grid_to_matrix(res$clamped_grids[[1L]])
  c1 <- maxent_grid_to_matrix(res$clamped_grids[[2L]])

  expect_equal(cg[1L, 1L], 54.0, tolerance = 1e-5)
  expect_equal(cg[1L, 2L], 0.0, tolerance = 1e-5)
  expect_equal(cg[2L, 1L], 10.0, tolerance = 1e-5)
  expect_true(is.na(cg[2L, 2L]))

  expect_equal(c0[2L, 2L], 0.0, tolerance = 1e-5)
  expect_true(is.na(c1[2L, 2L]))
})

test_that("Variable ranges are computed correctly across multiple grids with NODATA", {
  dim <- maxent_dimension(nrows = 2, ncols = 2, xll = 0, yll = 0, cellsize = 1)
  g0 <- maxent_grid(dim, "temp")
  g1 <- maxent_grid(dim, "precip")

  grid_set_value(g0, 0, 0, 5.0)
  grid_set_value(g0, 0, 1, 15.0)
  grid_set_value(g0, 1, 0, 10.0)
  grid_set_value(g0, 1, 1, 25.0)

  grid_set_value(g1, 0, 0, 120.0)
  grid_set_value(g1, 1, 0, 480.0)
  # (0,1) and (1,1) left as NODATA (-9999) in g1

  ranges <- maxent_variable_ranges(list(g0, g1))
  expect_true(is.data.frame(ranges))
  expect_equal(nrow(ranges), 2L)
  expect_equal(ranges$min, c(5.0, 120.0), tolerance = 1e-6)
  expect_equal(ranges$max, c(25.0, 480.0), tolerance = 1e-6)

  expect_equal(compute_variable_ranges(list(g0, g1)), ranges)
})

test_that("MESS range detects novel environments and assigns 1-based MoD variable index", {
  dim <- maxent_dimension(nrows = 1, ncols = 3, xll = 0, yll = 0, cellsize = 1)
  g0 <- maxent_grid(dim, "temp")
  g1 <- maxent_grid(dim, "precip")

  # Cell 0: temp below min (-5 vs [0, 20] -> -25), precip at midpoint (150 vs [100, 200] -> 100) -> MoD = 1
  grid_set_value(g0, 0, 0, -5.0)
  grid_set_value(g1, 0, 0, 150.0)
  # Cell 1: both at exact midpoint -> MESS = 100
  grid_set_value(g0, 0, 1, 10.0)
  grid_set_value(g1, 0, 1, 150.0)
  # Cell 2: temp in range (10 -> 100), precip above max (250 vs [100, 200] -> -50) -> MoD = 2
  grid_set_value(g0, 0, 2, 10.0)
  grid_set_value(g1, 0, 2, 250.0)

  result <- maxent_mess_range(list(g0, g1), c(0.0, 100.0), c(20.0, 200.0))
  expect_true(all(c("mess_grid", "mod_grid") %in% names(result)))

  mess_mat <- maxent_grid_to_matrix(result$mess_grid)
  mod_mat <- maxent_grid_to_matrix(result$mod_grid)

  expect_equal(mess_mat[1L, 1L], -25.0, tolerance = 1e-5)
  expect_equal(mod_mat[1L, 1L], 1.0)

  expect_equal(mess_mat[1L, 2L], 100.0, tolerance = 1e-5)

  expect_equal(mess_mat[1L, 3L], -50.0, tolerance = 1e-5)
  expect_equal(mod_mat[1L, 3L], 2.0)
})

test_that("MESS with full empirical reference distribution matches Elith et al. (2010) formula", {
  dim <- maxent_dimension(nrows = 2, ncols = 2, xll = 0, yll = 0, cellsize = 1)
  g0 <- maxent_grid(dim, "temp")
  g1 <- maxent_grid(dim, "precip")

  # Unsorted reference vectors (must be sorted internally for upper_bound CDF)
  ref_temp <- c(20, 0, 15, 5, 10)
  ref_prec <- c(200, 100, 150, 125, 175)

  # (0,0): temp=10 (3/5 <= 10 -> f=60 -> sim=80), precip=150 (3/5 -> sim=80) -> MESS=80, MoD=1
  grid_set_value(g0, 0, 0, 10.0)
  grid_set_value(g1, 0, 0, 150.0)
  # (0,1): temp=-20 (100*(-20-0)/20 = -100), precip=150 (80) -> MESS=-100, MoD=1
  grid_set_value(g0, 0, 1, -20.0)
  grid_set_value(g1, 0, 1, 150.0)
  # (1,0): temp=10 (80), precip=350 (100*(200-350)/100 = -150) -> MESS=-150, MoD=2
  grid_set_value(g0, 1, 0, 10.0)
  grid_set_value(g1, 0 + 1L, 0, 350.0)
  # (1,1): NODATA on g0 -> NA in both mess_grid and mod_grid
  grid_set_value(g1, 1, 1, 150.0)

  result <- maxent_mess(list(g0, g1), list(ref_temp, ref_prec), c("temp", "precip"))
  mess_mat <- maxent_grid_to_matrix(result$mess_grid)
  mod_mat <- maxent_grid_to_matrix(result$mod_grid)

  expect_equal(mess_mat[1L, 1L], 80.0, tolerance = 1e-5)
  expect_equal(mod_mat[1L, 1L], 1.0)

  expect_equal(mess_mat[1L, 2L], -100.0, tolerance = 1e-5)
  expect_equal(mod_mat[1L, 2L], 1.0)

  expect_equal(mess_mat[2L, 1L], -150.0, tolerance = 1e-5)
  expect_equal(mod_mat[2L, 1L], 2.0)

  expect_true(is.na(mess_mat[2L, 2L]))
  expect_true(is.na(mod_mat[2L, 2L]))
})

test_that("Clamping and MESS validate mismatched inputs cleanly", {
  dim1 <- maxent_dimension(2, 2, 0, 0, 1)
  dim2 <- maxent_dimension(3, 3, 0, 0, 1)
  g1 <- maxent_grid(dim1, "a")
  g2 <- maxent_grid(dim2, "b")

  expect_error(maxent_clamp(list(), numeric(0), numeric(0)), "must not be empty")
  expect_error(maxent_clamp(list(g1), c(0, 1), c(10)), "size mismatch")
  expect_error(maxent_clamp(list(g1, g2), c(0, 0), c(1, 1)), "same dimensions")

  expect_error(maxent_mess(list(g1, g2), list(c(1, 2), c(1, 2)), c("a", "b")), "same dimensions")
  expect_error(maxent_mess_range(list(g1), c(0, 1), c(10, 20)), "size mismatch")
})
