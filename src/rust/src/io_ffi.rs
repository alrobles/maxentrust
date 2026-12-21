//! Savvy FFI wrappers for `Sample`, `Layer`, `CsvReader`, `CsvWriter`, `GridDimension`, and `GridFloat`.

use savvy::{
    IntegerSexp, NotAvailableValue, NullSexp, OwnedIntegerSexp, OwnedListSexp, OwnedLogicalSexp,
    OwnedRealSexp, OwnedStringSexp, RealSexp, Sexp, savvy,
};

use maxentrust::csv_io::{CsvReaderCore, CsvWriterCore};
use maxentrust::grid::{GridDim, GridFloatCore};
use maxentrust::layer::{LayerType, extract_layer_name_from_path};

/// Species occurrence sample point with coordinates, grid indices, and feature map.
/// @noRd
#[savvy]
#[derive(Debug, Clone)]
pub struct Sample {
    pub(crate) inner: maxentrust::sample::Sample,
}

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
        Ok(Self {
            inner: maxentrust::sample::Sample::new_internal(point, row, col, lat, lon, name),
        })
    }

    pub fn info(&self) -> savvy::Result<Sexp> {
        let mut out = OwnedListSexp::new(6, true)?;

        let mut pt = OwnedIntegerSexp::new(1)?;
        pt[0] = self.inner.point();
        out.set_name_and_value(0, "point", pt)?;

        let mut r = OwnedIntegerSexp::new(1)?;
        r[0] = self.inner.row();
        out.set_name_and_value(1, "row", r)?;

        let mut c = OwnedIntegerSexp::new(1)?;
        c[0] = self.inner.col();
        out.set_name_and_value(2, "col", c)?;

        let mut lat = OwnedRealSexp::new(1)?;
        lat[0] = self.inner.lat();
        out.set_name_and_value(3, "lat", lat)?;

        let mut lon = OwnedRealSexp::new(1)?;
        lon[0] = self.inner.lon();
        out.set_name_and_value(4, "lon", lon)?;

        let mut nm = OwnedStringSexp::new(1)?;
        nm.set_elt(0, self.inner.name())?;
        out.set_name_and_value(5, "name", nm)?;

        Ok(out.into())
    }

    pub fn set_feature(&mut self, feature_name: &str, value: f64) -> savvy::Result<()> {
        self.inner.set_feature_val(feature_name, value);
        Ok(())
    }

    pub fn get_feature(&self, feature_name: &str, default_val: f64) -> savvy::Result<Sexp> {
        let mut out = OwnedRealSexp::new(1)?;
        out[0] = self.inner.get_feature_or(feature_name, default_val);
        Ok(out.into())
    }
}

/// Pure-Rust environmental layer metadata object.
/// @noRd
#[savvy]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    pub(crate) inner: maxentrust::layer::Layer,
}

#[savvy]
impl Layer {
    pub fn create(name: &str, type_str: &str) -> savvy::Result<Self> {
        Ok(Self {
            inner: maxentrust::layer::Layer::new_internal(name, LayerType::parse_str(type_str)),
        })
    }

    pub fn info(&self) -> savvy::Result<Sexp> {
        let mut out = OwnedListSexp::new(2, true)?;

        let mut nm = OwnedStringSexp::new(1)?;
        nm.set_elt(0, self.inner.name())?;
        out.set_name_and_value(0, "name", nm)?;

        let mut tp = OwnedStringSexp::new(1)?;
        tp.set_elt(0, self.inner.type_name())?;
        out.set_name_and_value(1, "type", tp)?;

        Ok(out.into())
    }
}

/// Internal FFI helper for `layer_name_from_path`.
/// @noRd
#[savvy]
pub fn rust_layer_name_from_path(path: &str) -> savvy::Result<Sexp> {
    let name = extract_layer_name_from_path(path);
    let mut out = OwnedStringSexp::new(1)?;
    out.set_elt(0, &name)?;
    Ok(out.into())
}

/// FFI wrapper for streaming CSV reader.
/// @noRd
#[savvy]
pub struct CsvReader {
    inner: CsvReaderCore,
}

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
#[savvy]
pub struct CsvWriter {
    inner: CsvWriterCore,
}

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

/// FFI wrapper for `GridDimension`.
/// @noRd
#[savvy]
#[derive(Debug, Clone, Copy)]
pub struct GridDimension {
    pub(crate) inner: GridDim,
}

#[savvy]
impl GridDimension {
    pub fn create(
        nrows: i32,
        ncols: i32,
        xll: f64,
        yll: f64,
        cellsize: f64,
    ) -> savvy::Result<Self> {
        Ok(Self {
            inner: GridDim::new(nrows, ncols, xll, yll, cellsize),
        })
    }

