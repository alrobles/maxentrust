# Open a CSV File for Streaming Writing (Low-Level)

Open a CSV File for Streaming Writing (Low-Level)

## Usage

``` r
csv_writer_open(filename, append = FALSE, precision = 4L)
```

## Arguments

- filename:

  Path to the output CSV file.

- append:

  Logical: append to existing file (default `FALSE`).

- precision:

  Number of decimal places for doubles (default `4L`).

## Value

External-pointer `CsvWriter` object.
