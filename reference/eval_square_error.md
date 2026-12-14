# Compute Mean Squared Error (Low-Level)

Presence sites contribute `(1 - pred)^2` and absence sites contribute
`pred^2`.

## Usage

``` r
eval_square_error(presence, absence)
```

## Arguments

- presence:

  Numeric vector of prediction scores at presence sites.

- absence:

  Numeric vector of prediction scores at absence sites.

## Value

Mean squared error.
