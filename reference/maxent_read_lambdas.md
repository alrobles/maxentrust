# Read Feature Lambdas from a File

Restores model coefficients and normalizer metadata from a `.lambdas`
file.

## Usage

``` r
maxent_read_lambdas(fs_ptr, filename)
```

## Arguments

- fs_ptr:

  External pointer to a `MaxentFeaturedSpace` object.

- filename:

  Character: path to the `.lambdas` file.

## Value

Invisibly returns `NULL`.
