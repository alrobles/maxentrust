# Read Species Occurrence Data

Reads species presence records from a CSV file or an R `data.frame` and
converts them to 0-based row/column and flat indices suitable for MaxEnt
feature spaces.

## Usage

``` r
maxent_read_occurrences(
  file_or_df,
  dim,
  lon_col = "longitude",
  lat_col = "latitude",
  name_col = NULL
)
```

## Arguments

- file_or_df:

  Either a character path to a CSV file, or a `data.frame`.

- dim:

  A `GridDimension` object (from
  [`maxent_dimension()`](https://alrobles.github.io/maxentrust/reference/maxent_dimension.md))
  defining the study area grid.

- lon_col:

  Character: name of the longitude column (default `"longitude"`).

- lat_col:

  Character: name of the latitude column (default `"latitude"`).

- name_col:

  Character or `NULL`: column for sample names. If `NULL` (default),
  sequential names `"occ_1"`, `"occ_2"`, ... are generated.

## Value

Named list with `samples`, `rows` (0-based), `cols` (0-based), and
`indices` (0-based flat indices `row * ncols + col`).
