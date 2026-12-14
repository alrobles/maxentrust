## Runs the quickstart example script as part of the package test suite.
## This ensures the complete end-to-end workflow stays in sync with the
## bundled data and exported API.

test_that("quickstart example runs without errors", {
  skip_if_not_installed("maxentrust")
  skip_if_not_installed("terra")
  skip_if_not(
    exists("unwrap", envir = asNamespace("terra")),
    "terra::unwrap not available"
  )
  skip_if_no_proj()

  script <- system.file("examples", "quickstart.R", package = "maxentrust")
  expect_true(nchar(script) > 0, info = "quickstart.R not found in package")

  env <- new.env(parent = globalenv())
  capture.output(
    expect_no_error(source(script, local = env))
  )
})
