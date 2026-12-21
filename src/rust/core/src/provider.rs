//! Streaming background tile providers for `FeaturedSpace`.
//!
//! Ports `maxent::BackgroundProvider`, `DenseMatrixBackgroundProvider`,
//! and `CachingBackgroundProvider` from `maxentcpp`, and provides
//! [`SpatialRasterBackgroundProvider`] directly over any [`SpatialBackend`].

use std::sync::Arc;

use crate::spatial_backend::SpatialBackend;

/// Column-major dense `(nrows x ncols)` tile of `f64` environmental values.
///
/// Each row is one finite background point; each column is one environmental layer.
/// Element `(row, col)` resides at `data[col * nrows + row]`, matching both R's
/// `NumericMatrix` and Eigen's default `MatrixXd` memory layout.
#[derive(Debug, Clone, PartialEq)]
pub struct TileMatrix {
    /// Number of background points in this tile.
    pub nrows: usize,
    /// Number of environmental layers / columns in this tile.
    pub ncols: usize,
    /// Column-major values of length `nrows * ncols`.
    pub data: Vec<f64>,
}

impl TileMatrix {
    /// Construct a validated column-major [`TileMatrix`].
    pub fn new(nrows: usize, ncols: usize, data: Vec<f64>) -> Result<Self, String> {
        let expected = nrows
            .checked_mul(ncols)
            .ok_or_else(|| "TileMatrix dimensions overflow".to_string())?;
        if data.len() != expected {
            return Err(format!(
                "TileMatrix: data length ({}) does not match nrows ({}) * ncols ({})",
                data.len(),
                nrows,
                ncols
            ));
        }
        Ok(Self { nrows, ncols, data })
    }

    /// Construct an empty (`0 x ncols`) tile.
    pub fn empty(ncols: usize) -> Self {
        Self {
            nrows: 0,
            ncols,
            data: Vec::new(),
        }
    }

    /// Number of rows (background points) in this tile.
    #[inline]
    pub fn nrows(&self) -> usize {
        self.nrows
    }

    /// Number of columns (environmental layers) in this tile.
    #[inline]
    pub fn ncols(&self) -> usize {
        self.ncols
    }

    /// Whether this tile has zero rows.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.nrows == 0
    }

    /// Read element at `(row, col)`.
    #[inline]
    pub fn get(&self, row: usize, col: usize) -> f64 {
        self.data[col * self.nrows + row]
    }

    /// Return contiguous slice for column `col`.
    #[inline]
    pub fn col_slice(&self, col: usize) -> &[f64] {
        &self.data[col * self.nrows..(col + 1) * self.nrows]
    }

    /// Copy row `row` across all columns into `out` (length `ncols`).
    #[inline]
    pub fn copy_row_into(&self, row: usize, out: &mut [f64]) {
        for (c, dst) in out.iter_mut().enumerate().take(self.ncols) {
            *dst = self.data[c * self.nrows + row];
        }
    }
}

/// Abstract streaming iterator over tiles of finite background environmental data.
pub trait BackgroundProvider {
    /// Total number of finite-valued background points emitted across a full pass.
    fn num_points(&self) -> usize;

    /// Number of environmental variables / raster layers per point.
    fn num_layers(&self) -> usize;

    /// Fetch the next non-empty tile, or `Ok(None)` when the stream is exhausted.
    fn next_tile(&mut self) -> Result<Option<TileMatrix>, String>;

    /// Rewind the stream cursor to the beginning.
    fn reset(&mut self) -> Result<(), String>;
}

/// In-memory [`BackgroundProvider`] emitting a single dense [`TileMatrix`].
#[derive(Debug, Clone)]
pub struct DenseMatrixBackgroundProvider {
    data: TileMatrix,
    exhausted: bool,
}

impl DenseMatrixBackgroundProvider {
    /// Wrap an in-memory [`TileMatrix`] as a single-tile [`BackgroundProvider`].
    pub fn new(data: TileMatrix) -> Self {
        Self {
            data,
            exhausted: false,
        }
    }
}

impl BackgroundProvider for DenseMatrixBackgroundProvider {
    fn num_points(&self) -> usize {
        self.data.nrows
    }

    fn num_layers(&self) -> usize {
        self.data.ncols
    }

