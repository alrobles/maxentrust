//! Portable, 100%-safe SIMD-friendly numerical kernels for Maxent hot loops.
//!
//! Designed so LLVM auto-vectorizes cleanly to 128-bit SSE2 / NEON even with
//! empty `RUSTFLAGS` (CRAN portability requirement: zero `unsafe`, zero
//! `-C target-cpu=native`).
#![allow(clippy::excessive_precision)]

/// `log2(e)` in IEEE-754 double precision.
const LOG2_E: f64 = std::f64::consts::LOG2_E;

/// High 32-bit part of `ln(2)` (`0x3fe62e42_fee00000`, 21 trailing zero mantissa bits
/// so `kf * LN2_HI` is bit-exact for all `|kf| <= 2048` without requiring FMA).
const LN2_HI: f64 = f64::from_bits(0x3fe6_2e42_fee0_0000);

/// Low part of `ln(2)` (`0x3dea39ef_35793c76`, giving 85-bit combined `ln(2)` precision).
const LN2_LO: f64 = f64::from_bits(0x3dea_39ef_3579_3c76);

/// Round-to-nearest-even magic constant `1.5 * 2^52` (`0x4338_0000_0000_0000`).
const ROUND_MAGIC: f64 = 6_755_399_441_055_744.0;

/// Bit pattern of `ROUND_MAGIC` minus `2 * 1023 = 2046`, allowing branchless unsigned
/// two-factor IEEE-754 exponent reconstruction via pure SSE2 `psubq` + `psrlq` + `psllq`.
const BIAS2_MAGIC_BITS: u64 = 0x4338_0000_0000_0000 - 2046;

// Degree-11 Chebyshev minimax coefficients for `(exp(r) - 1 - r) / r^2` on `[-ln(2)/2, ln(2)/2]`
// with exact `C2 = 0.5` so `fast_exp(0.0) == 1.0` bit-identically and max error across
// `[-750, 700]` is `<= 1 ULP` (`~2.2e-16`).
const C2: f64 = 5.000_000_000_000_000_00e-1;
const C3: f64 = 1.666_666_666_666_666_57e-1;
const C4: f64 = 4.166_666_666_662_416_36e-2;
const C5: f64 = 8.333_333_333_330_065_00e-3;
const C6: f64 = 1.388_888_891_719_671_86e-3;
const C7: f64 = 1.984_126_986_304_054_50e-4;
const C8: f64 = 2.480_152_132_236_869_19e-5;
const C9: f64 = 2.755_726_848_031_002_38e-6;
const C10: f64 = 2.762_007_587_998_336_72e-7;
const C11: f64 = 2.510_037_583_256_123_40e-8;

/// L1d-resident strip length (`1024 * 8 B = 8 KB`) for multi-column expectation tiling.
const TILE: usize = 1024;

/// Evaluate the degree-11 Estrin polynomial tail `Q(r)` such that `exp(r) ≈ 1 + r + r^2 * Q(r)`
/// on `r in [-ln(2)/2, ln(2)/2]`.
#[inline(always)]
fn exp_poly_tail(r: f64, r2: f64) -> f64 {
    let r4 = r2 * r2;
    let r8 = r4 * r4;
    let p23 = C2 + r * C3;
    let p45 = C4 + r * C5;
    let p67 = C6 + r * C7;
    let p89 = C8 + r * C9;
    let p1011 = C10 + r * C11;
    let q0 = p23 + r2 * p45;
    let q1 = p67 + r2 * p89;
    (q0 + r4 * q1) + r8 * p1011
}

/// Branchless, SIMD-vectorizable IEEE-754 `exp(x)` accurate to `<= 1-2 ULP` across the
/// full double-precision domain (including subnormals `[-745.13, -708.40]`, underflow to
/// `0.0`, overflow to `+inf`, and `NaN` propagation).
#[inline(always)]
pub fn fast_exp(x: f64) -> f64 {
    let xc = if x < -746.0 {
        -746.0
    } else if x > 712.0 {
        712.0
    } else {
        x
    };
    let t = xc * LOG2_E + ROUND_MAGIC;
    let kf = t - ROUND_MAGIC;
    let r = (xc - kf * LN2_HI) - kf * LN2_LO;
    let r2 = r * r;
    let poly = 1.0 + (r + r2 * exp_poly_tail(r, r2));

    // Split `2^k = 2^k1 * 2^k2` using unsigned biased exponents `e1 + e2 = 2046 + k`
    // so both `scale1` and `scale2` are normal IEEE-754 numbers (`e in [485, 1537]`)
    // and every operation compiles to baseline 128-bit SSE2 (`psubq`, `psrlq`, `psllq`).
    let u = t.to_bits().wrapping_sub(BIAS2_MAGIC_BITS);
    let e1 = u >> 1;
    let e2 = u.wrapping_sub(e1);
    let scale1 = f64::from_bits(e1 << 52);
    let scale2 = f64::from_bits(e2 << 52);
    (poly * scale1) * scale2
}