    pub fn info(&self) -> savvy::Result<Sexp> {
        let mut out = OwnedListSexp::new(6, true)?;

        let mut nr = OwnedIntegerSexp::new(1)?;
        nr[0] = self.inner.nrows;
        out.set_name_and_value(0, "nrows", nr)?;

        let mut nc = OwnedIntegerSexp::new(1)?;
        nc[0] = self.inner.ncols;
        out.set_name_and_value(1, "ncols", nc)?;

        let mut xll = OwnedRealSexp::new(1)?;
        xll[0] = self.inner.xll;
        out.set_name_and_value(2, "xll", xll)?;

        let mut yll = OwnedRealSexp::new(1)?;
        yll[0] = self.inner.yll;
        out.set_name_and_value(3, "yll", yll)?;

        let mut cs = OwnedRealSexp::new(1)?;
        cs[0] = self.inner.cellsize;
        out.set_name_and_value(4, "cellsize", cs)?;

        let mut sz = OwnedIntegerSexp::new(1)?;
        sz[0] = self.inner.size();
        out.set_name_and_value(5, "size", sz)?;

        Ok(out.into())
    }

    pub fn coords_to_rowcol(&self, lon: f64, lat: f64) -> savvy::Result<Sexp> {
        let rc = self.inner.to_row_col(lon, lat);
        let mut out = OwnedIntegerSexp::new(2)?;
        out[0] = rc[0];
        out[1] = rc[1];
        Ok(out.into())
    }
}

/// FFI wrapper for `GridFloat` (`Grid<float>`).
/// @noRd
#[savvy]
pub struct GridFloat {
    pub(crate) inner: GridFloatCore,
}

#[savvy]
impl GridFloat {
    pub fn create(dim: &GridDimension, name: &str, nodata_value: f64) -> savvy::Result<Self> {
        let inner = GridFloatCore::new(dim.inner, name, nodata_value as f32)
            .map_err(savvy::Error::new)?;
        Ok(Self { inner })
    }

    pub fn from_matrix_col_major(
        mat: RealSexp,
        nrows: i32,
        ncols: i32,
        xll: f64,
        yll: f64,
        cellsize: f64,
        nodata: f64,
        name: &str,
    ) -> savvy::Result<Self> {
        if nrows < 0 || ncols < 0 {
            return Err(savvy::Error::new("Matrix dimensions must be non-negative"));
        }
        let nr = nrows as usize;
        let nc = ncols as usize;
        let slice = mat.as_slice();
        if slice.len() != nr * nc {
            return Err(savvy::Error::new(
                "Matrix buffer length does not match nrows * ncols",
            ));
        }
        let nd = nodata as f32;
        let dim = GridDim::new(nrows, ncols, xll, yll, cellsize);
        let mut inner = GridFloatCore::new(dim, name, nd).map_err(savvy::Error::new)?;
        for j in 0..nc {
            let col_off = j * nr;
            for i in 0..nr {
                let v = slice[col_off + i];
                inner.data[i * nc + j] = if v.is_na() || v.is_nan() {
                    nd
                } else {
                    v as f32
                };
            }
        }
        Ok(Self { inner })
    }

    pub fn set_from_matrix_col_major(
        &mut self,
        mat: RealSexp,
        nrows: i32,
        ncols: i32,
    ) -> savvy::Result<()> {
        if nrows != self.inner.nrows() || ncols != self.inner.ncols() {
            return Err(savvy::Error::new(
                "Matrix dimensions don't match grid dimensions",
            ));
        }
        let nr = nrows as usize;
        let nc = ncols as usize;
        let slice = mat.as_slice();
        if slice.len() != nr * nc {
            return Err(savvy::Error::new(
                "Matrix dimensions don't match grid dimensions",
            ));
        }
        let nd = self.inner.nodata_value;
        for j in 0..nc {
            let col_off = j * nr;
            for i in 0..nr {
                let v = slice[col_off + i];
                self.inner.data[i * nc + j] = if v.is_na() || v.is_nan() {
                    nd
                } else {
                    v as f32
                };
            }
        }
        Ok(())
    }

    pub fn to_matrix_raw(&self) -> savvy::Result<Sexp> {
        let nr = self.inner.nrows() as usize;
        let nc = self.inner.ncols() as usize;
        let mut out = OwnedRealSexp::new(nr * nc)?;
        for j in 0..nc {
            let col_off = j * nr;
            for i in 0..nr {
                out[col_off + i] = self.inner.data[i * nc + j] as f64;
            }
        }
        out.set_dim(&[nr as i32, nc as i32])?;
        Ok(out.into())
    }

