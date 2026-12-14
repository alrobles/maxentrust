#!/usr/bin/env Rscript
# Generate src/rust/vendor.tar.xz and inst/AUTHORS for CRAN offline builds.

rust_dir <- normalizePath("src/rust", mustWork = TRUE)
vendor_dir <- file.path(rust_dir, "vendor")
archive_path <- file.path(rust_dir, "vendor.tar.xz")

unlink(c(vendor_dir, archive_path), recursive = TRUE)

status <- system2(
  "cargo",
  c("vendor", vendor_dir, "--manifest-path", file.path(rust_dir, "Cargo.toml")),
  stdout = FALSE
)
if (status != 0L) {
  stop("cargo vendor failed with exit code ", status, call. = FALSE)
}

crates <- sort(list.dirs(vendor_dir, full.names = TRUE, recursive = FALSE))
entries <- character(0)

extract_package_section <- function(lines) {
  pkg_start <- grep("^\\[package\\]\\s*$", lines)
  if (!length(pkg_start)) return(lines)
  start_idx <- pkg_start[1L] + 1L
  if (start_idx > length(lines)) return(character(0))
  rest <- lines[start_idx:length(lines)]
  next_sec <- grep("^\\[", rest)
  if (length(next_sec)) {
    if (next_sec[1L] == 1L) return(character(0))
    rest <- rest[1L:(next_sec[1L] - 1L)]
  }
  rest
}

extract_field <- function(lines, key) {
  hit <- grep(paste0("^\\s*", key, "\\s*="), lines, value = TRUE)
  if (!length(hit)) return("")
  val <- sub(paste0("^\\s*", key, "\\s*=\\s*"), "", hit[1L])
  val <- sub("\\s*#.*$", "", val)
  gsub('^[\'"]|[\'"]$', "", trimws(val))
}

extract_authors <- function(pkg_lines, crate_name) {
  auth_idx <- grep("^\\s*authors\\s*=\\s*\\[", pkg_lines)
  if (!length(auth_idx)) {
    return(sprintf("The %s contributors", crate_name))
  }
  start_i <- auth_idx[1L]
  end_rel <- grep("\\]", pkg_lines[start_i:length(pkg_lines)])
  end_i <- if (length(end_rel)) start_i + end_rel[1L] - 1L else length(pkg_lines)
  joined <- paste(pkg_lines[start_i:end_i], collapse = " ")
  raw <- sub("^\\s*authors\\s*=\\s*\\[", "", joined)
  raw <- sub("\\][^\\]]*$", "", raw)

  m <- gregexpr('"([^"\\\\]|\\\\.)*"|\'([^\'\\\\]|\\\\.)*\'', raw, perl = TRUE)
  items <- regmatches(raw, m)[[1L]]
  if (!length(items)) {
    return(sprintf("The %s contributors", crate_name))
  }
  cleaned <- vapply(items, function(s) {
    s <- gsub('^[\'"]|[\'"]$', "", s)
    s <- gsub("<[^>]*>", "", s)
    s <- gsub("\\\\\"", "\"", s)
    trimws(gsub("\\s+", " ", s))
  }, character(1L), USE.NAMES = FALSE)
  cleaned <- cleaned[nzchar(cleaned)]
  if (!length(cleaned)) {
    return(sprintf("The %s contributors", crate_name))
  }
  paste(unique(cleaned), collapse = ", ")
}

for (crate_path in crates) {
  toml_path <- file.path(crate_path, "Cargo.toml")
  if (!file.exists(toml_path)) next
  lines <- readLines(toml_path, warn = FALSE, encoding = "UTF-8")
  pkg_lines <- extract_package_section(lines)

  nm <- extract_field(pkg_lines, "name")
  if (!nzchar(nm)) nm <- basename(crate_path)
  ver <- extract_field(pkg_lines, "version")
  lic <- extract_field(pkg_lines, "license")
  if (!nzchar(lic)) {
    lic_file <- extract_field(pkg_lines, "license-file")
    lic <- if (nzchar(lic_file)) paste0("file ", lic_file) else "unspecified"
  }
  auth <- extract_authors(pkg_lines, nm)
  entries <- c(entries, sprintf("- %s %s (%s): %s", nm, ver, lic, auth))

  # Strip non-library test/benchmark/example/CI bloat when no explicit [[test]] / [[bench]] / [[example]] targets exist
  unlink(file.path(crate_path, c(".github", ".circleci")), recursive = TRUE)
  if (!any(grepl("^\\s*\\[\\[(test|bench|example)\\]\\]", lines))) {
    unlink(file.path(crate_path, c("tests", "benches", "examples")), recursive = TRUE)
  }
  checksum_path <- file.path(crate_path, ".cargo-checksum.json")
  if (file.exists(checksum_path)) {
    cs_txt <- paste(readLines(checksum_path, warn = FALSE, encoding = "UTF-8"), collapse = "")
    pkg_m <- regmatches(cs_txt, regexpr('"package"\\s*:\\s*"[0-9a-fA-F]+"', cs_txt))
    new_cs <- if (length(pkg_m) && nzchar(pkg_m[1L])) {
      paste0('{"files":{},', pkg_m[1L], "}")
    } else {
      '{"files":{},"package":null}'
    }
    writeLines(new_cs, checksum_path, useBytes = TRUE)
  }
}

dir.create("inst", showWarnings = FALSE)
writeLines(
  c(
    "Authors of vendored Rust crates included in maxentrust:",
    "",
    entries
  ),
  "inst/AUTHORS",
  useBytes = TRUE
)

old_wd <- setwd(rust_dir)
on.exit(setwd(old_wd), add = TRUE)
tar_status <- system2("tar", c("-cJf", "vendor.tar.xz", "vendor"))
unlink("vendor", recursive = TRUE)
if (tar_status != 0L) {
  stop("tar -cJf vendor.tar.xz failed", call. = FALSE)
}

message(sprintf(
  "Created src/rust/vendor.tar.xz (%.2f MB) and inst/AUTHORS (%d crates).",
  file.info(archive_path)$size / 1024^2,
  length(entries)
))