/// Accurate `exp(x) - 1.0` avoiding catastrophic cancellation near `x = 0.0`.
#[inline(always)]
pub fn fast_expm1(x: f64) -> f64 {
    if (-0.34..=0.34).contains(&x) {
        let r2 = x * x;
        x + r2 * exp_poly_tail(x, r2)
    } else {
        fast_exp(x) - 1.0
    }
}

/// Single-pass fused Gibbs density update:
/// computes `out_density[i] = exp(lp[i] - lpn)` (multiplied by `bias[i]` when present)
/// and returns `sum(out_density)` via 4-way unrolled accumulation.
pub fn fast_exp_neg_slice(
    lp: &[f64],
    lpn: f64,
    bias: Option<&[f64]>,
    out_density: &mut [f64],
) -> f64 {
    let n = lp.len().min(out_density.len());
    let lp = &lp[..n];
    let out = &mut out_density[..n];

    let mut s0 = 0.0;
    let mut s1 = 0.0;
    let mut s2 = 0.0;
    let mut s3 = 0.0;

    match bias {
        None => {
            let mut lp_chunks = lp.chunks_exact(4);
            let mut out_chunks = out.chunks_exact_mut(4);
            for (lc, oc) in (&mut lp_chunks).zip(&mut out_chunks) {
                let d0 = fast_exp(lc[0] - lpn);
                let d1 = fast_exp(lc[1] - lpn);
                let d2 = fast_exp(lc[2] - lpn);
                let d3 = fast_exp(lc[3] - lpn);
                oc[0] = d0;
                oc[1] = d1;
                oc[2] = d2;
                oc[3] = d3;
                s0 += d0;
                s1 += d1;
                s2 += d2;
                s3 += d3;
            }
            let mut rem_sum = 0.0;
            for (&l, o) in lp_chunks
                .remainder()
                .iter()
                .zip(out_chunks.into_remainder().iter_mut())
            {
                let d = fast_exp(l - lpn);
                *o = d;
                rem_sum += d;
            }
            ((s0 + s1) + (s2 + s3)) + rem_sum
        }
        Some(bw) => {
            let bw = &bw[..n];
            let mut lp_chunks = lp.chunks_exact(4);
            let mut bw_chunks = bw.chunks_exact(4);
            let mut out_chunks = out.chunks_exact_mut(4);
            for ((lc, bc), oc) in (&mut lp_chunks).zip(&mut bw_chunks).zip(&mut out_chunks) {
                let d0 = fast_exp(lc[0] - lpn) * bc[0];
                let d1 = fast_exp(lc[1] - lpn) * bc[1];
                let d2 = fast_exp(lc[2] - lpn) * bc[2];
                let d3 = fast_exp(lc[3] - lpn) * bc[3];
                oc[0] = d0;
                oc[1] = d1;
                oc[2] = d2;
                oc[3] = d3;
                s0 += d0;
                s1 += d1;
                s2 += d2;
                s3 += d3;
            }
            let mut rem_sum = 0.0;
            for ((&l, &b), o) in lp_chunks
                .remainder()
                .iter()
                .zip(bw_chunks.remainder().iter())
                .zip(out_chunks.into_remainder().iter_mut())
            {
                let d = fast_exp(l - lpn) * b;
                *o = d;
                rem_sum += d;
            }
            ((s0 + s1) + (s2 + s3)) + rem_sum
        }
    }
}

