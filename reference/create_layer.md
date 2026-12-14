# Create a Layer Metadata Object (Low-Level)

Create a Layer Metadata Object (Low-Level)

## Usage

``` r
create_layer(name, type_str)
```

## Arguments

- name:

  Layer name.

- type_str:

  Type string: `"Continuous"`, `"Categorical"`, `"Bias"`, `"Mask"`,
  `"Probability"`, `"Cumulative"`, `"DebiasAvg"`, or `"Unknown"`.

## Value

External-pointer `Layer` object.
