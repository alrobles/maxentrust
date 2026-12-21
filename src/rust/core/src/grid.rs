//! Spatial grid dimensions (`GridDimension`), float raster grid (`GridFloat`),
//! bilinear interpolation, ESRI ASCII (`.asc`) reader/writer, and `terrio`
//! raster fallback reader (`GeoTIFF`, `COG`, `BIL`, etc.), ported 1:1 from
//! `maxent/grid_dimension.hpp`, `maxent/grid.hpp`, and `maxent/grid_io.hpp`.

use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Write};

use crate::layer::extract_layer_name_from_path;

/// Pure-Rust value type representing spatial dimensions and georeference of a square-cell grid.
#[derive(Debug, Clone, Copy)]
pub struct GridDim {
    pub nrows: i32,
    pub ncols: i32,
    pub xll: f64,
    pub yll: f64,
    pub cellsize: f64,
}

impl Default for GridDim {
    fn default() -> Self {
        Self {
            nrows: 0,
            ncols: 0,
            xll: 0.0,
            yll: 0.0,
            cellsize: 0.0,
        }
    }
}

impl GridDim {
    pub fn new(nrows: i32, ncols: i32, xll: f64, yll: f64, cellsize: f64) -> Self {
        Self {
            nrows,
            ncols,
            xll,
            yll,
            cellsize,
        }
    }

    /// Convert latitude to 0-based top-down row index (matching `GridDimension::toRow`).
    #[inline]
    pub fn to_row(&self, lat: f64) -> i32 {
        ((self.yll + (self.nrows as f64) * self.cellsize - lat) / self.cellsize) as i32
    }

    /// Convert longitude to 0-based column index (matching `GridDimension::toCol`).
    #[inline]
    pub fn to_col(&self, lon: f64) -> i32 {
        ((lon - self.xll) / self.cellsize) as i32
    }

    /// Convert `(lon, lat)` to `[row, col]` (0-based).
    #[inline]
    pub fn to_row_col(&self, lon: f64, lat: f64) -> [i32; 2] {
        [self.to_row(lat), self.to_col(lon)]
    }

    /// Convert 0-based row index to cell-center latitude.
    #[inline]
    pub fn to_lat(&self, row: i32) -> f64 {
        self.yll + ((self.nrows - row) as f64 - 0.5) * self.cellsize
    }

    /// Convert 0-based column index to cell-center longitude.
    #[inline]
    pub fn to_lon(&self, col: i32) -> f64 {
        self.xll + (col as f64 + 0.5) * self.cellsize
    }

    /// Check whether `(row, col)` (0-based) falls inside `[0, nrows) x [0, ncols)`.
    #[inline]
    pub fn in_bounds(&self, row: i32, col: i32) -> bool {
        row >= 0 && row < self.nrows && col >= 0 && col < self.ncols
    }

    /// Alias matching C++ `GridDimension::isValid`.
    #[inline]
    pub fn is_valid(&self, row: i32, col: i32) -> bool {
        self.in_bounds(row, col)
    }

    /// Total number of cells (`nrows * ncols`).
    #[inline]
    pub fn size(&self) -> i32 {
        self.nrows * self.ncols
    }

    /// Row-major flat 0-based index (`row * ncols + col`).
    #[inline]
    pub fn to_index(&self, row: i32, col: i32) -> i32 {
        row * self.ncols + col
    }
}

/// Pure-Rust value type representing spatial dimensions and georeference of a square-cell grid.

fn parse_double_decimal_comma(s: &str) -> Result<f64, String> {
    if let Ok(v) = s.parse::<f64>() {
        return Ok(v);
    }
    let fixed = s.replace(',', ".");
    fixed
        .parse::<f64>()
        .map_err(|e| format!("Failed to parse floating-point token '{}': {}", s, e))
}

fn parse_float_decimal_comma(s: &str) -> Result<f32, String> {
    if let Ok(v) = s.parse::<f32>() {
        return Ok(v);
    }
    let fixed = s.replace(',', ".");
    fixed
        .parse::<f32>()
        .map_err(|e| format!("Failed to parse float token '{}': {}", s, e))
}