/// 4-way unrolled inner product `sum_i a[i] * b[i]`.
#[inline]
pub fn dot_unrolled4(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    let a = &a[..n];
    let b = &b[..n];

    let mut s0 = 0.0;
    let mut s1 = 0.0;
    let mut s2 = 0.0;
    let mut s3 = 0.0;

    let mut ac = a.chunks_exact(4);
    let mut bc = b.chunks_exact(4);
    for (x, y) in (&mut ac).zip(&mut bc) {
        s0 += x[0] * y[0];
        s1 += x[1] * y[1];
        s2 += x[2] * y[2];
        s3 += x[3] * y[3];
    }
    let mut rem = 0.0;
    for (&x, &y) in ac.remainder().iter().zip(bc.remainder().iter()) {
        rem += x * y;
    }
    ((s0 + s1) + (s2 + s3)) + rem
}

/// 4-way unrolled weighted second moment `sum_i d[i] * col[i]^2`.
#[inline]
pub fn dot_sq_unrolled4(d: &[f64], col: &[f64]) -> f64 {
    let n = d.len().min(col.len());
    let d = &d[..n];
    let col = &col[..n];

    let mut s0 = 0.0;
    let mut s1 = 0.0;
    let mut s2 = 0.0;
    let mut s3 = 0.0;

    let mut dc = d.chunks_exact(4);
    let mut cc = col.chunks_exact(4);
    for (dv, cv) in (&mut dc).zip(&mut cc) {
        s0 += dv[0] * (cv[0] * cv[0]);
        s1 += dv[1] * (cv[1] * cv[1]);
        s2 += dv[2] * (cv[2] * cv[2]);
        s3 += dv[3] * (cv[3] * cv[3]);
    }
    let mut rem = 0.0;
    for (&dv, &cv) in dc.remainder().iter().zip(cc.remainder().iter()) {
        rem += dv * (cv * cv);
    }
    ((s0 + s1) + (s2 + s3)) + rem
}

/// L1-tiled 4-column batch inner products `out_sums[m] = sum_{i=0..n} density[i] * col_{cols[m]}[i]`.
///
/// Processes `cols` in groups of 4 columns, streaming `0..n` in `TILE = 1024` (`8 KB`)
/// L1d-resident strips so `density` is loaded once into vector registers and reused
/// across all 4 feature columns simultaneously.
pub fn dot_multi_cols_tiled(
    density: &[f64],
    feature_matrix: &[f64],
    n: usize,
    cols: &[usize],
    out_sums: &mut [f64],
) {
    debug_assert_eq!(cols.len(), out_sums.len());
    if n == 0 || cols.is_empty() {
        out_sums.fill(0.0);
        return;
    }
    let d = &density[..n];

    let mut col_chunks = cols.chunks_exact(4);
    let mut out_chunks = out_sums.chunks_exact_mut(4);

    for (cc, oc) in (&mut col_chunks).zip(&mut out_chunks) {
        let c0 = &feature_matrix[cc[0] * n..(cc[0] + 1) * n];
        let c1 = &feature_matrix[cc[1] * n..(cc[1] + 1) * n];
        let c2 = &feature_matrix[cc[2] * n..(cc[2] + 1) * n];
        let c3 = &feature_matrix[cc[3] * n..(cc[3] + 1) * n];

        let mut acc0 = 0.0;
        let mut acc1 = 0.0;
        let mut acc2 = 0.0;
        let mut acc3 = 0.0;

        let mut offset = 0usize;
        while offset < n {
            let end = (offset + TILE).min(n);
            let dt = &d[offset..end];
            let s0 = &c0[offset..end];
            let s1 = &c1[offset..end];
            let s2 = &c2[offset..end];
            let s3 = &c3[offset..end];

            let mut a0_0 = 0.0;
            let mut a0_1 = 0.0;
            let mut a0_2 = 0.0;
            let mut a0_3 = 0.0;

            let mut a1_0 = 0.0;
            let mut a1_1 = 0.0;
            let mut a1_2 = 0.0;
            let mut a1_3 = 0.0;

            let mut a2_0 = 0.0;
            let mut a2_1 = 0.0;
            let mut a2_2 = 0.0;
            let mut a2_3 = 0.0;

            let mut a3_0 = 0.0;
            let mut a3_1 = 0.0;
            let mut a3_2 = 0.0;
            let mut a3_3 = 0.0;

            let mut dc = dt.chunks_exact(4);
            let mut sc0 = s0.chunks_exact(4);
            let mut sc1 = s1.chunks_exact(4);
            let mut sc2 = s2.chunks_exact(4);
            let mut sc3 = s3.chunks_exact(4);

            for ((((dv, v0), v1), v2), v3) in (&mut dc)
                .zip(&mut sc0)
                .zip(&mut sc1)
                .zip(&mut sc2)
                .zip(&mut sc3)
            {
                let d0 = dv[0];
                let d1 = dv[1];
                let d2 = dv[2];
                let d3 = dv[3];

                a0_0 += d0 * v0[0];
                a0_1 += d1 * v0[1];
                a0_2 += d2 * v0[2];
                a0_3 += d3 * v0[3];

                a1_0 += d0 * v1[0];
                a1_1 += d1 * v1[1];
                a1_2 += d2 * v1[2];
                a1_3 += d3 * v1[3];

                a2_0 += d0 * v2[0];
                a2_1 += d1 * v2[1];
                a2_2 += d2 * v2[2];
                a2_3 += d3 * v2[3];

                a3_0 += d0 * v3[0];
                a3_1 += d1 * v3[1];
                a3_2 += d2 * v3[2];
                a3_3 += d3 * v3[3];
            }

            let mut r0 = 0.0;
            let mut r1 = 0.0;
            let mut r2 = 0.0;
            let mut r3 = 0.0;
            for i in 0..dc.remainder().len() {
                let dv = dc.remainder()[i];
                r0 += dv * sc0.remainder()[i];
                r1 += dv * sc1.remainder()[i];
                r2 += dv * sc2.remainder()[i];
                r3 += dv * sc3.remainder()[i];
            }

            acc0 += ((a0_0 + a0_1) + (a0_2 + a0_3)) + r0;
            acc1 += ((a1_0 + a1_1) + (a1_2 + a1_3)) + r1;
            acc2 += ((a2_0 + a2_1) + (a2_2 + a2_3)) + r2;
            acc3 += ((a3_0 + a3_1) + (a3_2 + a3_3)) + r3;

            offset = end;
        }

        oc[0] = acc0;
        oc[1] = acc1;
        oc[2] = acc2;
        oc[3] = acc3;
    }

    for (&c, dst) in col_chunks
        .remainder()
        .iter()
        .zip(out_chunks.into_remainder().iter_mut())
    {
        *dst = dot_unrolled4(d, &feature_matrix[c * n..(c + 1) * n]);
    }
}

