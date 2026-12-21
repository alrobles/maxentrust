//! Zero-cost optimization telemetry seam for `Sequential` Maxent training.
//!
//! Designed so [`NoopObserver`] compiles away completely (`#[inline(always)]`
//! `is_enabled() -> false`), incurring zero heap allocations and zero branches
//! in production R runs while exposing full millimeter iteration telemetry to
//! downstream programmatic workflows, agentic harnesses, and unit tests.

/// Classification of the step executed during a [`Sequential`](crate::sequential::Sequential) iteration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateKind {
    /// Closed-form `good_alpha` step on a binary (`Threshold` / `Binary`) indicator feature.
    CoordinateBinary,
    /// Single-feature 1-D Newton step accepted within `delta_loss_bound`.
    CoordinateNewton,
    /// Single-feature 1-D Newton step undone and replaced by `search_alpha` line search.
    CoordinateLineSearch,
    /// Multi-feature secant direction (`lambda - previous_lambda`) Newton batch update.
    ParallelSecant,
}

/// Per-iteration telemetry snapshot emitted when [`OptimizationObserver::is_enabled`] is `true`.
#[derive(Debug, Clone, PartialEq)]
pub struct IterationTelemetry {
    /// 1-based completed iteration index.
    pub iter: u32,
    /// Canonical identifier of the updated feature (or `"batch:parallel_secant"` on batch steps).
    pub selected_feature_id: String,
    /// 0-based feature index (or `usize::MAX` on parallel secant batch steps).
    pub selected_feature_idx: usize,
    /// Kind of coordinate or parallel step applied.
    pub update_kind: UpdateKind,
    /// Step size (`alpha` for coordinate updates; directional `step` for parallel secant).
    pub alpha: f64,
    /// Net change in `lambda` (`max |delta_lambda_j|` on parallel secant steps).
    pub delta_lambda: f64,
    /// Updated `lambda` value of the selected feature (`0.0` on parallel secant steps).
    pub new_lambda: f64,
    /// Regularized objective (`unregularized_loss + L1_penalty`).
    pub regularized_loss: f64,
    /// Unregularized negative log-likelihood objective (`FeaturedSpace::get_loss()`).
    pub unregularized_loss: f64,
    /// Shannon entropy of the current Gibbs background distribution.
    pub entropy: f64,
    /// Number of features with non-zero `lambda`.
    pub active_features: usize,
}

/// Zero-cost observer trait parameterized statically on `Sequential::fit_with_observer`.
pub trait OptimizationObserver {
    /// Whether telemetry frame construction and `on_iteration` callbacks are active.
    #[inline(always)]
    fn is_enabled(&self) -> bool {
        false
    }

    /// Receive a telemetry frame at the end of a completed iteration.
    #[inline(always)]
    fn on_iteration(&mut self, _frame: &IterationTelemetry) {}

    /// Cooperative cancellation hook polled after `on_iteration` when enabled.
    #[inline(always)]
    fn should_cancel(&self) -> bool {
        false
    }
}

/// Default zero-overhead observer whose methods inline to constants / no-ops.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopObserver;

impl OptimizationObserver for NoopObserver {}

/// Per-strip telemetry snapshot emitted during streaming spatial raster projection
/// when [`SpatialStripObserver::is_strip_enabled`] is `true`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpatialStripTelemetry {
    /// 0-based strip index.
    pub strip_idx: usize,
    /// 0-based starting row offset in the raster.
    pub row_off: usize,
    /// Number of rows processed in this strip.
    pub nrows: usize,
    /// Total number of rows in the raster.
    pub total_rows: usize,
    /// Number of valid (finite) cells predicted in this strip.
    pub valid_cells: usize,
    /// Number of missing / NODATA cells skipped in this strip.
    pub nodata_cells: usize,
}

/// Zero-cost progress & cancellation observer for streaming row-strip spatial operations
/// (e.g. [`crate::projection::Projection::project_raster_stack_with_observer`]).
pub trait SpatialStripObserver {
    /// Whether strip telemetry frame construction and `on_strip` callbacks are active.
    #[inline(always)]
    fn is_strip_enabled(&self) -> bool {
        false
    }

    /// Receive a progress frame after completing a row strip.
    #[inline(always)]
    fn on_strip(&mut self, _frame: &SpatialStripTelemetry) {}

