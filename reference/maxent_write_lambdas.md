# Write Feature Lambdas to a File

Saves trained model coefficients in CSV format compatible with the
original Java Maxent `.lambdas` file format (17 significant digits).

## Usage

``` r
maxent_write_lambdas(fs_ptr, filename)
```

## Arguments

- fs_ptr:

  External pointer to a trained `MaxentFeaturedSpace` object.

- filename:

  Character: path to the output file.

## Value

Invisibly returns `NULL`.