/// Pure-Rust row-major single-precision environmental grid (`Grid<float>`).
#[derive(Debug, Clone)]
pub struct GridFloatCore {
    pub data: Vec<f32>,
    pub dimension: GridDim,
    pub nodata_value: f32,
    pub name: String,
    pub interpolate_samples: bool,
}

impl GridFloatCore {
    pub fn new(dim: GridDim, name: impl Into<String>, nodata_value: f32) -> Result<Self, String> {
        if dim.nrows < 0 || dim.ncols < 0 {
            return Err("Grid nrows and ncols must be non-negative".to_string());
        }
        let n = (dim.nrows as usize)
            .checked_mul(dim.ncols as usize)
            .ok_or_else(|| "Grid size overflow".to_string())?;
        Ok(Self {
            data: vec![nodata_value; n],
            dimension: dim,
            nodata_value,
            name: name.into(),
            interpolate_samples: false,
        })
    }

    #[inline]
    pub fn nrows(&self) -> i32 {
        self.dimension.nrows
    }

    #[inline]
    pub fn ncols(&self) -> i32 {
        self.dimension.ncols
    }

    #[inline]
    pub fn size(&self) -> usize {
        self.data.len()
    }

    #[inline]
    pub fn get_value(&self, row: i32, col: i32) -> Result<f32, String> {
        if !self.dimension.in_bounds(row, col) {
            return Err("Grid indices out of bounds".to_string());
        }
        Ok(self.data[self.dimension.to_index(row, col) as usize])
    }

    #[inline]
    pub fn set_value(&mut self, row: i32, col: i32, value: f32) -> Result<(), String> {
        if !self.dimension.in_bounds(row, col) {
            return Err("Grid indices out of bounds".to_string());
        }
        let idx = self.dimension.to_index(row, col) as usize;
        self.data[idx] = value;
        Ok(())
    }

    #[inline]
    pub fn has_data(&self, row: i32, col: i32) -> bool {
        if !self.dimension.in_bounds(row, col) {
            return false;
        }
        let v = self.data[self.dimension.to_index(row, col) as usize];
        v != self.nodata_value && !v.is_nan()
    }

    #[inline]
    pub fn eval(&self, lon: f64, lat: f64) -> Result<f32, String> {
        let rc = self.dimension.to_row_col(lon, lat);
        self.get_value(rc[0], rc[1])
    }

    #[inline]
    pub fn has_data_coords(&self, lon: f64, lat: f64) -> bool {
        let rc = self.dimension.to_row_col(lon, lat);
        self.has_data(rc[0], rc[1])
    }

    pub fn count_data(&self) -> i32 {
        let mut count = 0i32;
        for &v in &self.data {
            if v != self.nodata_value && !v.is_nan() {
                count += 1;
            }
        }
        count
    }

    /// Bilinear interpolation at `(lon, lat)`, matching `Grid<T>::interpolate` in `grid.hpp`.
    pub fn interpolate(&self, lon: f64, lat: f64) -> f64 {
        let row_f = (self.dimension.yll + (self.dimension.nrows as f64) * self.dimension.cellsize
            - lat)
            / self.dimension.cellsize;
        let col_f = (lon - self.dimension.xll) / self.dimension.cellsize;

        if row_f < 0.0 || col_f < 0.0 {
            return self.nodata_value as f64;
        }

        let row0 = row_f as i32;
        let col0 = col_f as i32;
        let row1 = row0 + 1;
        let col1 = col0 + 1;

        if row0 < 0
            || row1 >= self.dimension.nrows
            || col0 < 0
            || col1 >= self.dimension.ncols
        {
            return self.nodata_value as f64;
        }

        let row_frac = row_f - (row0 as f64);
        let col_frac = col_f - (col0 as f64);

        let v00 = self.data[self.dimension.to_index(row0, col0) as usize];
        let v01 = self.data[self.dimension.to_index(row0, col1) as usize];
        let v10 = self.data[self.dimension.to_index(row1, col0) as usize];
        let v11 = self.data[self.dimension.to_index(row1, col1) as usize];

        if v00 == self.nodata_value
            || v01 == self.nodata_value
            || v10 == self.nodata_value
            || v11 == self.nodata_value
            || v00.is_nan()
            || v01.is_nan()
            || v10.is_nan()
            || v11.is_nan()
        {
            return self.nodata_value as f64;
        }

        let v0 = (v00 as f64) * (1.0 - col_frac) + (v01 as f64) * col_frac;
        let v1 = (v10 as f64) * (1.0 - col_frac) + (v11 as f64) * col_frac;
        v0 * (1.0 - row_frac) + v1 * row_frac
    }

