//! Species occurrence sample point, ported 1:1 from `maxent/sample.hpp`.

use std::collections::HashMap;

use crate::grid::GridDim;

/// Species occurrence sample point with coordinates, grid indices, and feature map.
#[derive(Debug, Clone)]
pub struct Sample {
    pub point: i32,
    pub row: i32,
    pub col: i32,
    pub lat: f64,
    pub lon: f64,
    pub name: String,
    pub feature_map: HashMap<String, f64>,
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
