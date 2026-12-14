pub mod clamping;
pub mod csv_io;
pub mod evaluation;
pub mod feature;
pub mod featured_space;
#[cfg(feature = "r-ffi")]
pub mod ffi;
pub mod grid;
pub mod importance;
pub mod layer;
pub mod math;
pub mod novelty;
pub mod parallel_cv;
pub mod projection;
pub mod provider;
pub mod response_curve;
pub mod sample;
pub mod sequential;
#[cfg(feature = "terrio-fs")]
pub mod spatial;
pub mod spatial_backend;
pub mod telemetry;

pub use clamping::{ClampResult, Clamping};
pub use evaluation::{EvalMetrics, IppLogLikResult, ModelEvaluation, PartialRocResult, TssResult};
pub use feature::{Feature, FeatureConfig, FeatureGenerator, FeatureKind, VarSpec};
pub use featured_space::{FeaturedSpace, Interval, SampleInfo, SharedFeatureSpace, TrainResult};
#[cfg(feature = "r-ffi")]
pub use ffi::*;
pub use importance::ImportanceRow;
pub use novelty::{MessResult, MessSummary, Novelty};
pub use parallel_cv::{
    CandidateSummaryRow, EnmevalOutput, EnmevalRequest, FeatureClassSpec, FoldEvalRecord,
    NestedOuterFoldRow, RegularizationPathResult, RegularizationPathStep, SpatialBlockMethod,
    SpatialBlocksResult, assign_random_folds, assign_spatial_blocks, execute_scoped_map,
    resolve_n_threads, resolve_n_threads_with_env, run_enmeval, run_regularization_path,
};
pub use projection::{Projection, ProjectionScale};
#[cfg(feature = "r-ffi")]
pub use provider::RCallbackBackgroundProvider;
#[cfg(feature = "terrio-fs")]
pub use provider::TerrioRasterBackgroundProvider;
pub use provider::{
    BackgroundProvider, CachingBackgroundProvider, DenseMatrixBackgroundProvider, TileMatrix,
};
pub use response_curve::ResponseCurveSeries;
pub use sequential::{FeatureState, Sequential, SequentialParams, SequentialSnapshot};
pub use spatial_backend::{InMemorySpatialBackend, SpatialBackend};
pub use telemetry::{
    IterationTelemetry, NoopObserver, OptimizationObserver, RecordingObserver,
    RecordingStripObserver, SpatialStripObserver, SpatialStripTelemetry, UpdateKind,
};
