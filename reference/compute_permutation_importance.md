# Compute Permutation Importance (Low-Level)

Measures how much each environmental variable contributes to model
prediction quality by permuting each variable and measuring the drop in
Wilcoxon–Mann–Whitney ROC AUC.

## Usage

``` r
compute_permutation_importance(
  fs_ptr,
  grid_ptrs,
  feature_names,
  presence_rows,
  presence_cols,
  absence_rows,
  absence_cols,
  seed = 42L
)
```

## Arguments

- fs_ptr:

  External pointer to a `MaxentFeaturedSpace` object.

- grid_ptrs:

  List of `GridFloat` objects or a `MaxentRaster` object.

- feature_names:

  Character vector of environmental variable names.

- presence_rows:

  Integer vector of 0-based presence site row indices.

- presence_cols:

  Integer vector of 0-based presence site column indices.

- absence_rows:

  Integer vector of 0-based absence site row indices.

- absence_cols:

  Integer vector of 0-based absence site column indices.

- seed:

  Random seed for reproducibility (default `42L`).

## Value

A `data.frame` with columns `name` and `permutation_importance`.
