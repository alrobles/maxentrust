//! Classic Java Maxent 3.4.4 compatibility primitives:
//! - Sample-size `autofeature` activation (`<10` L, `10..15` LQ, `15..80` LQH, `>=80` LQPH/LQPTH)
//! - Phillips & Dudik (2008) Table I regularization schedule (`java_base_beta`)
//! - Unique-value midpoint threshold placement (`unique_midpoint_thresholds`)
//! - Java `.lambdas` format writer and matcher (`write_lambdas_java`, `match_java_lambda_row`)

use std::fs::File;
use std::io::{BufWriter, Write};

use crate::feature::{Feature, FeatureKind};
use crate::featured_space::FeaturedSpace;

/// Classic Java Maxent `autofeature` class selection by training presence count `n_samples`.
pub fn autofeature_types(n_samples: usize, include_threshold: bool) -> Vec<&'static str> {
    if n_samples < 10 {
        vec!["linear"]
    } else if n_samples < 15 {
        vec!["linear", "quadratic"]
    } else if n_samples < 80 {
        vec!["linear", "quadratic", "hinge"]
    } else if include_threshold {
        vec!["linear", "quadratic", "product", "threshold", "hinge"]
    } else {
        vec!["linear", "quadratic", "product", "hinge"]
    }
}

#[inline]
fn interp_piecewise(x: f64, knots: &[f64], vals: &[f64]) -> f64 {
    if x <= knots[0] {
        return vals[0];
    }
    let last = knots.len() - 1;
    if x >= knots[last] {
        return vals[last];
    }
    for i in 0..last {
        if x <= knots[i + 1] {
            let t = (x - knots[i]) / (knots[i + 1] - knots[i]);
            return vals[i] + t * (vals[i + 1] - vals[i]);
        }
    }
    vals[last]
}

/// Phillips & Dudik (2008, Table I) / `Runner.java` per-feature base regularization factor.
pub fn java_base_beta(
    kind: &FeatureKind,
    sample_cnt: usize,
    has_quadratic: bool,
    has_product: bool,
) -> f64 {
    let m = sample_cnt as f64;
    match kind {
        FeatureKind::Hinge { .. } => 0.5,
        FeatureKind::Threshold { .. } => interp_piecewise(m, &[0.0, 100.0], &[2.0, 1.0]),
        FeatureKind::Binary { .. } => {
            interp_piecewise(m, &[0.0, 10.0, 17.0, 30.0], &[0.65, 0.5, 0.35, 0.25])
        }
        FeatureKind::Linear
        | FeatureKind::Quadratic
        | FeatureKind::QuadraticJava { .. }
        | FeatureKind::Product { .. }
        | FeatureKind::ProductJava { .. } => {
            let knots = [0.0, 10.0, 17.0, 30.0, 100.0];
            if has_product {
                interp_piecewise(m, &knots, &[2.6, 1.6, 0.9, 0.55, 0.05])
            } else if has_quadratic {
                interp_piecewise(m, &knots, &[1.3, 0.8, 0.5, 0.25, 0.05])
            } else {
                interp_piecewise(m, &knots, &[1.0, 1.0, 0.5, 0.25, 0.05])
            }
        }
    }
}

/// Compute midpoints between consecutive unique finite sorted values, optionally subsampled to `max_knots`.
pub fn unique_midpoint_thresholds(values: &[f64], max_knots: usize) -> Vec<f64> {
    let mut uniq: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if uniq.len() < 2 {
        return Vec::new();
    }
    uniq.sort_by(f64::total_cmp);
    uniq.dedup();
    if uniq.len() < 2 {
        return Vec::new();
    }
    let mids: Vec<f64> = uniq.windows(2).map(|w| 0.5 * (w[0] + w[1])).collect();
    if max_knots == 0 || mids.len() <= max_knots {
        return mids;
    }
    (1..=max_knots)
        .map(|k| {
            let idx = (k * (mids.len() + 1)) / (max_knots + 1);
            let clamped = idx.saturating_sub(1).min(mids.len() - 1);
            mids[clamped]
        })
        .collect()
}

fn strip_indexed_suffix<'a>(name: &'a str, marker: &str) -> &'a str {
    if let Some((prefix, suffix)) = name.rsplit_once(marker)
        && !suffix.is_empty()
        && suffix.bytes().all(|b| b.is_ascii_digit())
    {
        return prefix;
    }
    name
}

fn fmt_f64_17(v: f64) -> String {
    format!("{:.17}", v)
}

fn base_var_name(f: &Feature) -> &str {
    match &f.kind {
        FeatureKind::Linear => f.name().strip_suffix("_linear").unwrap_or(f.name()),
        FeatureKind::Quadratic | FeatureKind::QuadraticJava { .. } => {
            f.name().strip_suffix("_quadratic").unwrap_or(f.name())
        }
        FeatureKind::Threshold { .. } => strip_indexed_suffix(f.name(), "_threshold_"),
        FeatureKind::Hinge { reverse, .. } => {
            let marker = if *reverse {
                "_hinge_rev_"
            } else {
                "_hinge_fwd_"
            };
            strip_indexed_suffix(f.name(), marker)
        }
        FeatureKind::Binary { .. } | FeatureKind::Product { .. } | FeatureKind::ProductJava { .. } => {
            f.name()
        }
    }
}

