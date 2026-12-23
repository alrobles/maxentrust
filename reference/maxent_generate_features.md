# Generate Features from Environmental Variable Data

Automatically generates all configured feature types from one or more
environmental variable vectors. Categorical variables are expanded into
binary indicator features (one per distinct level) instead of continuous
feature types.

## Usage

``` r
maxent_generate_features(
  data,
  types = c("linear", "quadratic", "product", "threshold", "hinge"),
  n_thresholds = 10L,
  n_hinges = 10L,
  categorical = NULL,
  n_samples = NULL,
  java_compat = getOption("maxentrust.java_compat", FALSE)
)
```

## Arguments

- data:

  Named list of numeric vectors, one per environmental variable.

- types:

  Character vector of feature types to generate. Valid values:
  `"linear"`, `"quadratic"`, `"product"`, `"threshold"`, `"hinge"`.
  Defaults to all types.

- n_thresholds:

  Integer; number of threshold knots per variable (default: `10L`).

- n_hinges:

  Integer; number of hinge knots per variable (default: `10L`).

- categorical:

  Character vector of variable names that should be treated as
  categorical. These variables will produce binary indicator features
  (one per distinct level) instead of continuous feature types. Default
  is `NULL` (all variables are continuous).

- n_samples:

  Optional integer sample count used when `types` is `"auto"` or
  `"auto_3.3"`.

- java_compat:

  Logical: if `TRUE`, use Classic Java Maxent 3.4.4 post-operation
  quadratic/product scaling, unique midpoint thresholds (when
  `n_thresholds` is omitted), and 49 hinge knots (when `n_hinges` is
  omitted).

## Value

Named list of external pointers to `MaxentFeature` objects.

## Examples

``` r
data <- list(
  temperature   = c(15, 20, 25, 18, 22),
  precipitation = c(100, 200, 150, 80, 300),
  landcover     = c(1, 2, 3, 1, 2)
)
features <- maxent_generate_features(
  data,
  types = c("linear", "hinge"),
  categorical = "landcover"
)
length(features)
#> [1] 45
```