/// 4-way unrolled `lp[i] += alpha * col[i]` returning `max(current_max, max_i lp[i])`.
#[inline]
pub fn axpy_and_max(lp: &mut [f64], col: &[f64], alpha: f64, current_max: f64) -> f64 {
    let n = lp.len().min(col.len());
    if n == 0 {
        return current_max;
    }
    let lp = &mut lp[..n];
    let col = &col[..n];

    let mut m0 = current_max;
    let mut m1 = current_max;
    let mut m2 = current_max;
    let mut m3 = current_max;

    let mut lc = lp.chunks_exact_mut(4);
    let mut cc = col.chunks_exact(4);
    for (l, c) in (&mut lc).zip(&mut cc) {
        let v0 = l[0] + alpha * c[0];
        let v1 = l[1] + alpha * c[1];
        let v2 = l[2] + alpha * c[2];
        let v3 = l[3] + alpha * c[3];
        l[0] = v0;
        l[1] = v1;
        l[2] = v2;
        l[3] = v3;
        if v0 > m0 {
            m0 = v0;
        }
        if v1 > m1 {
            m1 = v1;
        }
        if v2 > m2 {
            m2 = v2;
        }
        if v3 > m3 {
            m3 = v3;
        }
    }

    let mut max_lp = m0.max(m1).max(m2.max(m3));
    for (l, &c) in lc.into_remainder().iter_mut().zip(cc.remainder().iter()) {
        let v = *l + alpha * c;
        *l = v;
        if v > max_lp {
            max_lp = v;
        }
    }
    max_lp
}

