//! Species occurrence sample point, ported 1:1 from `maxent/sample.hpp`.

use std::collections::HashMap;

#[cfg(feature = "r-ffi")]
use savvy::{OwnedIntegerSexp, OwnedListSexp, OwnedRealSexp, OwnedStringSexp, Sexp, savvy};

use crate::grid::GridDim;

/// Species occurrence sample point with coordinates, grid indices, and feature map.
/// @noRd
#[cfg(feature = "r-ffi")]
#[savvy]
#[derive(Debug, Clone)]
pub struct Sample {
    pub(crate) point: i32,
    pub(crate) row: i32,
    pub(crate) col: i32,
    pub(crate) lat: f64,
    pub(crate) lon: f64,
    pub(crate) name: String,
    pub(crate) feature_map: HashMap<String, f64>,
}

/// Species occurrence sample point with coordinates, grid indices, and feature map.
#[cfg(not(feature = "r-ffi"))]
#[derive(Debug, Clone)]
pub struct Sample {
    pub(crate) point: i32,
    pub(crate) row: i32,
    pub(crate) col: i32,
    pub(crate) lat: f64,
    pub(crate) lon: f64,
    pub(crate) name: String,
    pub(crate) feature_map: HashMap<String, f64>,
}

impl Sample {
    pub fn new_internal(
        point: i32,
        row: i32,
        col: i32,
        lat: f64,
        lon: f64,
        name: impl Into<String>,
    ) -> Self {
        Self {
            point,
            row,
            col,
            lat,
            lon,
            name: name.into(),
            feature_map: HashMap::new(),
        }
    }

    pub fn new_with_features(
        point: i32,
        row: i32,
        col: i32,
        lat: f64,
        lon: f64,
        name: impl Into<String>,
        feature_map: HashMap<String, f64>,
    ) -> Self {
        Self {
            point,
            row,
            col,
            lat,
            lon,
            name: name.into(),
            feature_map,
        }
    }

    pub fn row_for_dim(&self, dim: &GridDim) -> i32 {
        dim.to_row(self.lat)
    }

    pub fn col_for_dim(&self, dim: &GridDim) -> i32 {
        dim.to_col(self.lon)
    }

    pub fn has_feature(&self, feature_name: &str) -> bool {
        self.feature_map.contains_key(feature_name)
    }

    pub fn get_feature_or(&self, feature_name: &str, default_val: f64) -> f64 {
        self.feature_map
            .get(feature_name)
            .copied()
            .unwrap_or(default_val)
    }

    pub fn set_feature_val(&mut self, feature_name: &str, value: f64) {
        self.feature_map.insert(feature_name.to_string(), value);
    }

    pub fn point(&self) -> i32 {
        self.point
    }

    pub fn row(&self) -> i32 {
        self.row
    }

    pub fn col(&self) -> i32 {
        self.col
    }

    pub fn lat(&self) -> f64 {
        self.lat
    }

    pub fn lon(&self) -> f64 {
        self.lon
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

#[cfg(feature = "r-ffi")]
#[savvy]
impl Sample {
    pub fn create(
        point: i32,
        row: i32,
        col: i32,
        lat: f64,
        lon: f64,
        name: &str,
    ) -> savvy::Result<Self> {
        Ok(Self::new_internal(point, row, col, lat, lon, name))
    }

    pub fn info(&self) -> savvy::Result<Sexp> {
        let mut out = OwnedListSexp::new(6, true)?;

        let mut pt = OwnedIntegerSexp::new(1)?;
        pt[0] = self.point;
        out.set_name_and_value(0, "point", pt)?;

        let mut r = OwnedIntegerSexp::new(1)?;
        r[0] = self.row;
        out.set_name_and_value(1, "row", r)?;

        let mut c = OwnedIntegerSexp::new(1)?;
        c[0] = self.col;
        out.set_name_and_value(2, "col", c)?;

        let mut lat = OwnedRealSexp::new(1)?;
        lat[0] = self.lat;
        out.set_name_and_value(3, "lat", lat)?;

        let mut lon = OwnedRealSexp::new(1)?;
        lon[0] = self.lon;
        out.set_name_and_value(4, "lon", lon)?;

        let mut nm = OwnedStringSexp::new(1)?;
        nm.set_elt(0, &self.name)?;
        out.set_name_and_value(5, "name", nm)?;

        Ok(out.into())
    }

    pub fn set_feature(&mut self, feature_name: &str, value: f64) -> savvy::Result<()> {
        self.set_feature_val(feature_name, value);
        Ok(())
    }

    pub fn get_feature(&self, feature_name: &str, default_val: f64) -> savvy::Result<Sexp> {
        let mut out = OwnedRealSexp::new(1)?;
        out[0] = self.get_feature_or(feature_name, default_val);
        Ok(out.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_features_and_dim_lookup() {
        let mut s = Sample::new_internal(0, 50, 50, 36.5, -118.5, "site1");
        assert!(!s.has_feature("temp"));
        assert_eq!(s.get_feature_or("temp", -999.0), -999.0);

        s.set_feature_val("temp", 25.5);
        assert!(s.has_feature("temp"));
        assert_eq!(s.get_feature_or("temp", 0.0), 25.5);

        let dim = GridDim::new(100, 100, -120.0, 35.0, 0.1);
        assert_eq!(s.row_for_dim(&dim), dim.to_row(36.5));
        assert_eq!(s.col_for_dim(&dim), dim.to_col(-118.5));
    }
}
