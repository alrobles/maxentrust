# Compute Log-Loss (Low-Level)

Computes average cross-entropy log-loss from predictions at presence and
absence sites (clamped to `[0, 1]` with `exp(-20)` probability floor).

## Usage

``` r
eval_logloss(presence, absence)
```

## Arguments

- presence:

  Numeric vector of prediction scores at presence sites.

- absence:

  Numeric vector of prediction scores at absence sites.

## Value

Average log-loss value.