fn java_lambda_row_fields(f: &Feature) -> (String, f64, f64) {
    match &f.kind {
        FeatureKind::Linear => (base_var_name(f).to_string(), f.min_val(), f.max_val()),
        FeatureKind::Quadratic => {
            let a = f.min_val();
            let b = f.max_val();
            let min_sq = if a <= 0.0 && b >= 0.0 {
                0.0
            } else {
                (a * a).min(b * b)
            };
            let max_sq = (a * a).max(b * b);
            (format!("{}^2", base_var_name(f)), min_sq, max_sq)
        }
        FeatureKind::QuadraticJava { .. } => {
            (format!("{}^2", base_var_name(f)), f.min_val(), f.max_val())
        }
        FeatureKind::Product { min2, max2, .. } => {
            let name = if let Some((v1, v2)) = f.name().split_once("_x_") {
                format!("{v1}*{v2}")
            } else {
                f.name().to_string()
            };
            let corners = [
                f.min_val() * min2,
                f.min_val() * max2,
                f.max_val() * min2,
                f.max_val() * max2,
            ];
            let mn = corners.iter().copied().fold(f64::INFINITY, f64::min);
            let mx = corners.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            (name, mn, mx)
        }
        FeatureKind::ProductJava { .. } => {
            let name = if let Some((v1, v2)) = f.name().split_once("_x_") {
                format!("{v1}*{v2}")
            } else {
                f.name().to_string()
            };
            (name, f.min_val(), f.max_val())
        }
        FeatureKind::Threshold { threshold } => (
            format!("({}<{})", fmt_f64_17(*threshold), base_var_name(f)),
            0.0,
            1.0,
        ),
        FeatureKind::Hinge {
            min_knot,
            max_knot,
            reverse,
        } => {
            let prefix = if *reverse { '`' } else { '\'' };
            (
                format!("{prefix}{}", base_var_name(f)),
                *min_knot,
                *max_knot,
            )
        }
        FeatureKind::Binary { .. } => (f.name().to_string(), 0.0, 1.0),
    }
}

/// Write trained feature `lambdas` and normalizers in Classic Java Maxent 3.4.4 `.lambdas` format.
pub fn write_lambdas_java(space: &FeaturedSpace, filename: &str) -> Result<(), String> {
    let file = File::create(filename)
        .map_err(|e| format!("write_lambdas: cannot open '{filename}': {e}"))?;
    let mut out = BufWriter::new(file);

    for arc in space.features() {
        let f = arc
            .read()
            .map_err(|_| "MaxentFeature lock poisoned".to_string())?;
        let (label, mn, mx) = java_lambda_row_fields(&f);
        writeln!(
            out,
            "{}, {}, {}, {}",
            label,
            fmt_f64_17(f.lambda()),
            fmt_f64_17(mn),
            fmt_f64_17(mx)
        )
        .map_err(|e| format!("write_lambdas: write error: {e}"))?;
    }

    writeln!(
        out,
        "linearPredictorNormalizer, {}",
        fmt_f64_17(space.get_linear_predictor_normalizer())
    )
    .map_err(|e| format!("write_lambdas: write error: {e}"))?;
    writeln!(
        out,
        "densityNormalizer, {}",
        fmt_f64_17(space.get_density_normalizer())
    )
    .map_err(|e| format!("write_lambdas: write error: {e}"))?;
    writeln!(out, "numBackgroundPoints, {}", space.num_points())
        .map_err(|e| format!("write_lambdas: write error: {e}"))?;
    writeln!(out, "entropy, {}", fmt_f64_17(space.get_entropy()))
        .map_err(|e| format!("write_lambdas: write error: {e}"))?;

    out.flush()
        .map_err(|e| format!("write_lambdas: flush error: {e}"))?;
    Ok(())
}

/// Match a Java `.lambdas` row (`col1`, `col3`, `col4`) to its feature index in `features`.
pub fn match_java_lambda_row(
    features: &[Feature],
    col1: &str,
    col3: Option<f64>,
    col4: Option<f64>,
) -> Option<usize> {
    if let Some(var) = col1.strip_prefix('\'') {
        let target_knot = col3?;
        return features.iter().position(|f| {
            matches!(f.kind, FeatureKind::Hinge { min_knot, reverse: false, .. }
                if base_var_name(f) == var && (min_knot - target_knot).abs() <= 1e-10 * target_knot.abs().max(1.0))
        });
    }
    if let Some(var) = col1.strip_prefix('`') {
        let target_knot = col4?;
        return features.iter().position(|f| {
            matches!(f.kind, FeatureKind::Hinge { max_knot, reverse: true, .. }
                if base_var_name(f) == var && (max_knot - target_knot).abs() <= 1e-10 * target_knot.abs().max(1.0))
        });
    }
    if let Some(inner) = col1.strip_prefix('(').and_then(|s| s.strip_suffix(')'))
        && let Some((thr_s, var)) = inner.split_once('<')
        && let Ok(thr) = thr_s.trim().parse::<f64>()
    {
        return features.iter().position(|f| {
            matches!(f.kind, FeatureKind::Threshold { threshold }
                if base_var_name(f) == var && (threshold - thr).abs() <= 1e-10 * thr.abs().max(1.0))
        });
    }
    if let Some(var) = col1.strip_suffix("^2") {
        return features.iter().position(|f| {
            matches!(
                f.kind,
                FeatureKind::Quadratic | FeatureKind::QuadraticJava { .. }
            ) && base_var_name(f) == var
        });
    }
    if let Some((v1, v2)) = col1.split_once('*') {
        let expected = format!("{v1}_x_{v2}");
        return features
            .iter()
            .position(|f| f.is_product() && (f.name() == expected || f.name() == col1));
    }
    features
        .iter()
        .position(|f| matches!(f.kind, FeatureKind::Linear) && base_var_name(f) == col1)
        .or_else(|| features.iter().position(|f| f.name() == col1))
}
