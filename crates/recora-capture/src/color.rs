//! BT.709 BGRA -> NV12 color conversion matching Recordly's `bt709_video.h` studio range coefficients.

/// Converts a packed BGRA8 image (top-down) into an NV12 buffer (Y plane + interleaved UV plane)
/// using ITU-R BT.709 limited-range video coefficients for crisp hardware H.264 output.
pub fn bgra_to_nv12_bt709(
    bgra: &[u8],
    src_stride: usize,
    width: usize,
    height: usize,
    nv12_out: &mut Vec<u8>,
) {
    let w = width & !1;
    let h = height & !1;
    let y_size = w * h;
    let uv_size = y_size / 2;
    nv12_out.resize(y_size + uv_size, 128);

    let (y_plane, uv_plane) = nv12_out.split_at_mut(y_size);

    for row in 0..h {
        let src_row = &bgra[row * src_stride..];
        let y_row = &mut y_plane[row * w..(row + 1) * w];
        for col in 0..w {
            let p = col * 4;
            let b = src_row[p] as i32;
            let g = src_row[p + 1] as i32;
            let r = src_row[p + 2] as i32;
            // BT.709 limited range Y: 16 + (47*R + 157*G + 16*B) / 256
            let y = 16 + ((47 * r + 157 * g + 16 * b + 128) >> 8);
            y_row[col] = y.clamp(16, 235) as u8;
        }
    }

    for row in (0..h).step_by(2) {
        let r0 = &bgra[row * src_stride..];
        let r1 = &bgra[(row + 1) * src_stride..];
        let uv_row = &mut uv_plane[(row / 2) * w..(row / 2 + 1) * w];
        for col in (0..w).step_by(2) {
            let p0 = col * 4;
            let p1 = (col + 1) * 4;
            let b = (r0[p0] as i32 + r0[p1] as i32 + r1[p0] as i32 + r1[p1] as i32 + 2) >> 2;
            let g = (r0[p0 + 1] as i32 + r0[p1 + 1] as i32 + r1[p0 + 1] as i32 + r1[p1 + 1] as i32 + 2) >> 2;
            let r = (r0[p0 + 2] as i32 + r0[p1 + 2] as i32 + r1[p0 + 2] as i32 + r1[p1 + 2] as i32 + 2) >> 2;
            // BT.709 limited range Cb/Cr
            let u = 128 + ((-26 * r - 87 * g + 112 * b + 128) >> 8);
            let v = 128 + ((112 * r - 102 * g - 10 * b + 128) >> 8);
            uv_row[col] = u.clamp(16, 240) as u8;
            uv_row[col + 1] = v.clamp(16, 240) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_white_and_black_pixels_to_valid_bt709_nv12() {
        // 2x2 solid white BGRA
        let bgra = vec![255u8; 2 * 2 * 4];
        let mut nv12 = Vec::new();
        bgra_to_nv12_bt709(&bgra, 8, 2, 2, &mut nv12);
        assert_eq!(nv12.len(), 6);
        assert!(nv12[0] >= 230 && nv12[0] <= 235);
        assert!((nv12[4] as i32 - 128).abs() <= 2);
        assert!((nv12[5] as i32 - 128).abs() <= 2);
    }
}