    fn next_tile(&mut self) -> Result<Option<TileMatrix>, String> {
        if self.exhausted || self.data.nrows == 0 {
            self.exhausted = true;
            return Ok(None);
        }
        self.exhausted = true;
        Ok(Some(self.data.clone()))
    }

    fn reset(&mut self) -> Result<(), String> {
        self.exhausted = false;
        Ok(())
    }
}

/// Tile-caching adapter around any [`BackgroundProvider`].
///
/// Records every [`TileMatrix`] emitted during the first complete pass into an
/// `Arc<Vec<TileMatrix>>` and drops the inner provider immediately upon stream
/// exhaustion, serving subsequent passes directly from memory.
pub struct CachingBackgroundProvider {
    inner: Option<Box<dyn BackgroundProvider>>,
    building: Vec<TileMatrix>,
    tiles: Arc<Vec<TileMatrix>>,
    cursor: usize,
    fully_populated: bool,
    num_points: usize,
    num_layers: usize,
}

impl CachingBackgroundProvider {
    /// Wrap `inner` in an in-memory tile cache.
    pub fn new(inner: Box<dyn BackgroundProvider>) -> Self {
        let num_points = inner.num_points();
        let num_layers = inner.num_layers();
        Self {
            inner: Some(inner),
            building: Vec::new(),
            tiles: Arc::new(Vec::new()),
            cursor: 0,
            fully_populated: false,
            num_points,
            num_layers,
        }
    }

    /// Whether the underlying stream has been completely drained at least once.
    pub fn fully_populated(&self) -> bool {
        self.fully_populated
    }

    /// Number of tiles currently stored in the cache.
    pub fn cached_tile_count(&self) -> usize {
        if self.fully_populated {
            self.tiles.len()
        } else {
            self.building.len()
        }
    }

    /// Total number of rows currently held across cached tiles.
    pub fn cached_row_count(&self) -> usize {
        if self.fully_populated {
            self.tiles.iter().map(|t| t.nrows).sum()
        } else {
            self.building.iter().map(|t| t.nrows).sum()
        }
    }

    /// Shared reference to the populated tile vector.
    pub fn shared_tiles(&self) -> Option<Arc<Vec<TileMatrix>>> {
        if self.fully_populated {
            Some(Arc::clone(&self.tiles))
        } else {
            None
        }
    }

    /// Fork a zero-copy cursor sharing the `Arc<Vec<TileMatrix>>` cache once populated.
    pub fn fork_populated(&self) -> Result<Self, String> {
        if !self.fully_populated {
            return Err(
                "CachingBackgroundProvider::fork_populated requires a fully populated cache"
                    .to_string(),
            );
        }
        Ok(Self {
            inner: None,
            building: Vec::new(),
            tiles: Arc::clone(&self.tiles),
            cursor: 0,
            fully_populated: true,
            num_points: self.num_points,
            num_layers: self.num_layers,
        })
    }
}

impl BackgroundProvider for CachingBackgroundProvider {
    fn num_points(&self) -> usize {
        self.num_points
    }

    fn num_layers(&self) -> usize {
        self.num_layers
    }

    fn next_tile(&mut self) -> Result<Option<TileMatrix>, String> {
        if self.fully_populated {
            if self.cursor >= self.tiles.len() {
                return Ok(None);
            }
            let tile = self.tiles[self.cursor].clone();
            self.cursor += 1;
            return Ok(Some(tile));
        }

        let inner = self.inner.as_mut().ok_or_else(|| {
            "CachingBackgroundProvider: inner provider missing before full population".to_string()
        })?;

        match inner.next_tile()? {
            Some(tile) if tile.nrows > 0 => {
                self.building.push(tile.clone());
                self.cursor += 1;
                Ok(Some(tile))
            }
            _ => {
                self.tiles = Arc::new(std::mem::take(&mut self.building));
                self.fully_populated = true;
                // Release inner provider (and any preserved R references it holds).
                self.inner = None;
                Ok(None)
            }
        }
    }

    fn reset(&mut self) -> Result<(), String> {
        self.cursor = 0;
        if !self.fully_populated {
            if let Some(inner) = self.inner.as_mut() {
                inner.reset()?;
            }
            self.building.clear();
        }
        Ok(())
    }
}