    pub fn to_matrix_na(&self) -> savvy::Result<Sexp> {
        let nr = self.inner.nrows() as usize;
        let nc = self.inner.ncols() as usize;
        let nd = self.inner.nodata_value;
        let mut out = OwnedRealSexp::new(nr * nc)?;
        for j in 0..nc {
            let col_off = j * nr;
            for i in 0..nr {
                let v = self.inner.data[i * nc + j];
                if v == nd || v.is_nan() {
                    out.set_na(col_off + i)?;
                } else {
                    out[col_off + i] = v as f64;
                }
            }
        }
        out.set_dim(&[nr as i32, nc as i32])?;
        Ok(out.into())
    }

    pub fn get_value(&self, row: i32, col: i32) -> savvy::Result<Sexp> {
        let v = self
            .inner
            .get_value(row, col)
            .map_err(savvy::Error::new)?;
        let mut out = OwnedRealSexp::new(1)?;
        out[0] = v as f64;
        Ok(out.into())
    }

    pub fn set_value(&mut self, row: i32, col: i32, value: f64) -> savvy::Result<()> {
        let v = if value.is_na() || value.is_nan() {
            self.inner.nodata_value
        } else {
            value as f32
        };
        self.inner
            .set_value(row, col, v)
            .map_err(savvy::Error::new)
    }

    pub fn has_data(&self, row: i32, col: i32) -> savvy::Result<Sexp> {
        let mut out = OwnedLogicalSexp::new(1)?;
        out.set_elt(0, self.inner.has_data(row, col))?;
        Ok(out.into())
    }

    pub fn get_values_batch(&self, rows: IntegerSexp, cols: IntegerSexp) -> savvy::Result<Sexp> {
        let r_slice = rows.as_slice();
        let c_slice = cols.as_slice();
        if r_slice.len() != c_slice.len() {
            return Err(savvy::Error::new("rows and cols must have the same length"));
        }
        let n = r_slice.len();
        let nrows = self.inner.nrows();
        let ncols = self.inner.ncols();
        let mut out = OwnedRealSexp::new(n)?;
        for i in 0..n {
            let row = r_slice[i];
            let col = c_slice[i];
            if row.is_na()
                || col.is_na()
                || row < 0
                || row >= nrows
                || col < 0
                || col >= ncols
            {
                return Err(savvy::Error::new(format!(
                    "row/col index out of bounds at position {}: row={}, col={}",
                    i + 1,
                    row,
                    col
                )));
            }
            if self.inner.has_data(row, col) {
                let idx = (row * ncols + col) as usize;
                out[i] = self.inner.data[idx] as f64;
            } else {
                out.set_na(i)?;
            }
        }
        Ok(out.into())
    }

    pub fn info(&self) -> savvy::Result<Sexp> {
        let dim = &self.inner.dimension;
        let mut out = OwnedListSexp::new(8, true)?;

        let mut nr = OwnedIntegerSexp::new(1)?;
        nr[0] = dim.nrows;
        out.set_name_and_value(0, "nrows", nr)?;

        let mut nc = OwnedIntegerSexp::new(1)?;
        nc[0] = dim.ncols;
        out.set_name_and_value(1, "ncols", nc)?;

        let mut xll = OwnedRealSexp::new(1)?;
        xll[0] = dim.xll;
        out.set_name_and_value(2, "xll", xll)?;

        let mut yll = OwnedRealSexp::new(1)?;
        yll[0] = dim.yll;
        out.set_name_and_value(3, "yll", yll)?;

        let mut cs = OwnedRealSexp::new(1)?;
        cs[0] = dim.cellsize;
        out.set_name_and_value(4, "cellsize", cs)?;

        let mut nd = OwnedRealSexp::new(1)?;
        nd[0] = self.inner.nodata_value as f64;
        out.set_name_and_value(5, "nodata", nd)?;

        let mut nm = OwnedStringSexp::new(1)?;
        nm.set_elt(0, &self.inner.name)?;
        out.set_name_and_value(6, "name", nm)?;

        let mut cd = OwnedIntegerSexp::new(1)?;
        cd[0] = self.inner.count_data();
        out.set_name_and_value(7, "count_data", cd)?;

        Ok(out.into())
    }

    pub fn read_asc(filename: &str) -> savvy::Result<Self> {
        let inner = GridFloatCore::read_asc(filename).map_err(savvy::Error::new)?;
        Ok(Self { inner })
    }

    pub fn write_asc(&self, filename: &str, scientific: bool) -> savvy::Result<()> {
        self.inner
            .write_asc(filename, scientific)
            .map_err(savvy::Error::new)
    }

    pub fn read_file(filename: &str) -> savvy::Result<Self> {
        let inner = GridFloatCore::read_file(filename).map_err(savvy::Error::new)?;
        Ok(Self { inner })
    }
}