    /// Cooperative cancellation hook polled after `on_strip` when enabled.
    #[inline(always)]
    fn should_cancel_strip(&self) -> bool {
        false
    }
}

impl SpatialStripObserver for NoopObserver {}

/// In-memory observer that records every [`SpatialStripTelemetry`] frame (for tests and harnesses).
#[derive(Debug, Default, Clone)]
pub struct RecordingStripObserver {
    /// Recorded strip progress frames in chronological order.
    pub frames: Vec<SpatialStripTelemetry>,
    /// Optional 1-based strip count after which [`SpatialStripObserver::should_cancel_strip`] returns `true`.
    pub cancel_after_strips: Option<usize>,
}

impl RecordingStripObserver {
    /// Create an empty [`RecordingStripObserver`] with no cancellation limit.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a [`RecordingStripObserver`] that cancels after `max_strips` completed strips.
    pub fn with_cancel_after(max_strips: usize) -> Self {
        Self {
            frames: Vec::new(),
            cancel_after_strips: Some(max_strips),
        }
    }
}

impl SpatialStripObserver for RecordingStripObserver {
    #[inline(always)]
    fn is_strip_enabled(&self) -> bool {
        true
    }

    #[inline]
    fn on_strip(&mut self, frame: &SpatialStripTelemetry) {
        self.frames.push(frame.clone());
    }

    #[inline]
    fn should_cancel_strip(&self) -> bool {
        if let Some(limit) = self.cancel_after_strips {
            self.frames.len() >= limit
        } else {
            false
        }
    }
}

/// In-memory observer that records every [`IterationTelemetry`] frame (for tests and diagnostics).
#[derive(Debug, Default, Clone)]
pub struct RecordingObserver {
    /// Recorded telemetry frames in chronological iteration order.
    pub frames: Vec<IterationTelemetry>,
    /// Optional 1-based iteration count after which [`OptimizationObserver::should_cancel`] returns `true`.
    pub cancel_after: Option<u32>,
}

impl RecordingObserver {
    /// Create an empty [`RecordingObserver`] with no cancellation limit.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a [`RecordingObserver`] that cancels optimization once `iter >= max_iters`.
    pub fn with_cancel_after(max_iters: u32) -> Self {
        Self {
            frames: Vec::new(),
            cancel_after: Some(max_iters),
        }
    }
}

impl OptimizationObserver for RecordingObserver {
    #[inline(always)]
    fn is_enabled(&self) -> bool {
        true
    }

    #[inline]
    fn on_iteration(&mut self, frame: &IterationTelemetry) {
        self.frames.push(frame.clone());
    }

    #[inline]
    fn should_cancel(&self) -> bool {
        if let Some(limit) = self.cancel_after {
            self.frames.last().is_some_and(|f| f.iter >= limit)
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noop_observer_is_disabled_by_default() {
        let mut obs = NoopObserver;
        assert!(!obs.is_enabled());
        assert!(!obs.should_cancel());
        obs.on_iteration(&IterationTelemetry {
            iter: 1,
            selected_feature_id: "feat:linear:bio1".to_string(),
            selected_feature_idx: 0,
            update_kind: UpdateKind::CoordinateNewton,
            alpha: 0.1,
            delta_lambda: 0.1,
            new_lambda: 0.1,
            regularized_loss: 4.5,
            unregularized_loss: 4.4,
            entropy: 4.6,
            active_features: 1,
        });
        assert!(!obs.should_cancel());
    }

    #[test]
    fn recording_observer_records_and_cancels() {
        let mut obs = RecordingObserver::with_cancel_after(2);
        assert!(obs.is_enabled());
        assert!(!obs.should_cancel());

        for it in 1..=2 {
            obs.on_iteration(&IterationTelemetry {
                iter: it,
                selected_feature_id: "feat:linear:bio1".to_string(),
                selected_feature_idx: 0,
                update_kind: UpdateKind::CoordinateNewton,
                alpha: 0.1,
                delta_lambda: 0.1,
                new_lambda: 0.1 * (it as f64),
                regularized_loss: 4.5 - 0.1 * (it as f64),
                unregularized_loss: 4.4 - 0.1 * (it as f64),
                entropy: 4.6,
                active_features: 1,
            });
        }
        assert_eq!(obs.frames.len(), 2);
        assert!(obs.should_cancel());
    }
}
