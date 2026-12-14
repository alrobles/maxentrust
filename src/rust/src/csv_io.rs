//! Streaming CSV reader and column-oriented CSV writer, ported 1:1 from
//! `maxent/csv_reader.hpp` (`Csv.java`) and `maxent/csv_writer.hpp` (`CsvWriter.java`).

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::Path;

#[cfg(feature = "r-ffi")]
use savvy::{NullSexp, OwnedRealSexp, OwnedStringSexp, Sexp, savvy};

fn trim_ws(s: &str) -> String {
    s.trim_matches([' ', '\t', '\r', '\n']).to_string()
}

fn parse_double_flexible(s: &str) -> Result<f64, String> {
    let trimmed = s.trim();
    if let Ok(v) = trimmed.parse::<f64>() {
        return Ok(v);
    }
    let fixed = trimmed.replace(',', ".");
    fixed
        .parse::<f64>()
        .map_err(|e| format!("Invalid numeric value '{}': {}", s, e))
}

fn protect_csv_field(s: &str) -> String {
    if s.contains(',') && !(s.starts_with('"') && s.ends_with('"') && s.len() >= 2) {
        format!("\"{}\"", s)
    } else {
        s.to_string()
    }
}

/// Pure-Rust streaming CSV reader supporting comma/semicolon auto-detection,
/// multi-line quoted fields, and decimal-comma normalization.
pub struct CsvReaderCore {
    filename: String,
    reader: Option<BufReader<File>>,
    separator: char,
    european_mode: bool,
    line_num: usize,
    initialized: bool,
    has_header: bool,
    headers: Vec<String>,
    header_map: HashMap<String, usize>,
    current: Vec<String>,
}

impl CsvReaderCore {
    pub fn open(filename: &str, has_header: bool) -> Result<Self, String> {
        let mut resolved = filename.to_string();
        let file = match File::open(&resolved) {
            Ok(f) => f,
            Err(_) => {
                let lower = resolved.to_ascii_lowercase();
                if !lower.ends_with(".csv") {
                    let candidate = format!("{}.csv", resolved);
                    if let Ok(f2) = File::open(&candidate) {
                        resolved = candidate;
                        f2
                    } else {
                        return Err(format!("Cannot open CSV file: {}", candidate));
                    }
                } else {
                    return Err(format!("Cannot open CSV file: {}", resolved));
                }
            }
        };

        let mut instance = Self {
            filename: resolved.clone(),
            reader: Some(BufReader::new(file)),
            separator: ',',
            european_mode: false,
            line_num: 0,
            initialized: false,
            has_header,
            headers: Vec::new(),
            header_map: HashMap::new(),
            current: Vec::new(),
        };

        if has_header {
            let hdr = instance.read_tokens()?;
            if hdr.is_empty() {
                return Err(format!("Empty header in CSV file: {}", resolved));
            }
            for (i, h) in hdr.iter().enumerate() {
                instance.header_map.insert(h.clone(), i);
            }
            instance.headers = hdr;
        }

        Ok(instance)
    }

    pub fn headers(&self) -> &[String] {
        &self.headers
    }

    pub fn has_field(&self, name: &str) -> bool {
        self.header_map.contains_key(name)
    }

    pub fn field_index(&self, name: &str) -> Option<usize> {
        self.header_map.get(name).copied()
    }

    pub fn current_record(&self) -> &[String] {
        &self.current
    }

    pub fn line_number(&self) -> usize {
        self.line_num
    }

    pub fn file_name(&self) -> &str {
        &self.filename
    }

    pub fn close(&mut self) {
        self.reader = None;
    }

    pub fn next_record(&mut self) -> Result<bool, String> {
        loop {
            let mut tokens = self.read_tokens()?;
            if tokens.is_empty() {
                return Ok(false);
            }

            if self.european_mode {
                for t in &mut tokens {
                    *t = t.replace(',', ".");
                }
            }

            if !self.has_header || tokens.len() == self.headers.len() {
                self.current = tokens;
                return Ok(true);
            }
            // Skip malformed rows whose field count does not match header (Java Maxent behavior)
        }
    }

    pub fn read_double_column(&mut self, field: &str) -> Result<Vec<f64>, String> {
        let idx = self
            .field_index(field)
            .ok_or_else(|| format!("Field not found: {}", field))?;
        let mut out = Vec::new();
        while self.next_record()? {
            out.push(parse_double_flexible(&self.current[idx])?);
        }
        Ok(out)
    }

