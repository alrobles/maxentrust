# Compute Spherical Cell-Area Quadrature Weights (`cos(lat)`)

Computes spherical geographic cell-area quadrature weights
`pmax(cos(lat * pi / 180), 1e-6)` for unprojected longitude/latitude
grids (e.g., `EPSG:4326`), preventing high-latitude cell oversampling in
background partition integrals while flooring polar weights at `1e-6`
for strict numerical positivity.

## Usage

``` r
maxent_cos_lat_weights(lat)
```

## Arguments

- lat:

  Numeric vector of latitudes in degrees within `[-90, 90]`.

## Value

Numeric vector of positive quadrature weights in `[1e-6, 1]`.