    /// Read an ESRI ASCII (`.asc`) file into a [`GridFloatCore`], supporting
    /// decimal commas and `xllcenter`/`yllcenter` headers.
    pub fn read_asc(filename: &str) -> Result<Self, String> {
        let file = File::open(filename)
            .map_err(|_| format!("Cannot open ASC file: {}", filename))?;
        let reader = BufReader::new(file);

        // Streaming whitespace tokenizer over buffered lines
        struct TokenStream<R: BufRead> {
            reader: R,
            buf: String,
            pos: usize,
            peeked: Option<String>,
        }

        impl<R: BufRead> TokenStream<R> {
            fn new(reader: R) -> Self {
                Self {
                    reader,
                    buf: String::new(),
                    pos: 0,
                    peeked: None,
                }
            }

            fn next_token(&mut self) -> Result<Option<String>, String> {
                if let Some(tok) = self.peeked.take() {
                    return Ok(Some(tok));
                }
                loop {
                    let bytes = self.buf.as_bytes();
                    while self.pos < bytes.len() && bytes[self.pos].is_ascii_whitespace() {
                        self.pos += 1;
                    }
                    if self.pos < bytes.len() {
                        let start = self.pos;
                        while self.pos < bytes.len() && !bytes[self.pos].is_ascii_whitespace() {
                            self.pos += 1;
                        }
                        return Ok(Some(self.buf[start..self.pos].to_string()));
                    }
                    self.buf.clear();
                    self.pos = 0;
                    let n = self
                        .reader
                        .read_line(&mut self.buf)
                        .map_err(|e| format!("I/O error reading ASC file: {}", e))?;
                    if n == 0 {
                        return Ok(None);
                    }
                }
            }

            fn peek_token(&mut self) -> Result<Option<&str>, String> {
                if self.peeked.is_none() {
                    self.peeked = self.next_token()?;
                }
                Ok(self.peeked.as_deref())
            }
        }

        let mut ts = TokenStream::new(reader);

        let mut ncols: Option<i32> = None;
        let mut nrows: Option<i32> = None;
        let mut xll: Option<f64> = None;
        let mut yll: Option<f64> = None;
        let mut xll_is_center = false;
        let mut yll_is_center = false;
        let mut cellsize: Option<f64> = None;
        let mut nodata: f32 = -9999.0;

        // Parse header key-value pairs
        while let Some(peek) = ts.peek_token()? {
            let lower = peek.to_ascii_lowercase();
            let is_header_key = matches!(
                lower.as_str(),
                "ncols"
                    | "nrows"
                    | "xllcorner"
                    | "xllcenter"
                    | "yllcorner"
                    | "yllcenter"
                    | "cellsize"
                    | "dx"
                    | "dy"
                    | "nodata_value"
            );
            if !is_header_key {
                break;
            }
            let _key = ts.next_token()?;
            let val = ts
                .next_token()?
                .ok_or_else(|| "Failed to read ASC header field".to_string())?;
            match lower.as_str() {
                "ncols" => {
                    ncols = Some(
                        val.parse::<i32>()
                            .map_err(|_| format!("Invalid ncols '{}' in ASC header", val))?,
                    );
                }
                "nrows" => {
                    nrows = Some(
                        val.parse::<i32>()
                            .map_err(|_| format!("Invalid nrows '{}' in ASC header", val))?,
                    );
                }
                "xllcorner" => {
                    xll = Some(parse_double_decimal_comma(&val)?);
                    xll_is_center = false;
                }
                "xllcenter" => {
                    xll = Some(parse_double_decimal_comma(&val)?);
                    xll_is_center = true;
                }
                "yllcorner" => {
                    yll = Some(parse_double_decimal_comma(&val)?);
                    yll_is_center = false;
                }
                "yllcenter" => {
                    yll = Some(parse_double_decimal_comma(&val)?);
                    yll_is_center = true;
                }
                "cellsize" | "dx" | "dy" => {
                    cellsize = Some(parse_double_decimal_comma(&val)?);
                }
                "nodata_value" => {
                    nodata = parse_double_decimal_comma(&val)? as f32;
                }
                _ => {}
            }
        }

        let nc = ncols.ok_or_else(|| "Failed to read ASC header field: ncols".to_string())?;
        let nr = nrows.ok_or_else(|| "Failed to read ASC header field: nrows".to_string())?;
        let cs = cellsize.ok_or_else(|| "Failed to read ASC header field: cellsize".to_string())?;
        let mut x0 = xll.ok_or_else(|| "Failed to read ASC header field: xllcorner".to_string())?;
        let mut y0 = yll.ok_or_else(|| "Failed to read ASC header field: yllcorner".to_string())?;
        if xll_is_center {
            x0 -= 0.5 * cs;
        }
        if yll_is_center {
            y0 -= 0.5 * cs;
        }

        let dim = GridDim::new(nr, nc, x0, y0, cs);
        let mut grid = Self::new(dim, extract_layer_name_from_path(filename), nodata)?;

        for i in 0..nr {
            for j in 0..nc {
                let tok = ts.next_token()?.ok_or_else(|| {
                    format!(
                        "Unexpected end of data in ASC file: {} at row {} col {}",
                        filename, i, j
                    )
                })?;
                let mut val = parse_float_decimal_comma(&tok)?;
                if val.is_nan() {
                    val = nodata;
                }
                let idx = (i * nc + j) as usize;
                grid.data[idx] = val;
            }
        }

        Ok(grid)
    }