    fn read_tokens(&mut self) -> Result<Vec<String>, String> {
        let reader = match self.reader.as_mut() {
            Some(r) => r,
            None => return Ok(Vec::new()),
        };

        let mut tokens: Vec<String> = Vec::new();
        let mut token = String::new();
        let mut in_quote = false;

        loop {
            let mut line = String::new();
            let bytes = reader
                .read_line(&mut line)
                .map_err(|e| format!("Failed reading CSV '{}': {}", self.filename, e))?;

            if bytes == 0 {
                if tokens.is_empty() && token.is_empty() {
                    return Ok(Vec::new());
                }
                if in_quote {
                    return Err(format!(
                        "End of file reached while parsing {}",
                        self.filename
                    ));
                }
                tokens.push(trim_ws(&token));
                return Ok(tokens);
            }

            // Strip trailing line ending (\r\n or \n) matching std::getline
            if line.ends_with('\n') {
                line.pop();
                if line.ends_with('\r') {
                    line.pop();
                }
            }

            self.line_num += 1;

            if !self.initialized {
                if !line.contains(self.separator) && line.contains(';') {
                    self.european_mode = true;
                    self.separator = ';';
                }
                self.initialized = true;
            }

            for c in line.chars() {
                if c == '"' {
                    in_quote = !in_quote;
                } else if c == self.separator && !in_quote {
                    tokens.push(trim_ws(&token));
                    token.clear();
                } else {
                    token.push(c);
                }
            }

            if in_quote {
                token.push('\n');
            } else {
                tokens.push(trim_ws(&token));
                token.clear();
                if tokens.len() == 1 && tokens[0].is_empty() {
                    return Ok(Vec::new());
                }
                return Ok(tokens);
            }
        }
    }
}

/// Column-based streaming CSV writer matching `maxent/csv_writer.hpp`.
pub struct CsvWriterCore {
    filename: String,
    writer: Option<BufWriter<File>>,
    precision: usize,
    is_first_row: bool,
    is_empty_row: bool,
    columns: Vec<String>,
    column_map: HashMap<String, String>,
}

impl CsvWriterCore {
    pub fn open(filename: &str, append: bool, precision: i32) -> Result<Self, String> {
        let prec = precision.max(0) as usize;
        let mut columns = Vec::new();
        let mut column_map = HashMap::new();
        let mut is_first_row = true;

        if append && Path::new(filename).exists() {
            if let Ok(probe) = File::open(filename) {
                let mut br = BufReader::new(probe);
                let mut header_line = String::new();
                if let Ok(n) = br.read_line(&mut header_line) {
                    let trimmed_line = header_line.trim_matches(['\r', '\n']);
                    if n > 0 && !trimmed_line.is_empty() {
                        for raw_field in trimmed_line.split(',') {
                            let mut f = trim_ws(raw_field);
                            if f.starts_with('"') && f.ends_with('"') && f.len() >= 2 {
                                f = f[1..f.len() - 1].to_string();
                            }
                            column_map.insert(f.clone(), String::new());
                            columns.push(f);
                        }
                        is_first_row = false;
                    }
                }
            }
        }

        let file = if append {
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(filename)
        } else {
            OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(filename)
        }
        .map_err(|e| format!("Cannot open CSV file for writing '{}': {}", filename, e))?;

        Ok(Self {
            filename: filename.to_string(),
            writer: Some(BufWriter::new(file)),
            precision: prec,
            is_first_row,
            is_empty_row: true,
            columns,
            column_map,
        })
    }

    pub fn print_str(&mut self, column: &str, value: &str) {
        if !self.column_map.contains_key(column) {
            self.columns.push(column.to_string());
        }
        self.column_map
            .insert(column.to_string(), value.to_string());
        self.is_empty_row = false;
    }

    pub fn print_double(&mut self, column: &str, value: f64) {
        let formatted = format!("{:.prec$}", value, prec = self.precision);
        self.print_str(column, &formatted);
    }

    pub fn println(&mut self) -> Result<(), String> {
        if self.is_empty_row {
            return Ok(());
        }
        let out = self
            .writer
            .as_mut()
            .ok_or_else(|| format!("CSV writer for '{}' is already closed", self.filename))?;

        if self.is_first_row {
            for (i, col) in self.columns.iter().enumerate() {
                if i > 0 {
                    out.write_all(b",")
                        .map_err(|e| format!("CSV header write error: {}", e))?;
                }
                let p = protect_csv_field(col);
                out.write_all(p.as_bytes())
                    .map_err(|e| format!("CSV header write error: {}", e))?;
            }
            out.write_all(b"\n")
                .map_err(|e| format!("CSV header write error: {}", e))?;
            self.is_first_row = false;
        }

        for (i, col) in self.columns.iter().enumerate() {
            if i > 0 {
                out.write_all(b",")
                    .map_err(|e| format!("CSV row write error: {}", e))?;
            }
            if let Some(val) = self.column_map.get_mut(col) {
                if !val.is_empty() {
                    let p = protect_csv_field(val);
                    out.write_all(p.as_bytes())
                        .map_err(|e| format!("CSV row write error: {}", e))?;
                    val.clear();
                }
            }
        }
        out.write_all(b"\n")
            .map_err(|e| format!("CSV row write error: {}", e))?;
        out.flush()
            .map_err(|e| format!("CSV flush error: {}", e))?;
        self.is_empty_row = true;
        Ok(())
    }

