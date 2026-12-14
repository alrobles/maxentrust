# Create a LinearFeature Object

Creates a linear (normalized) feature:
`eval(i) = (values[i] - min_val) / (max_val - min_val)`. Returns `0`
when `min_val == max_val`.

## Usage

``` r
create_linear_feature(values, name, min_val, max_val)
```

## Arguments

- values:

  Numeric vector of environmental variable values.

- name:

  Character string: feature name/identifier.

- min_val:

  Minimum value for normalization.

- max_val:

  Maximum value for normalization.

## Value

External pointer to a `MaxentFeature` Rust object.