/// 4-way unrolled `dst[i] += alpha * src[i]`.
#[inline]
pub fn axpy_unrolled4(dst: &mut [f64], src: &[f64], alpha: f64) {
    let n = dst.len().min(src.len());
    let dst = &mut dst[..n];
    let src = &src[..n];

    let mut dc = dst.chunks_exact_mut(4);
    let mut sc = src.chunks_exact(4);
    for (d, s) in (&mut dc).zip(&mut sc) {
        d[0] += alpha * s[0];
        d[1] += alpha * s[1];
        d[2] += alpha * s[2];
        d[3] += alpha * s[3];
    }
    for (d, &s) in dc.into_remainder().iter_mut().zip(sc.remainder().iter()) {
        *d += alpha * s;
    }
}

/// 4-way unrolled sparse binary gather sum `sum_{idx in indices} density[idx]` (zero multiplications).
#[inline]
pub fn gather_sum_u32(density: &[f64], indices: &[u32]) -> f64 {
    let mut s0 = 0.0;
    let mut s1 = 0.0;
    let mut s2 = 0.0;
    let mut s3 = 0.0;

    let mut ic = indices.chunks_exact(4);
    for chunk in &mut ic {
        s0 += density[chunk[0] as usize];
        s1 += density[chunk[1] as usize];
        s2 += density[chunk[2] as usize];
        s3 += density[chunk[3] as usize];
    }
    let mut rem = 0.0;
    for &idx in ic.remainder() {
        rem += density[idx as usize];
    }
    ((s0 + s1) + (s2 + s3)) + rem
}

/// 4-way unrolled sparse gather inner product `sum_k density[indices[k]] * values[k]`.
#[inline]
pub fn gather_dot_u32(density: &[f64], indices: &[u32], values: &[f64]) -> f64 {
    let m = indices.len().min(values.len());
    let indices = &indices[..m];
    let values = &values[..m];

    let mut s0 = 0.0;
    let mut s1 = 0.0;
    let mut s2 = 0.0;
    let mut s3 = 0.0;

    let mut ic = indices.chunks_exact(4);
    let mut vc = values.chunks_exact(4);
    for (idx, val) in (&mut ic).zip(&mut vc) {
        s0 += density[idx[0] as usize] * val[0];
        s1 += density[idx[1] as usize] * val[1];
        s2 += density[idx[2] as usize] * val[2];
        s3 += density[idx[3] as usize] * val[3];
    }
    let mut rem = 0.0;
    for (&idx, &val) in ic.remainder().iter().zip(vc.remainder().iter()) {
        rem += density[idx as usize] * val;
    }
    ((s0 + s1) + (s2 + s3)) + rem
}

/// 4-way unrolled sparse weighted second moment `sum_k density[indices[k]] * values[k]^2`.
#[inline]
pub fn gather_dot_sq_u32(density: &[f64], indices: &[u32], values: &[f64]) -> f64 {
    let m = indices.len().min(values.len());
    let indices = &indices[..m];
    let values = &values[..m];

    let mut s0 = 0.0;
    let mut s1 = 0.0;
    let mut s2 = 0.0;
    let mut s3 = 0.0;

    let mut ic = indices.chunks_exact(4);
    let mut vc = values.chunks_exact(4);
    for (idx, val) in (&mut ic).zip(&mut vc) {
        s0 += density[idx[0] as usize] * (val[0] * val[0]);
        s1 += density[idx[1] as usize] * (val[1] * val[1]);
        s2 += density[idx[2] as usize] * (val[2] * val[2]);
        s3 += density[idx[3] as usize] * (val[3] * val[3]);
    }
    let mut rem = 0.0;
    for (&idx, &val) in ic.remainder().iter().zip(vc.remainder().iter()) {
        rem += density[idx as usize] * (val * val);
    }
    ((s0 + s1) + (s2 + s3)) + rem
}

/// 4-way unrolled sparse partition-function delta `sum_k density[indices[k]] * (exp(alpha * values[k]) - 1)`.
#[inline]
pub fn gather_expm1_dot_u32(density: &[f64], indices: &[u32], values: &[f64], alpha: f64) -> f64 {
    let m = indices.len().min(values.len());
    let indices = &indices[..m];
    let values = &values[..m];

    let mut s0 = 0.0;
    let mut s1 = 0.0;
    let mut s2 = 0.0;
    let mut s3 = 0.0;

    let mut ic = indices.chunks_exact(4);
    let mut vc = values.chunks_exact(4);
    for (idx, val) in (&mut ic).zip(&mut vc) {
        s0 += density[idx[0] as usize] * fast_expm1(alpha * val[0]);
        s1 += density[idx[1] as usize] * fast_expm1(alpha * val[1]);
        s2 += density[idx[2] as usize] * fast_expm1(alpha * val[2]);
        s3 += density[idx[3] as usize] * fast_expm1(alpha * val[3]);
    }
    let mut rem = 0.0;
    for (&idx, &val) in ic.remainder().iter().zip(vc.remainder().iter()) {
        rem += density[idx as usize] * fast_expm1(alpha * val);
    }
    ((s0 + s1) + (s2 + s3)) + rem
}