/// Default row-strip height used when streaming a [`SpatialBackend`].
pub const DEFAULT_RASTER_STRIP_ROWS: usize = 128;
/// Compatibility alias for [`DEFAULT_RASTER_STRIP_ROWS`].
pub const DEFAULT_TERRIO_STRIP_ROWS: usize = DEFAULT_RASTER_STRIP_ROWS;

/// Scan a [`SpatialBackend`] in bounded row strips, returning `(num_finite_cells, is_finite_mask)`.
///
/// `is_finite_mask` has length `backend.nrows() * backend.ncols()` in standard row-major
/// top-to-bottom, left-to-right raster cell order (matching 1-based `terra` cell indices).
pub fn scan_backend_finite_cells(
    backend: &dyn SpatialBackend,
    strip_rows: usize,
) -> Result<(usize, Vec<bool>), String> {
    let nlyr = backend.nlyrs();
    if nlyr == 0 {
        return Err("SpatialBackend has 0 layers".to_string());
    }
    let rows = backend.nrows();
    let cols = backend.ncols();
    let step = strip_rows.max(1);
    let total_cells = backend.ncells();
    let mut is_finite = vec![false; total_cells];
    let mut finite_count = 0usize;

    let mut row_off = 0usize;
    while row_off < rows {
        let nrows = step.min(rows - row_off);
        let raw = backend.read_row_strip_col_major(row_off, nrows)?;
        let strip_cells = nrows * cols;
        let cell_base = row_off * cols;

        for i in 0..strip_cells {
            let mut ok = true;
            for j in 0..nlyr {
                if !raw[j * strip_cells + i].is_finite() {
                    ok = false;
                    break;
                }
            }
            if ok {
                is_finite[cell_base + i] = true;
                finite_count += 1;
            }
        }
        row_off += nrows;
    }

    Ok((finite_count, is_finite))
}

/// Pure-Rust streaming [`BackgroundProvider`] over any [`SpatialBackend`].
///
/// Streams row strips via [`SpatialBackend::read_row_strip_col_major`], filtering out
/// any cell where at least one layer is `NaN` / non-finite, and skipping all-`NaN`
/// strips cleanly so finite-stream indices match valid raster cells 1:1.
pub struct SpatialRasterBackgroundProvider<B: SpatialBackend> {
    backend: B,
    strip_rows: usize,
    current_row: usize,
    num_points: usize,
}

impl<B: SpatialBackend> SpatialRasterBackgroundProvider<B> {
    /// Create a [`SpatialRasterBackgroundProvider`] with default row-strip height.
    pub fn new(backend: B) -> Result<Self, String> {
        Self::with_strip_rows(backend, DEFAULT_RASTER_STRIP_ROWS)
    }

    /// Create a [`SpatialRasterBackgroundProvider`] with custom row-strip height (`>= 1`).
    pub fn with_strip_rows(backend: B, strip_rows: usize) -> Result<Self, String> {
        let step = strip_rows.max(1);
        let (num_points, _) = scan_backend_finite_cells(&backend, step)?;
        Ok(Self {
            backend,
            strip_rows: step,
            current_row: 0,
            num_points,
        })
    }

    /// Create a [`SpatialRasterBackgroundProvider`] when `num_points` has already been scanned.
    pub fn with_known_num_points(
        backend: B,
        strip_rows: usize,
        num_points: usize,
    ) -> Result<Self, String> {
        if backend.nlyrs() == 0 {
            return Err("SpatialBackend has 0 layers".to_string());
        }
        Ok(Self {
            backend,
            strip_rows: strip_rows.max(1),
            current_row: 0,
            num_points,
        })
    }
}

impl<B: SpatialBackend> BackgroundProvider for SpatialRasterBackgroundProvider<B> {
    fn num_points(&self) -> usize {
        self.num_points
    }

    fn num_layers(&self) -> usize {
        self.backend.nlyrs()
    }