    pub fn close(&mut self) -> Result<(), String> {
        if let Some(mut w) = self.writer.take() {
            w.flush()
                .map_err(|e| format!("CSV close flush error: {}", e))?;
        }
        Ok(())
    }
}

/// FFI wrapper for streaming CSV reader.
/// @noRd
#[cfg(feature = "r-ffi")]
#[savvy]
pub struct CsvReader {
    inner: CsvReaderCore,
}

#[cfg(feature = "r-ffi")]
#[savvy]
impl CsvReader {
    pub fn open(filename: &str, has_header: bool) -> savvy::Result<Self> {
        let inner = CsvReaderCore::open(filename, has_header).map_err(savvy::Error::new)?;
        Ok(Self { inner })
    }

    pub fn headers(&self) -> savvy::Result<Sexp> {
        let hdrs = self.inner.headers();
        let mut out = OwnedStringSexp::new(hdrs.len())?;
        for (i, h) in hdrs.iter().enumerate() {
            out.set_elt(i, h)?;
        }
        Ok(out.into())
    }

    pub fn next_record(&mut self) -> savvy::Result<Sexp> {
        let has_next = self.inner.next_record().map_err(savvy::Error::new)?;
        if !has_next {
            return Ok(NullSexp.into());
        }
        let rec = self.inner.current_record();
        let mut out = OwnedStringSexp::new(rec.len())?;
        for (i, field) in rec.iter().enumerate() {
            out.set_elt(i, field)?;
        }
        Ok(out.into())
    }

    pub fn read_double_column(&mut self, field: &str) -> savvy::Result<Sexp> {
        let vals = self
            .inner
            .read_double_column(field)
            .map_err(savvy::Error::new)?;
        let mut out = OwnedRealSexp::new(vals.len())?;
        for (i, &v) in vals.iter().enumerate() {
            out[i] = v;
        }
        Ok(out.into())
    }

    pub fn close(&mut self) -> savvy::Result<()> {
        self.inner.close();
        Ok(())
    }
}

/// FFI wrapper for streaming CSV writer.
/// @noRd
#[cfg(feature = "r-ffi")]
#[savvy]
pub struct CsvWriter {
    inner: CsvWriterCore,
}

#[cfg(feature = "r-ffi")]
#[savvy]
impl CsvWriter {
    pub fn open(filename: &str, append: bool, precision: i32) -> savvy::Result<Self> {
        let inner =
            CsvWriterCore::open(filename, append, precision).map_err(savvy::Error::new)?;
        Ok(Self { inner })
    }

    pub fn print_str(&mut self, column: &str, value: &str) -> savvy::Result<()> {
        self.inner.print_str(column, value);
        Ok(())
    }

    pub fn print_double(&mut self, column: &str, value: f64) -> savvy::Result<()> {
        self.inner.print_double(column, value);
        Ok(())
    }

    pub fn println(&mut self) -> savvy::Result<()> {
        self.inner.println().map_err(savvy::Error::new)
    }

    pub fn close(&mut self) -> savvy::Result<()> {
        self.inner.close().map_err(savvy::Error::new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_csv_path(tag: &str) -> String {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir()
            .join(format!("maxentrust_csv_{}_{}.csv", tag, nanos))
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn csv_writer_and_reader_roundtrip_and_append() {
        let path = temp_csv_path("roundtrip");
        {
            let mut w = CsvWriterCore::open(&path, false, 4).expect("open writer");
            w.print_str("species", "oak, live");
            w.print_double("score", 0.85123);
            w.println().expect("println 1");
            w.close().expect("close 1");
        }
        {
            let mut w2 = CsvWriterCore::open(&path, true, 4).expect("open append");
            w2.print_str("species", "pine");
            w2.print_double("score", 0.72);
            w2.println().expect("println 2");
            w2.close().expect("close 2");
        }

        let mut r = CsvReaderCore::open(&path, true).expect("open reader");
        assert_eq!(r.headers(), &["species", "score"]);
        assert!(r.next_record().unwrap());
        assert_eq!(r.current_record(), &["oak, live", "0.8512"]);
        assert!(r.next_record().unwrap());
        assert_eq!(r.current_record(), &["pine", "0.7200"]);
        assert!(!r.next_record().unwrap());
        r.close();

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn csv_european_semicolon_and_decimal_comma() {
        let path = temp_csv_path("euro");
        std::fs::write(&path, "species;lon;lat\noak;-118,5;36,25\npine;-119,0;37,5\n").unwrap();

        let mut r = CsvReaderCore::open(&path, true).expect("open euro");
        assert_eq!(r.headers(), &["species", "lon", "lat"]);
        let lats = r.read_double_column("lat").expect("read lat");
        assert_eq!(lats, vec![36.25, 37.5]);
        r.close();

        let _ = std::fs::remove_file(&path);
    }
}
