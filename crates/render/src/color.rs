//! Colour matrix and range conversion shared between CPU reference rendering
//! and Kiri's WGSL viewer shader (`BT.601`, `BT.709`, `BT.2020`; limited TV vs full PC).

use kiri_core::{ColorMatrix, ColorRange};

/// Normalized YCbCr-to-RGB matrix and range coefficients matching the viewer WGSL shader.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct YuvCoefficients {
    /// Offset subtracted from normalized Y (`16/255` for limited TV, `0.0` for full PC).
    pub y_offset: f32,
    /// Scale multiplying `(Y - y_offset)`.
    pub y_scale: f32,
    /// Scale multiplying `(Cb - 0.5)` and `(Cr - 0.5)`.
    pub uv_scale: f32,
    /// Luma-to-R coefficient (`2 * (1 - Kr)`).
    pub r_cr: f32,
    /// Cb-to-G coefficient (`-2 * Kb * (1 - Kb) / Kg`).
    pub g_cb: f32,
    /// Cr-to-G coefficient (`-2 * Kr * (1 - Kr) / Kg`).
    pub g_cr: f32,
    /// Cb-to-B coefficient (`2 * (1 - Kb)`).
    pub b_cb: f32,
}

/// Returns exact ITU-R matrix + range coefficients for `(matrix, range)`.
#[must_use]
pub const fn yuv_coefficients(matrix: ColorMatrix, range: ColorRange) -> YuvCoefficients {
    let (y_offset, y_scale, uv_scale) = match range {
        ColorRange::Limited => (16.0 / 255.0, 255.0 / 219.0, 255.0 / 224.0),
        ColorRange::Full => (0.0, 1.0, 1.0),
    };
    let (kr, kb) = match matrix {
        ColorMatrix::Bt601 => (0.299_f32, 0.114_f32),
        ColorMatrix::Bt709 => (0.2126_f32, 0.0722_f32),
        ColorMatrix::Bt2020 => (0.2627_f32, 0.0593_f32),
    };
    let kg = 1.0 - kr - kb;
    YuvCoefficients {
        y_offset,
        y_scale,
        uv_scale,
        r_cr: 2.0 * (1.0 - kr),
        g_cb: -2.0 * kb * (1.0 - kb) / kg,
        g_cr: -2.0 * kr * (1.0 - kr) / kg,
        b_cb: 2.0 * (1.0 - kb),
    }
}

/// Converts a single normalized YCbCr sample in `[0.0, 1.0]` to clamped RGB8.
#[must_use]
pub fn ycbcr_to_rgb8(y: f32, cb: f32, cr: f32, coeffs: YuvCoefficients) -> [u8; 3] {
    let yy = (y - coeffs.y_offset) * coeffs.y_scale;
    let u = (cb - (128.0 / 255.0)) * coeffs.uv_scale;
    let v = (cr - (128.0 / 255.0)) * coeffs.uv_scale;
    let r = (yy + coeffs.r_cr * v).clamp(0.0, 1.0);
    let g = (yy + coeffs.g_cb * u + coeffs.g_cr * v).clamp(0.0, 1.0);
    let b = (yy + coeffs.b_cb * u).clamp(0.0, 1.0);
    [
        (r * 255.0).round() as u8,
        (g * 255.0).round() as u8,
        (b * 255.0).round() as u8,
    ]
}

/// Converts planar `yuv420p` planes into RGBA8 using the specified matrix and range.
#[must_use]
pub fn yuv420p_to_rgba8(
    y_plane: &[u8],
    u_plane: &[u8],
    v_plane: &[u8],
    width: u32,
    height: u32,
    matrix: ColorMatrix,
    range: ColorRange,
) -> Vec<u8> {
    let w = width as usize;
    let h = height as usize;
    let uw = w / 2;
    let coeffs = yuv_coefficients(matrix, range);
    let mut out = Vec::with_capacity(w.saturating_mul(h).saturating_mul(4));

    for py in 0..h {
        let row_y = py * w;
        let row_uv = (py / 2) * uw;
        for px in 0..w {
            let y_val = f32::from(y_plane.get(row_y + px).copied().unwrap_or(16)) / 255.0;
            let uv_idx = row_uv + (px / 2);
            let u_val = f32::from(u_plane.get(uv_idx).copied().unwrap_or(128)) / 255.0;
            let v_val = f32::from(v_plane.get(uv_idx).copied().unwrap_or(128)) / 255.0;
            let [r, g, b] = ycbcr_to_rgb8(y_val, u_val, v_val, coeffs);
            out.extend_from_slice(&[r, g, b, 255]);
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn limited_and_full_range_map_black_and_white_accurately() {
        for matrix in [ColorMatrix::Bt601, ColorMatrix::Bt709, ColorMatrix::Bt2020] {
            let tv = yuv_coefficients(matrix, ColorRange::Limited);
            let tv_black = ycbcr_to_rgb8(16.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0, tv);
            let tv_white = ycbcr_to_rgb8(235.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0, tv);
            assert_eq!(tv_black, [0, 0, 0]);
            assert_eq!(tv_white, [255, 255, 255]);

            let pc = yuv_coefficients(matrix, ColorRange::Full);
            let pc_black = ycbcr_to_rgb8(0.0, 128.0 / 255.0, 128.0 / 255.0, pc);
            let pc_white = ycbcr_to_rgb8(1.0, 128.0 / 255.0, 128.0 / 255.0, pc);
            assert_eq!(pc_black, [0, 0, 0]);
            assert_eq!(pc_white, [255, 255, 255]);
        }
    }

    #[test]
    fn yuv420p_to_rgba8_matches_dimensions_and_bt709_differs_from_bt601() {
        let y = vec![128_u8; 4];
        let u = vec![40_u8; 1];
        let v = vec![220_u8; 1];
        let r601 = yuv420p_to_rgba8(&y, &u, &v, 2, 2, ColorMatrix::Bt601, ColorRange::Limited);
        let r709 = yuv420p_to_rgba8(&y, &u, &v, 2, 2, ColorMatrix::Bt709, ColorRange::Limited);
        let r2020 = yuv420p_to_rgba8(&y, &u, &v, 2, 2, ColorMatrix::Bt2020, ColorRange::Limited);
        assert_eq!(r601.len(), 16);
        assert_eq!(r601[3], 255);
        assert_ne!(r601, r709);
        assert_ne!(r709, r2020);
    }
}