    fn next_tile(&mut self) -> Result<Option<TileMatrix>, String> {
        let nlyr = self.backend.nlyrs();
        let rows = self.backend.nrows();
        let cols = self.backend.ncols();
        while self.current_row < rows {
            let nrows = self.strip_rows.min(rows - self.current_row);
            let raw = self
                .backend
                .read_row_strip_col_major(self.current_row, nrows)?;
            self.current_row += nrows;

            let strip_cells = nrows * cols;
            let mut valid_indices = Vec::with_capacity(strip_cells);
            for i in 0..strip_cells {
                let mut ok = true;
                for j in 0..nlyr {
                    if !raw[j * strip_cells + i].is_finite() {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    valid_indices.push(i);
                }
            }

            // Skip all-NA strips so mid-stream empty blocks never truncate iteration!
            if valid_indices.is_empty() {
                continue;
            }

            let k = valid_indices.len();
            let mut data = vec![0.0; k * nlyr];
            for j in 0..nlyr {
                let src_col = &raw[j * strip_cells..(j + 1) * strip_cells];
                let dst_col = &mut data[j * k..(j + 1) * k];
                for (out_r, &in_r) in valid_indices.iter().enumerate() {
                    dst_col[out_r] = src_col[in_r];
                }
            }

            return Ok(Some(TileMatrix {
                nrows: k,
                ncols: nlyr,
                data,
            }));
        }

        Ok(None)
    }

    fn reset(&mut self) -> Result<(), String> {
        self.current_row = 0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dense_and_caching_provider_lifecycle() {
        // 3 points x 2 layers column-major: col0 = [1, 2, 3], col1 = [10, 20, 30]
        let tile = TileMatrix::new(3, 2, vec![1.0, 2.0, 3.0, 10.0, 20.0, 30.0]).unwrap();
        let dense = DenseMatrixBackgroundProvider::new(tile.clone());
        let mut cache = CachingBackgroundProvider::new(Box::new(dense));

        assert!(!cache.fully_populated());
        assert_eq!(cache.num_points(), 3);
        assert_eq!(cache.num_layers(), 2);

        let t1 = cache.next_tile().unwrap().unwrap();
        assert_eq!(t1, tile);
        assert!(!cache.fully_populated());

        assert!(cache.next_tile().unwrap().is_none());
        assert!(cache.fully_populated());
        assert_eq!(cache.cached_tile_count(), 1);
        assert_eq!(cache.cached_row_count(), 3);

        // Second pass serves directly from Arc<Vec<TileMatrix>>
        cache.reset().unwrap();
        let t2 = cache.next_tile().unwrap().unwrap();
        assert_eq!(t2, tile);
        assert!(cache.next_tile().unwrap().is_none());

        // Fork shares the cache without copying
        let mut forked = cache.fork_populated().unwrap();
        assert_eq!(forked.next_tile().unwrap().unwrap(), tile);
        assert!(forked.next_tile().unwrap().is_none());
    }

    #[test]
    fn spatial_provider_skips_all_nan_strips_and_filters_rows() {
        use crate::spatial_backend::InMemorySpatialBackend;

        // 4 rows x 2 cols = 8 cells, 2 layers.
        // Make row 1 (cells 2, 3) completely NaN so strip_rows=1 hits an all-NaN strip!
        // Also make cell 5 have NaN in layer 2 only.
        let b1 = vec![1.0, 2.0, f64::NAN, f64::NAN, 5.0, 6.0, 7.0, 8.0];
        let b2 = vec![10.0, 20.0, f64::NAN, f64::NAN, 50.0, f64::NAN, 70.0, 80.0];
        let stack = Arc::new(
            InMemorySpatialBackend::from_layers_row_major(
                4,
                2,
                0.0,
                0.0,
                1.0,
                1.0,
                -9999.0,
                "EPSG:4326",
                vec!["bio1".to_string(), "bio2".to_string()],
                vec![b1, b2],
            )
            .unwrap(),
        );

        let (count, mask) = scan_backend_finite_cells(stack.as_ref(), 1).unwrap();
        assert_eq!(count, 5);
        assert_eq!(
            mask,
            vec![true, true, false, false, true, false, true, true]
        );

        let mut prov = SpatialRasterBackgroundProvider::with_strip_rows(stack, 1).unwrap();
        assert_eq!(prov.num_points(), 5);
        assert_eq!(prov.num_layers(), 2);

        let mut rows_b1 = Vec::new();
        let mut rows_b2 = Vec::new();
        while let Some(tile) = prov.next_tile().unwrap() {
            rows_b1.extend_from_slice(tile.col_slice(0));
            rows_b2.extend_from_slice(tile.col_slice(1));
        }
        assert_eq!(rows_b1, vec![1.0, 2.0, 5.0, 7.0, 8.0]);
        assert_eq!(rows_b2, vec![10.0, 20.0, 50.0, 70.0, 80.0]);
    }
}
