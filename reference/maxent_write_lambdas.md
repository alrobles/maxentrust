# Write Feature Lambdas to a File

Saves trained model coefficients in CSV format compatible with the
original Java Maxent `.lambdas` file format (17 significant digits).

## Usage

``` r
maxent_write_lambdas(
  fs_ptr,
  filename,
  format = getOption("maxentrust.lambdas_format", "maxentcpp")
)
```

## Arguments

- fs_ptr:

  External pointer to a trained `MaxentFeaturedSpace` object.

- filename:

  Character: path to the output file.

- format:

  Character: `".lambdas"` output format, either `"maxentcpp"` (default)
  or `"java"` (Classic Java Maxent 3.4.4 syntax).

## Value

Invisibly returns `NULL`.
