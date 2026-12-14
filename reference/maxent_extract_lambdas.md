# Extract Lambda Values from a Maxent Run Result

Retrieves the trained lambda (weight) coefficients from a result list
containing a `model` `FeaturedSpace` pointer, returning them as a named
numeric vector indexed by feature name.

## Usage

``` r
maxent_extract_lambdas(run_result)
```

## Arguments

- run_result:

  Named list containing an element `model` holding a `FeaturedSpace`
  external pointer.

## Value

Named numeric vector of lambda values, one per feature.
