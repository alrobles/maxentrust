# Helper functions and committed Java Maxent 3.4.4 golden fixtures.

.java_jar_path <- function() {
  system.file("java", "maxent_mini.jar", package = "maxentrust")
}

.init_jvm <- local({
  done <- FALSE
  function() {
    if (done) return(invisible(NULL))
    if (!requireNamespace("rJava", quietly = TRUE)) {
      stop("rJava not available")
    }
    jar <- .java_jar_path()
    if (!nzchar(jar) || !file.exists(jar)) {
      stop("maxent_mini.jar not found")
    }
    rJava::.jinit()
    rJava::.jaddClassPath(jar)
    done <<- TRUE
    invisible(NULL)
  }
})

skip_if_no_java <- function() {
  testthat::skip_if_not_installed("rJava")
  jar <- .java_jar_path()
  testthat::skip_if(
    !nzchar(jar) || !file.exists(jar),
    "maxent_mini.jar not compiled"
  )
}

tiny_1var_data <- function() {
  vals <- seq(0, 1, length.out = 9L)
  flags <- c(0L, 0L, 1L, 0L, 0L, 1L, 0L, 0L, 1L)
  list(
    env = vals,
    flags = flags,
    n = 9L,
    idx0 = c(2L, 5L, 8L)
  )
}

twovar_data <- function() {
  csv_path <- system.file("extdata", "test_data.csv", package = "maxentrust")
  if (!nzchar(csv_path) || !file.exists(csv_path)) {
    testthat::skip("test_data.csv not found in inst/extdata/")
  }
  df <- utils::read.csv(csv_path)
  idx <- which(df$species == 1L) - 1L
  list(
    bio1 = df$bio1,
    bio12 = df$bio12,
    flags = as.integer(df$species),
    n = nrow(df),
    idx0 = as.integer(idx)
  )
}

build_cpp_model_1var <- function() {
  d <- twovar_data()
  feat <- maxent_generate_features(
    list(bio1 = d$bio1),
    types = "linear",
    n_thresholds = 0L,
    n_hinges = 0L
  )
  model <- maxent_featured_space(d$n, d$idx0, feat)
  fit_result <- maxent_fit(
    model,
    max_iter = 500L,
    convergence = 1e-5,
    beta_multiplier = 1.0,
    min_deviation = 0.001
  )
  list(model = model, fit = fit_result, features = feat, data = d)
}

build_cpp_model_2var <- function() {
  d <- twovar_data()
  feat <- maxent_generate_features(
    list(bio1 = d$bio1, bio12 = d$bio12),
    types = "linear",
    n_thresholds = 0L,
    n_hinges = 0L
  )
  model <- maxent_featured_space(d$n, d$idx0, feat)
  fit_result <- maxent_fit(
    model,
    max_iter = 500L,
    convergence = 1e-5,
    beta_multiplier = 1.0,
    min_deviation = 0.001
  )
  list(model = model, fit = fit_result, features = feat, data = d)
}

# 10x10 asymmetric fixture used by the Java Maxent 3.4.4 trajectory goldens.
asym_fixture <- function() {
  nrows <- 10L
  ncols <- 10L
  n <- nrows * ncols

  bio1_raw <- numeric(n)
  bio2_raw <- numeric(n)
  for (r in seq_len(nrows) - 1L) {
    for (c in seq_len(ncols) - 1L) {
      idx <- r * ncols + c + 1L
      bio1_raw[idx] <- 10 + c + 2 * r
      bio2_raw[idx] <- 100 + 50 * c + 10 * r
    }
  }

  prescale <- function(v) {
    mn <- min(v)
    mx <- max(v)
    if (mx == mn) v else (v - mn) / (mx - mn)
  }
  bio1 <- prescale(bio1_raw)
  bio2 <- prescale(bio2_raw)

  sample_idx <- c(
    6L * ncols + 8L,
    7L * ncols + 7L,
    7L * ncols + 8L,
    7L * ncols + 9L,
    8L * ncols + 7L,
    8L * ncols + 8L,
    8L * ncols + 9L,
    9L * ncols + 7L,
    9L * ncols + 8L,
    9L * ncols + 9L
  )

  list(
    bio1 = bio1,
    bio2 = bio2,
    n = nrows * ncols,
    sample_idx = sample_idx
  )
}

asym_java_golden <- function() {
  path <- system.file("extdata", "golden", "asym", "trajectory_java.csv",
    package = "maxentrust"
  )
  if (nzchar(path) && file.exists(path)) {
    return(utils::read.csv(path))
  }
  stop("trajectory_java.csv golden not found in inst/extdata/golden/asym/")
}

asym_java_golden_lq <- function() {
  path <- system.file("extdata", "golden", "asym", "trajectory_java_lq.csv",
    package = "maxentrust"
  )
  if (nzchar(path) && file.exists(path)) {
    return(utils::read.csv(path))
  }
  stop("trajectory_java_lq.csv golden not found in inst/extdata/golden/asym/")
}

asym_java_golden_lqp <- function() {
  path <- system.file("extdata", "golden", "asym", "trajectory_java_lqp.csv",
    package = "maxentrust"
  )
  if (nzchar(path) && file.exists(path)) {
    return(utils::read.csv(path))
  }
  stop("trajectory_java_lqp.csv golden not found in inst/extdata/golden/asym/")
}