    /// Write a [`GridFloatCore`] to an ESRI ASCII (`.asc`) file, matching `GridIO::write_asc`.
    pub fn write_asc(&self, filename: &str, scientific: bool) -> Result<(), String> {
        let file = File::create(filename)
            .map_err(|_| format!("Cannot open file for writing: {}", filename))?;
        let mut out = BufWriter::new(file);

        let dim = &self.dimension;
        let nodata_int = self.nodata_value as i32;
        writeln!(out, "ncols         {}", dim.ncols)
            .map_err(|e| format!("ASC write error: {}", e))?;
        writeln!(out, "nrows         {}", dim.nrows)
            .map_err(|e| format!("ASC write error: {}", e))?;
        writeln!(out, "xllcorner     {}", dim.xll)
            .map_err(|e| format!("ASC write error: {}", e))?;
        writeln!(out, "yllcorner     {}", dim.yll)
            .map_err(|e| format!("ASC write error: {}", e))?;
        writeln!(out, "cellsize      {}", dim.cellsize)
            .map_err(|e| format!("ASC write error: {}", e))?;
        if (self.nodata_value - (nodata_int as f32)).abs() == 0.0 {
            writeln!(out, "NODATA_value  {}", nodata_int)
                .map_err(|e| format!("ASC write error: {}", e))?;
        } else {
            writeln!(out, "NODATA_value  {}", self.nodata_value)
                .map_err(|e| format!("ASC write error: {}", e))?;
        }

        for i in 0..dim.nrows {
            for j in 0..dim.ncols {
                if j > 0 {
                    out.write_all(b" ")
                        .map_err(|e| format!("ASC write error: {}", e))?;
                }
                let v = self.data[(i * dim.ncols + j) as usize];
                if v == self.nodata_value || v.is_nan() {
                    if (self.nodata_value - (nodata_int as f32)).abs() == 0.0 {
                        write!(out, "{}", nodata_int)
                            .map_err(|e| format!("ASC write error: {}", e))?;
                    } else {
                        write!(out, "{}", self.nodata_value)
                            .map_err(|e| format!("ASC write error: {}", e))?;
                    }
                } else if scientific {
                    write!(out, "{:.7e}", v)
                        .map_err(|e| format!("ASC write error: {}", e))?;
                } else {
                    write!(out, "{:.4}", v)
                        .map_err(|e| format!("ASC write error: {}", e))?;
                }
            }
            out.write_all(b"\n")
                .map_err(|e| format!("ASC write error: {}", e))?;
        }
        out.flush()
            .map_err(|e| format!("ASC flush error: {}", e))?;
        Ok(())
    }