/// 4-way unrolled dense partition-function trial `sum_i density[i] * exp(alpha * col[i])`.
#[inline]
pub fn dense_exp_dot_unrolled4(density: &[f64], col: &[f64], alpha: f64) -> f64 {
    let n = density.len().min(col.len());
    let d = &density[..n];
    let col = &col[..n];

    let mut s0 = 0.0;
    let mut s1 = 0.0;
    let mut s2 = 0.0;
    let mut s3 = 0.0;

    let mut dc = d.chunks_exact(4);
    let mut cc = col.chunks_exact(4);
    for (dv, cv) in (&mut dc).zip(&mut cc) {
        s0 += dv[0] * fast_exp(alpha * cv[0]);
        s1 += dv[1] * fast_exp(alpha * cv[1]);
        s2 += dv[2] * fast_exp(alpha * cv[2]);
        s3 += dv[3] * fast_exp(alpha * cv[3]);
    }
    let mut rem = 0.0;
    for (&dv, &cv) in dc.remainder().iter().zip(cc.remainder().iter()) {
        rem += dv * fast_exp(alpha * cv);
    }
    ((s0 + s1) + (s2 + s3)) + rem
}

/// Sparse binary indicator update `lp[idx] += alpha` tracking `max(current_max, lp[idx])`.
#[inline]
pub fn axpy_binary_ones_and_max(
    lp: &mut [f64],
    indices: &[u32],
    alpha: f64,
    current_max: f64,
) -> f64 {
    let mut max_lp = current_max;
    for &idx in indices {
        let dst = &mut lp[idx as usize];
        let v = *dst + alpha;
        *dst = v;
        if v > max_lp {
            max_lp = v;
        }
    }
    max_lp
}

