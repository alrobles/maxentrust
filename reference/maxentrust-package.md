# maxentrust: Maximum Entropy Species Distribution Modeling ('Rust' Implementation)

Pure 'Rust' implementation of Maximum Entropy (Maxent) species
distribution modeling with 'R' bindings via 'savvy' and 'GDAL'-free
geospatial raster processing via 'terrio'. Provides a high-performance,
memory-safe reimplementation of the Maxent algorithm for modeling
species geographic distributions from occurrence data and environmental
variables, following Phillips et al. (2006)
[doi:10.1016/j.ecolmodel.2005.03.026](https://doi.org/10.1016/j.ecolmodel.2005.03.026)
, with 1:1 API parity with 'maxentcpp'. Supports linear, quadratic,
product, hinge, threshold, and categorical feature transformations,
native GeoTIFF, Cloud Optimized GeoTIFF, and ESRI ASCII raster streaming
without external system libraries, spatial projection in raw, logistic,
and cloglog scales, and model diagnostics including Area Under the ROC
Curve (AUC), held-out inhomogeneous Poisson process (IPP)
log-likelihood, bootstrap partial ROC, True Skill Statistic (TSS),
variable importance, response curves, Multivariate Environmental
Similarity Surfaces (MESS), warm-started regularization paths, and
parallel nested spatial-block cross-validation.

## See also

Useful links:

- <https://github.com/alrobles/maxentrust>

- Report bugs at <https://github.com/alrobles/maxentrust/issues>

## Author

**Maintainer**: Angel Luis Robles Fernandez
<a.l.robles.fernandez@gmail.com>
([ORCID](https://orcid.org/0000-0002-4674-4270)) \[copyright holder\]

Authors:

- Angel Luis Robles Fernandez <a.l.robles.fernandez@gmail.com>
  ([ORCID](https://orcid.org/0000-0002-4674-4270)) \[copyright holder\]

Other contributors:

- Steven J. Phillips (Original Java Maxent algorithm) \[contributor\]

- Miroslav Dudik (Original Java Maxent algorithm) \[contributor\]

- Robert E. Schapire (Original Java Maxent algorithm) \[contributor\]

- The authors of the dependency Rust crates (see inst/AUTHORS file for
  details) \[contributor\]
