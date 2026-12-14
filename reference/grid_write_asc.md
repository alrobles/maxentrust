# Write a Float Grid to an ESRI ASCII (`.asc`) File (Low-Level)

Write a Float Grid to an ESRI ASCII (`.asc`) File (Low-Level)

## Usage

``` r
grid_write_asc(grid_ptr, filename, scientific = TRUE)
```

## Arguments

- grid_ptr:

  External-pointer `GridFloat` object.

- filename:

  Output file path.

- scientific:

  Logical: use scientific notation (default `TRUE`).

## Value

Called for side effects; returns invisibly.
