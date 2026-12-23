# Save Model Lambdas to File

Save Model Lambdas to File

## Usage

``` r
maxent_save_lambdas(
  featured_space,
  file,
  format = getOption("maxentrust.lambdas_format", "maxentcpp")
)
```

## Arguments

- featured_space:

  External pointer to a trained `MaxentFeaturedSpace` object.

- file:

  Character: path to the output `.lambdas` file.

- format:

  Character: `".lambdas"` output format, either `"maxentcpp"` (default)
  or `"java"` (Classic Java Maxent 3.4.4 syntax).

## Value

Invisibly returns `file`.
