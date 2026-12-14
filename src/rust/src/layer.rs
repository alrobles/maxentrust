//! Environmental layer metadata, ported 1:1 from `maxent/layer.hpp` (`Layer.java`).

#[cfg(feature = "r-ffi")]
use savvy::{OwnedListSexp, OwnedStringSexp, Sexp, savvy};

/// Layer type constants matching Java Maxent `Layer.java` and `maxentcpp` `Layer::Type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum LayerType {
    Unknown = 0,
    Continuous = 1,
    Categorical = 2,
    Bias = 3,
    Mask = 4,
    Probability = 5,
    Cumulative = 6,
    DebiasAvg = 7,
}

impl LayerType {
    pub const ALL: [LayerType; 8] = [
        LayerType::Unknown,
        LayerType::Continuous,
        LayerType::Categorical,
        LayerType::Bias,
        LayerType::Mask,
        LayerType::Probability,
        LayerType::Cumulative,
        LayerType::DebiasAvg,
    ];

    pub fn from_code(code: i32) -> Self {
        match code {
            1 => LayerType::Continuous,
            2 => LayerType::Categorical,
            3 => LayerType::Bias,
            4 => LayerType::Mask,
            5 => LayerType::Probability,
            6 => LayerType::Cumulative,
            7 => LayerType::DebiasAvg,
            _ => LayerType::Unknown,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            LayerType::Unknown => "Unknown",
            LayerType::Continuous => "Continuous",
            LayerType::Categorical => "Categorical",
            LayerType::Bias => "Bias",
            LayerType::Mask => "Mask",
            LayerType::Probability => "Probability",
            LayerType::Cumulative => "Cumulative",
            LayerType::DebiasAvg => "DebiasAvg",
        }
    }

    pub fn parse_str(s: &str) -> Self {
        for candidate in Self::ALL {
            if s.eq_ignore_ascii_case(candidate.as_str()) {
                return candidate;
            }
        }
        LayerType::Unknown
    }
}

/// Derive a layer name from a file path by stripping directory prefix and file extension.
/// Matches `Layer::name_from_path` in `layer.hpp`.
pub fn extract_layer_name_from_path(path: &str) -> String {
    let base = match path.rfind(['/', '\\']) {
        Some(idx) => &path[idx + 1..],
        None => path,
    };
    match base.rfind('.') {
        Some(dot) => base[..dot].to_string(),
        None => base.to_string(),
    }
}

/// Pure-Rust environmental layer metadata object.
/// @noRd
#[cfg(feature = "r-ffi")]
#[savvy]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    pub(crate) name: String,
    pub(crate) layer_type: LayerType,
}

/// Pure-Rust environmental layer metadata object.
#[cfg(not(feature = "r-ffi"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    pub(crate) name: String,
    pub(crate) layer_type: LayerType,
}

impl Layer {
    pub fn new_internal(name: impl Into<String>, layer_type: LayerType) -> Self {
        Self {
            name: name.into(),
            layer_type,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn layer_type(&self) -> LayerType {
        self.layer_type
    }

    pub fn type_code(&self) -> i32 {
        self.layer_type as i32
    }

    pub fn type_name(&self) -> &'static str {
        self.layer_type.as_str()
    }
}

#[cfg(feature = "r-ffi")]
#[savvy]
impl Layer {
    pub fn create(name: &str, type_str: &str) -> savvy::Result<Self> {
        Ok(Self {
            name: name.to_string(),
            layer_type: LayerType::parse_str(type_str),
        })
    }

    pub fn info(&self) -> savvy::Result<Sexp> {
        let mut out = OwnedListSexp::new(2, true)?;

        let mut nm = OwnedStringSexp::new(1)?;
        nm.set_elt(0, &self.name)?;
        out.set_name_and_value(0, "name", nm)?;

        let mut tp = OwnedStringSexp::new(1)?;
        tp.set_elt(0, self.type_name())?;
        out.set_name_and_value(1, "type", tp)?;

        Ok(out.into())
    }
}

/// Internal FFI helper for `layer_name_from_path`.
/// @noRd
#[cfg(feature = "r-ffi")]
#[savvy]
pub fn rust_layer_name_from_path(path: &str) -> savvy::Result<Sexp> {
    let name = extract_layer_name_from_path(path);
    let mut out = OwnedStringSexp::new(1)?;
    out.set_elt(0, &name)?;
    Ok(out.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_type_parsing_and_codes() {
        assert_eq!(LayerType::parse_str("Continuous"), LayerType::Continuous);
        assert_eq!(LayerType::parse_str("categorical"), LayerType::Categorical);
        assert_eq!(LayerType::parse_str("MASK"), LayerType::Mask);
        assert_eq!(LayerType::parse_str("debiasavg"), LayerType::DebiasAvg);
        assert_eq!(LayerType::parse_str("invalid"), LayerType::Unknown);
        assert_eq!(LayerType::from_code(2), LayerType::Categorical);
        assert_eq!(LayerType::from_code(99), LayerType::Unknown);
    }

    #[test]
    fn name_from_path_strips_dir_and_ext() {
        assert_eq!(extract_layer_name_from_path("/data/bio1.asc"), "bio1");
        assert_eq!(
            extract_layer_name_from_path("C:\\rasters\\temperature.tif"),
            "temperature"
        );
        assert_eq!(extract_layer_name_from_path("noext"), "noext");
        assert_eq!(
            extract_layer_name_from_path("/a/b/my.grid.asc"),
            "my.grid"
        );
    }
}
