# Create a ThresholdFeature Object

Creates a binary step feature: `eval(i) = 1.0` if
`values[i] >= threshold`, else `0.0` (non-strict comparison matching
Java Maxent).

## Usage

``` r
create_threshold_feature(values, name, threshold)
```

## Arguments

- values:

  Numeric vector of environmental variable values.

- name:

  Character string: feature name/identifier.

- threshold:

  Numeric threshold knot value.

## Value

External pointer to a `MaxentFeature` Rust object.