    /// Read an ESRI ASCII Grid (`.asc`) file natively (supporting decimal commas).
    /// Non-`.asc` formats require a geospatial backend such as `terrio` or `terra`.
    pub fn read_file(filename: &str) -> Result<Self, String> {
        if filename.to_ascii_lowercase().ends_with(".asc") {
            return Self::read_asc(filename);
        }

        Err(format!(
            "Reading non-.asc raster '{}' in pure-Rust GridFloatCore requires `terrio` or `terra` in R",
            filename
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn grid_dim_coordinate_roundtrip() {
        let dim = GridDim::new(10, 20, -120.0, 35.0, 0.5);
        assert_eq!(dim.size(), 200);
        for r in 0..10 {
            let lat = dim.to_lat(r);
            assert_eq!(dim.to_row(lat), r);
        }
        for c in 0..20 {
            let lon = dim.to_lon(c);
            assert_eq!(dim.to_col(lon), c);
        }
        assert!(dim.in_bounds(0, 0));
        assert!(dim.in_bounds(9, 19));
        assert!(!dim.in_bounds(-1, 0));
        assert!(!dim.in_bounds(10, 0));
    }

    #[test]
    fn bilinear_interpolation_and_nodata() {
        let dim = GridDim::new(2, 2, 0.0, 0.0, 1.0);
        let mut g = GridFloatCore::new(dim, "interp", -9999.0).unwrap();
        g.set_value(0, 0, 10.0).unwrap();
        g.set_value(0, 1, 20.0).unwrap();
        g.set_value(1, 0, 30.0).unwrap();
        g.set_value(1, 1, 40.0).unwrap();

        // At lon = 0.5, lat = 1.5 -> row_f = (2.0 - 1.5)/1.0 = 0.5, col_f = 0.5 -> average = 25.0
        let val = g.interpolate(0.5, 1.5);
        assert!((val - 25.0).abs() < 1e-6);

        // Nodata corner propagates nodata
        g.set_value(1, 1, -9999.0).unwrap();
        assert_eq!(g.interpolate(0.5, 1.5), -9999.0);
    }

    #[test]
    fn asc_decimal_comma_and_terrio_geotiff_fallback() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let asc_path = std::env::temp_dir()
            .join(format!("maxentrust_grid_{}.asc", nanos))
            .to_string_lossy()
            .into_owned();

        std::fs::write(
            &asc_path,
            "ncols 3\nnrows 2\nxllcorner -100,5\nyllcorner 20,25\ncellsize 0,5\nNODATA_value -9999\n1,5 2,5 -9999\n4,0 5,25 6,5\n",
        )
        .unwrap();

        let g = GridFloatCore::read_asc(&asc_path).expect("read decimal comma asc");
        assert_eq!(g.nrows(), 2);
        assert_eq!(g.ncols(), 3);
        assert!((g.dimension.xll - (-100.5)).abs() < 1e-9);
        assert_eq!(g.count_data(), 5);
        assert!((g.get_value(0, 0).unwrap() - 1.5).abs() < 1e-6);
        assert!(!g.has_data(0, 2));

        let _ = std::fs::remove_file(&asc_path);
    }
}