/// Sparse non-zero update `lp[indices[k]] += alpha * values[k]` tracking `max(current_max, lp[indices[k]])`.
#[inline]
pub fn axpy_sparse_and_max(
    lp: &mut [f64],
    indices: &[u32],
    values: &[f64],
    alpha: f64,
    current_max: f64,
) -> f64 {
    let mut max_lp = current_max;
    for (&idx, &val) in indices.iter().zip(values.iter()) {
        let dst = &mut lp[idx as usize];
        let v = *dst + alpha * val;
        *dst = v;
        if v > max_lp {
            max_lp = v;
        }
    }
    max_lp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_exp_matches_std_exp_within_4_ulp_across_100k_points() {
        let n = 100_000usize;
        let x_min = -750.0f64;
        let x_max = 700.0f64;
        let mut max_rel_err = 0.0f64;
        let mut max_ulp = 0u64;

        for i in 0..=n {
            let x = x_min + (x_max - x_min) * (i as f64) / (n as f64);
            let expected = x.exp();
            let actual = fast_exp(x);

            let ulp = expected.to_bits().abs_diff(actual.to_bits());
            if ulp > max_ulp {
                max_ulp = ulp;
            }

            if x >= -708.396_418_532_264_1 {
                let rel = (actual - expected).abs() / expected;
                if rel > max_rel_err {
                    max_rel_err = rel;
                }
            } else if expected > 0.0 {
                // Subnormal region: verify <= 4 ULP bit accuracy
                assert!(
                    ulp <= 4,
                    "subnormal ULP exceeded at x={x}: expected={expected:e}, actual={actual:e}, ulp={ulp}"
                );
            } else {
                assert_eq!(actual, 0.0);
            }
        }

        assert!(
            max_rel_err < 2e-15,
            "max_rel_err={max_rel_err:e} exceeded 2e-15"
        );
        assert!(max_ulp <= 4, "max_ulp={max_ulp} exceeded 4 ULP");

        // Exact boundary and IEEE-754 special-value checks
        assert_eq!(fast_exp(0.0), 1.0);
        assert_eq!(fast_exp(-1000.0), 0.0);
        assert_eq!(fast_exp(f64::NEG_INFINITY), 0.0);
        assert_eq!(fast_exp(1000.0), f64::INFINITY);
        assert_eq!(fast_exp(f64::INFINITY), f64::INFINITY);
        assert!(fast_exp(f64::NAN).is_nan());
    }

    #[test]
    fn fused_exp_slice_and_tiled_dots_match_reference() {
        let n = 2507usize; // intentionally non-multiple of 4 and 1024
        let lp: Vec<f64> = (0..n).map(|i| -((i % 37) as f64) * 0.31).collect();
        let bw: Vec<f64> = (0..n).map(|i| 0.5 + ((i % 11) as f64) * 0.1).collect();
        let lpn = -0.15;

        let mut d_fast = vec![0.0; n];
        let sum_fast = fast_exp_neg_slice(&lp, lpn, None, &mut d_fast);
        let d_ref: Vec<f64> = lp.iter().map(|&v| (v - lpn).exp()).collect();
        let sum_ref: f64 = d_ref.iter().sum();
        assert!((sum_fast - sum_ref).abs() / sum_ref < 1e-14);
        for i in 0..n {
            assert!((d_fast[i] - d_ref[i]).abs() / d_ref[i] < 2e-15);
        }

        let mut d_bias = vec![0.0; n];
        let sum_bias = fast_exp_neg_slice(&lp, lpn, Some(&bw), &mut d_bias);
        let sum_bias_ref: f64 = lp
            .iter()
            .zip(bw.iter())
            .map(|(&v, &b)| (v - lpn).exp() * b)
            .sum();
        assert!((sum_bias - sum_bias_ref).abs() / sum_bias_ref < 1e-14);

        // Test 7 columns (4-col tiled group + 3-col remainder)
        let nf = 7usize;
        let mut mat = vec![0.0; n * nf];
        for j in 0..nf {
            for i in 0..n {
                mat[j * n + i] = (((i * (j + 3)) % 97) as f64) / 97.0;
            }
        }
        let cols = [0, 2, 3, 4, 5, 6, 1];
        let mut out_sums = vec![0.0; cols.len()];
        dot_multi_cols_tiled(&d_fast, &mat, n, &cols, &mut out_sums);
        for (m, &c) in cols.iter().enumerate() {
            let expected: f64 = d_fast
                .iter()
                .zip(&mat[c * n..(c + 1) * n])
                .map(|(&d, &x)| d * x)
                .sum();
            assert!((out_sums[m] - expected).abs() / expected.max(1.0) < 1e-14);
        }
    }

    #[test]
    fn sparse_and_axpy_kernels_match_dense_reference() {
        let n = 131usize;
        let d: Vec<f64> = (0..n).map(|i| 0.1 + (i as f64) * 0.01).collect();
        let mut col = vec![0.0; n];
        let mut idx = Vec::new();
        let mut val = Vec::new();
        for i in (3..n).step_by(5) {
            let v = (i as f64) / (n as f64);
            col[i] = v;
            idx.push(i as u32);
            val.push(v);
        }

        let dot_ref = dot_unrolled4(&d, &col);
        let dot_sp = gather_dot_u32(&d, &idx, &val);
        assert!((dot_ref - dot_sp).abs() < 1e-13);

        let sq_ref = dot_sq_unrolled4(&d, &col);
        let sq_sp = gather_dot_sq_u32(&d, &idx, &val);
        assert!((sq_ref - sq_sp).abs() < 1e-13);

        let dn: f64 = d.iter().sum();
        let alpha = 0.73;
        let z_dense = dense_exp_dot_unrolled4(&d, &col, alpha);
        let z_sparse = dn + gather_expm1_dot_u32(&d, &idx, &val, alpha);
        assert!((z_dense - z_sparse).abs() / z_dense < 1e-14);

        let mut lp1: Vec<f64> = (0..n).map(|i| -((i % 7) as f64)).collect();
        let mut lp2 = lp1.clone();
        let max1 = axpy_and_max(&mut lp1, &col, alpha, 0.0);
        let max2 = axpy_sparse_and_max(&mut lp2, &idx, &val, alpha, 0.0);
        assert!((max1 - max2).abs() < 1e-15);
        assert_eq!(lp1, lp2);
    }
}
