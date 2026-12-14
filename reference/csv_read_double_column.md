# Read an Entire Named Column as Doubles (Low-Level)

Reads from the current file position to EOF.

## Usage

``` r
csv_read_double_column(reader_ptr, field)
```

## Arguments

- reader_ptr:

  External-pointer `CsvReader` object.

- field:

  Column name.

## Value

Numeric vector.
