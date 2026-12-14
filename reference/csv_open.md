# Open a CSV File for Streaming Reading (Low-Level)

Open a CSV File for Streaming Reading (Low-Level)

## Usage

``` r
csv_open(filename, has_header = TRUE)
```

## Arguments

- filename:

  Path to the CSV file.

- has_header:

  Logical: first line contains column names (default `TRUE`).

## Value

External-pointer `CsvReader` object.
