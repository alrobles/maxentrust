# Generate Features from a List of Environmental Variable Vectors

Generates all configured feature types (`"linear"`, `"quadratic"`,
`"product"`, `"threshold"`, `"hinge"`) from the supplied data vectors.
Categorical variables are expanded into binary indicator features (one
per distinct level) instead of continuous feature types.

## Usage

``` r
generate_features(
  data_list,
  feature_types = c("linear", "quadratic", "product", "threshold", "hinge"),
  n_thresholds = 10L,
  n_hinges = 10L,
  categorical_indices = integer(0)
)
```

## Arguments

- data_list:

  Named list of numeric vectors, one per environmental variable.

- feature_types:

  Character vector of feature types to generate. Valid values:
  `"linear"`, `"quadratic"`, `"product"`, `"threshold"`, `"hinge"`.
  Defaults to all types.

- n_thresholds:

  Number of threshold knots per variable (default: `10L`).

- n_hinges:

  Number of hinge knots per variable (default: `10L`).

- categorical_indices:

  Integer vector of 0-based indices identifying which variables in
  `data_list` are categorical (default: empty).

## Value

Named list of external pointers to `MaxentFeature` objects.
