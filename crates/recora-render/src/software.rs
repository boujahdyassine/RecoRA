//! High-speed multi-threaded deterministic software frame compositor for RecoRA export.
//! Renders smooth wallpaper gradients, drop shadow, anti-aliased rounded video frame with
//! bilinear-filtered spring camera zoom/pan + crop, blur redactions, text callouts,
//! rotated vector arrow or circle cursor + click ripples, and burned-in styled captions
//! directly into BGRA8 for Media Foundation H.264 or standalone GIF.

use crate::build_compositor_uniforms;
use recora_core::{AnnotationType, CursorStyle, ProjectEditorState};
use recora_timeline::{CameraFrameState, CursorPose};
use std::path::Path;

/// Pre-fitted custom wallpaper backdrop image in RGBA8 matching export canvas dimensions.
#[derive(Debug, Clone)]
pub struct BackdropImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Loads a user-selected wallpaper image from disk, center-crops (cover-fits) it to
/// `out_w x out_h`, and applies optional Gaussian blur once before frame export.
pub fn load_wallpaper_backdrop(
    wallpaper: &str,
    out_w: u32,
    out_h: u32,
    blur_amount: f32,
) -> Option<BackdropImage> {
    let trimmed = wallpaper.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("gradient:") {
        return None;
    }
    let path = Path::new(trimmed);
    if !path.is_file() {
        return None;
    }
    let dyn_img = image::open(path).ok()?;
    let src_rgba = dyn_img.to_rgba8();
    let (sw, sh) = src_rgba.dimensions();
    if sw == 0 || sh == 0 {
        return None;
    }

    // Center-crop ("cover") to match output canvas aspect ratio without distortion
    let src_aspect = (sw as f32) / (sh as f32);
    let dst_aspect = (out_w.max(1) as f32) / (out_h.max(1) as f32);
    let (crop_x, crop_y, crop_w, crop_h) = if src_aspect > dst_aspect {
        let cw = ((sh as f32) * dst_aspect).round().clamp(1.0, sw as f32) as u32;
        ((sw - cw) / 2, 0, cw, sh)
    } else {
        let ch = ((sw as f32) / dst_aspect).round().clamp(1.0, sh as f32) as u32;
        (0, (sh - ch) / 2, sw, ch)
    };

    let cropped = image::imageops::crop_imm(&src_rgba, crop_x, crop_y, crop_w, crop_h).to_image();
    let mut fitted = image::imageops::resize(
        &cropped,
        out_w.max(2),
        out_h.max(2),
        image::imageops::FilterType::Triangle,
    );
    if blur_amount > 0.01 {
        let sigma = (blur_amount.clamp(0.0, 1.0) * 16.0).max(0.5);
        fitted = image::imageops::blur(&fitted, sigma);
    }

    Some(BackdropImage {
        width: fitted.width(),
        height: fitted.height(),
        rgba: fitted.into_raw(),
    })
}

/// Composites a single output frame into `out_bgra` (`out_w * out_h * 4` bytes, BGRA8).
#[allow(clippy::too_many_arguments)]
pub fn composite_frame_bgra(
    source_rgba: &[u8],
    src_w: u32,
    src_h: u32,
    out_w: u32,
    out_h: u32,
    state: &ProjectEditorState,
    camera: &CameraFrameState,
    cursor: Option<&CursorPose>,
    backdrop: Option<&BackdropImage>,
    source_time_ms: f64,
    out_bgra: &mut Vec<u8>,
) {
    let ow = out_w.max(2) as usize;
    let oh = out_h.max(2) as usize;
    let sw = src_w.max(1) as usize;
    let sh = src_h.max(1) as usize;
    out_bgra.resize(ow * oh * 4, 255);

    let uniforms = build_compositor_uniforms(state, camera, cursor, out_w, out_h, src_w, src_h);
    let [vx, vy, vw, vh] = uniforms.video_rect;
    let [crop_x, crop_y, crop_w, crop_h] = uniforms.crop_rect;
    let zoom = uniforms.camera_zoom_focus[0].max(1.0);
    let focus_x = uniforms.camera_zoom_focus[1];
    let focus_y = uniforms.camera_zoom_focus[2];
    let bg_a = uniforms.bg_color_a;
    let bg_b = uniforms.bg_color_b;
    let radius_px = uniforms.style_params[0];
    let shadow_int = uniforms.style_params[1];
    let angle = uniforms.style_params[2];

    let frame_x0 = vx * (ow as f32);
    let frame_y0 = vy * (oh as f32);
    let frame_w = (vw * (ow as f32)).max(1.0);
    let frame_h = (vh * (oh as f32)).max(1.0);
    let frame_x1 = frame_x0 + frame_w;
    let frame_y1 = frame_y0 + frame_h;
    let frame_cx = frame_x0 + frame_w * 0.5;
    let frame_cy = frame_y0 + frame_h * 0.5;
    let half_w = frame_w * 0.5;
    let half_h = frame_h * 0.5;
    let rad = radius_px.min(half_w.min(half_h));

    let inner_x0 = frame_x0 + rad + 2.0;
    let inner_x1 = frame_x1 - rad - 2.0;
    let inner_y0 = frame_y0 + rad + 2.0;
    let inner_y1 = frame_y1 - rad - 2.0;

    let shadow_min_x = frame_x0 - 38.0;
    let shadow_max_x = frame_x1 + 38.0;
    let shadow_min_y = frame_y0 - 24.0;
    let shadow_max_y = frame_y1 + 52.0;

    let dir_x = angle.cos();
    let dir_y = angle.sin();
    let inv_ow = 1.0 / (ow as f32);
    let inv_oh = 1.0 / (oh as f32);
    let inv_fw = 1.0 / frame_w;
    let inv_fh = 1.0 / frame_h;
    let inv_zoom = 1.0 / zoom;
    let has_source = source_rgba.len() >= sw * sh * 4;
    let sw_max = (sw - 1) as f32;
    let sh_max = (sh - 1) as f32;

    // 1. Multi-threaded parallel row rendering: gradient + shadow + bilinear zoomed rounded video
    let row_bytes = ow * 4;
    let num_threads = if oh >= 256 {
        std::thread::available_parallelism()
            .map(|n| n.get().clamp(1, 8))
            .unwrap_or(4)
    } else {
        1
    };
    let rows_per_chunk = oh.div_ceil(num_threads).max(1);

    std::thread::scope(|scope| {
        for (chunk_idx, band) in out_bgra.chunks_mut(rows_per_chunk * row_bytes).enumerate() {
            let y_start = chunk_idx * rows_per_chunk;
            let band_rows = band.len() / row_bytes;
            scope.spawn(move || {
                for local_y in 0..band_rows {
                    let y = y_start + local_y;
                    let ny = (y as f32 + 0.5) * inv_oh;
                    let py = y as f32 + 0.5;
                    let in_shadow_y = py >= shadow_min_y && py <= shadow_max_y;
                    let in_frame_y = py >= frame_y0 - 2.0 && py <= frame_y1 + 2.0;
                    let in_interior_y = py > inner_y0 && py < inner_y1;
                    let row = &mut band[local_y * row_bytes..(local_y + 1) * row_bytes];

                    for x in 0..ow {
                        let px = x as f32 + 0.5;
                        let off = x * 4;

                        // Fast path: deep inside video frame interior (zero SDF/gradient math!)
                        if has_source && in_interior_y && px > inner_x0 && px < inner_x1 {
                            let lx = (px - frame_x0) * inv_fw;
                            let ly = (py - frame_y0) * inv_fh;
                            let zx = ((lx - focus_x) * inv_zoom + focus_x).clamp(0.0, 1.0);
                            let zy = ((ly - focus_y) * inv_zoom + focus_y).clamp(0.0, 1.0);
                            let fx = (crop_x + zx * crop_w).clamp(0.0, 1.0) * sw_max;
                            let fy = (crop_y + zy * crop_h).clamp(0.0, 1.0) * sh_max;
                            let [r, g, b] = sample_bilinear_rgba(source_rgba, sw, sh, fx, fy);
                            row[off] = b;
                            row[off + 1] = g;
                            row[off + 2] = r;
                            row[off + 3] = 255;
                            continue;
                        }

                        // Custom wallpaper image backdrop OR solid/gradient color fallback
                        let (mut r, mut g, mut b) = if let Some(bg) = backdrop {
                            if (bg.width as usize) == ow && (bg.height as usize) == oh {
                                let bo = (y * ow + x) * 4;
                                (
                                    bg.rgba[bo] as f32 / 255.0,
                                    bg.rgba[bo + 1] as f32 / 255.0,
                                    bg.rgba[bo + 2] as f32 / 255.0,
                                )
                            } else {
                                let nx = px * inv_ow;
                                let g_t =
                                    ((nx - 0.5) * dir_x + (ny - 0.5) * dir_y + 0.5).clamp(0.0, 1.0);
                                (
                                    bg_a[0] + (bg_b[0] - bg_a[0]) * g_t,
                                    bg_a[1] + (bg_b[1] - bg_a[1]) * g_t,
                                    bg_a[2] + (bg_b[2] - bg_a[2]) * g_t,
                                )
                            }
                        } else {
                            let nx = px * inv_ow;
                            let g_t =
                                ((nx - 0.5) * dir_x + (ny - 0.5) * dir_y + 0.5).clamp(0.0, 1.0);
                            (
                                bg_a[0] + (bg_b[0] - bg_a[0]) * g_t,
                                bg_a[1] + (bg_b[1] - bg_a[1]) * g_t,
                                bg_a[2] + (bg_b[2] - bg_a[2]) * g_t,
                            )
                        };

                        // Drop shadow (bounded to shadow region only)
                        if shadow_int > 0.01
                            && in_shadow_y
                            && px >= shadow_min_x
                            && px <= shadow_max_x
                        {
                            let sd_shadow = rounded_box_sdf(
                                px - frame_cx,
                                py - (frame_cy + 14.0),
                                half_w,
                                half_h,
                                rad,
                            );
                            if sd_shadow < 36.0 {
                                let falloff = (1.0 - (sd_shadow.max(0.0) / 36.0)).powi(2);
                                let darken = 1.0 - (falloff * shadow_int * 0.52).clamp(0.0, 0.72);
                                r *= darken;
                                g *= darken;
                                b *= darken;
                            }
                        }

                        // Rounded corner / edge video blending
                        if has_source
                            && in_frame_y
                            && px >= frame_x0 - 2.0
                            && px <= frame_x1 + 2.0
                        {
                            let sd_frame =
                                rounded_box_sdf(px - frame_cx, py - frame_cy, half_w, half_h, rad);
                            if sd_frame <= 1.0 {
                                let coverage = (0.5 - sd_frame).clamp(0.0, 1.0);
                                let lx = ((px - frame_x0) * inv_fw).clamp(0.0, 1.0);
                                let ly = ((py - frame_y0) * inv_fh).clamp(0.0, 1.0);
                                let zx = ((lx - focus_x) * inv_zoom + focus_x).clamp(0.0, 1.0);
                                let zy = ((ly - focus_y) * inv_zoom + focus_y).clamp(0.0, 1.0);
                                let fx = (crop_x + zx * crop_w).clamp(0.0, 1.0) * sw_max;
                                let fy = (crop_y + zy * crop_h).clamp(0.0, 1.0) * sh_max;
                                let [sr, sg, sb] =
                                    sample_bilinear_rgba(source_rgba, sw, sh, fx, fy);
                                let vr = sr as f32 / 255.0;
                                let vg = sg as f32 / 255.0;
                                let vb = sb as f32 / 255.0;

                                r = r + (vr - r) * coverage;
                                g = g + (vg - g) * coverage;
                                b = b + (vb - b) * coverage;
                            }
                        }

                        row[off] = (b.clamp(0.0, 1.0) * 255.0) as u8;
                        row[off + 1] = (g.clamp(0.0, 1.0) * 255.0) as u8;
                        row[off + 2] = (r.clamp(0.0, 1.0) * 255.0) as u8;
                        row[off + 3] = 255;
                    }
                }
            });
        }
    });

    // Helper mapping normalized video coordinate -> output pixel coordinate
    let map_pt = |nx: f32, ny: f32| -> (f32, f32) {
        let zx = (nx - focus_x) * zoom + focus_x;
        let zy = (ny - focus_y) * zoom + focus_y;
        (frame_x0 + zx * frame_w, frame_y0 + zy * frame_h)
    };

    // 2. Active Blur Redactions & Text Callout Boxes
    for ann in &state.annotation_regions {
        if source_time_ms < ann.start_ms || source_time_ms > ann.end_ms {
            continue;
        }
        let (cx, cy) = map_pt(ann.position.x / 100.0, ann.position.y / 100.0);
        let aw = (ann.size.width / 100.0) * frame_w;
        let ah = (ann.size.height / 100.0) * frame_h;
        let x0 = (cx - aw * 0.5).max(frame_x0) as i32;
        let y0 = (cy - ah * 0.5).max(frame_y0) as i32;
        let x1 = (cx + aw * 0.5).min(frame_x1) as i32;
        let y1 = (cy + ah * 0.5).min(frame_y1) as i32;
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        match ann.r#type {
            AnnotationType::Blur => {
                let block = ((ow / 96).clamp(8, 20)) as usize;
                let y_lo = y0.max(0) as usize;
                let y_hi = y1.min(oh as i32) as usize;
                let x_lo = x0.max(0) as usize;
                let x_hi = x1.min(ow as i32) as usize;
                for by in (y_lo..y_hi).step_by(block) {
                    for bx in (x_lo..x_hi).step_by(block) {
                        let sample_off = (by * ow + bx) * 4;
                        let sb = out_bgra[sample_off];
                        let sg = out_bgra[sample_off + 1];
                        let sr = out_bgra[sample_off + 2];
                        for py in by..(by + block).min(y_hi) {
                            for px in bx..(bx + block).min(x_hi) {
                                let o = (py * ow + px) * 4;
                                out_bgra[o] = sb;
                                out_bgra[o + 1] = sg;
                                out_bgra[o + 2] = sr;
                            }
                        }
                    }
                }
            }
            AnnotationType::Text => {
                fill_rect_bgra(out_bgra, ow, oh, x0, y0, x1, y1, [11, 9, 9], 0.92);
                draw_rect_outline_bgra(out_bgra, ow, oh, x0, y0, x1, y1, 2, [255, 255, 255], 0.95);
                let label = ann.text_content.as_deref().unwrap_or(&ann.content);
                let scale = (((y1 - y0) as usize) / 14).clamp(2, 5);
                draw_centered_text_bgra(
                    out_bgra,
                    ow,
                    oh,
                    (x0 + x1) / 2,
                    (y0 + y1) / 2,
                    label,
                    scale,
                    [255, 255, 255],
                );
            }
            AnnotationType::Figure | AnnotationType::Image => {
                draw_rect_outline_bgra(out_bgra, ow, oh, x0, y0, x1, y1, 2, [36, 191, 251], 0.92);
            }
        }
    }

    // 3. Smoothed Vector Arrow or Circle Cursor & Expanding Click Ripples
    if let Some(cur) = cursor {
        for rip in &cur.ripples {
            let (rx, ry) = map_pt(rip.x, rip.y);
            let rad_px = (12.0 + rip.progress * 38.0) * rip.scale;
            let alpha = ((1.0 - rip.progress) * rip.opacity).clamp(0.0, 1.0);
            draw_ring_bgra(out_bgra, ow, oh, rx, ry, rad_px, 3.0, [250, 165, 96], alpha);
        }

        if state.show_cursor && cur.opacity > 0.02 {
            let (cx, cy) = map_pt(cur.x, cur.y);
            if state.cursor_style == CursorStyle::Circle {
                let rad_px = (cur.scale * 4.0).clamp(6.0, 24.0);
                draw_filled_circle_bgra(out_bgra, ow, oh, cx, cy, rad_px, [255, 255, 255], cur.opacity);
                draw_ring_bgra(out_bgra, ow, oh, cx, cy, rad_px, 2.0, [11, 9, 9], cur.opacity);
            } else {
                let scale_px = (cur.scale * 8.5 * (oh as f32 / 1080.0).clamp(0.5, 2.0)).clamp(14.0, 56.0);
                draw_arrow_cursor_bgra(
                    out_bgra,
                    ow,
                    oh,
                    cx,
                    cy,
                    scale_px,
                    cur.rotation_rad,
                    cur.opacity,
                );
            }
        }
    }

    // 4. Burned-in Styled Auto-Captions (boxed ArtCraft bar)
    if state.auto_caption_settings.enabled {
        if let Some(cue) = state
            .auto_captions
            .iter()
            .find(|c| source_time_ms >= c.start_ms && source_time_ms <= c.end_ms)
        {
            let text = cue.text.trim();
            if !text.is_empty() {
                let scale = ((state.auto_caption_settings.font_size / 11.0)
                    * (oh as f32 / 1080.0).clamp(0.6, 2.0))
                .round()
                .clamp(2.0, 6.0) as usize;
                let text_w = measure_text_px(text, scale) as i32;
                let text_h = (7 * scale) as i32;
                let pad_x = (scale * 6) as i32;
                let pad_y = (scale * 4) as i32;

                let y_off = ((state.auto_caption_settings.bottom_offset / 100.0) * (oh as f32))
                    .round() as i32;
                let center_x = (ow as i32) / 2;
                let center_y = (oh as i32) - (oh as i32 / 14).max(36) - y_off;

                let max_box_w = ((ow as f32) * 0.88) as i32;
                let half_bw = ((text_w + pad_x * 2).min(max_box_w)) / 2;
                let half_bh = (text_h + pad_y * 2) / 2;

                let bx0 = (center_x - half_bw).max(8);
                let by0 = (center_y - half_bh).max(8);
                let bx1 = (center_x + half_bw).min(ow as i32 - 8);
                let by1 = (center_y + half_bh).min(oh as i32 - 8);

                fill_rect_bgra(out_bgra, ow, oh, bx0, by0, bx1, by1, [11, 9, 9], 0.88);
                draw_rect_outline_bgra(out_bgra, ow, oh, bx0, by0, bx1, by1, 1, [200, 200, 210], 0.45);
                draw_centered_text_bgra(
                    out_bgra,
                    ow,
                    oh,
                    center_x,
                    center_y,
                    text,
                    scale,
                    [255, 255, 255],
                );
            }
        }
    }
}

#[inline]
fn sample_bilinear_rgba(src: &[u8], sw: usize, sh: usize, fx: f32, fy: f32) -> [u8; 3] {
    let x0 = (fx.floor() as usize).min(sw - 1);
    let y0 = (fy.floor() as usize).min(sh - 1);
    let x1 = (x0 + 1).min(sw - 1);
    let y1 = (y0 + 1).min(sh - 1);
    let tx = fx - (x0 as f32);
    let ty = fy - (y0 as f32);
    let itx = 1.0 - tx;
    let ity = 1.0 - ty;

    let w00 = itx * ity;
    let w10 = tx * ity;
    let w01 = itx * ty;
    let w11 = tx * ty;

    let o00 = (y0 * sw + x0) * 4;
    let o10 = (y0 * sw + x1) * 4;
    let o01 = (y1 * sw + x0) * 4;
    let o11 = (y1 * sw + x1) * 4;

    let r = src[o00] as f32 * w00
        + src[o10] as f32 * w10
        + src[o01] as f32 * w01
        + src[o11] as f32 * w11;
    let g = src[o00 + 1] as f32 * w00
        + src[o10 + 1] as f32 * w10
        + src[o01 + 1] as f32 * w01
        + src[o11 + 1] as f32 * w11;
    let b = src[o00 + 2] as f32 * w00
        + src[o10 + 2] as f32 * w10
        + src[o01 + 2] as f32 * w01
        + src[o11 + 2] as f32 * w11;

    [r as u8, g as u8, b as u8]
}

#[inline]
fn rounded_box_sdf(px: f32, py: f32, bx: f32, by: f32, r: f32) -> f32 {
    let qx = px.abs() - bx + r;
    let qy = py.abs() - by + r;
    let out_len = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    out_len + qx.max(qy).min(0.0) - r
}

#[allow(clippy::too_many_arguments)]
fn fill_rect_bgra(
    buf: &mut [u8],
    w: usize,
    h: usize,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    bgr: [u8; 3],
    alpha: f32,
) {
    let min_x = x0.max(0) as usize;
    let max_x = x1.min(w as i32).max(0) as usize;
    let min_y = y0.max(0) as usize;
    let max_y = y1.min(h as i32).max(0) as usize;
    for y in min_y..max_y {
        for x in min_x..max_x {
            blend_px_bgra(buf, w, x, y, bgr, alpha);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_rect_outline_bgra(
    buf: &mut [u8],
    w: usize,
    h: usize,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    thickness: i32,
    bgr: [u8; 3],
    alpha: f32,
) {
    let min_x = x0.max(0);
    let max_x = x1.min(w as i32);
    let min_y = y0.max(0);
    let max_y = y1.min(h as i32);
    for y in min_y..max_y {
        for x in min_x..max_x {
            let on_edge = x < min_x + thickness
                || x >= max_x - thickness
                || y < min_y + thickness
                || y >= max_y - thickness;
            if on_edge {
                blend_px_bgra(buf, w, x as usize, y as usize, bgr, alpha);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_filled_circle_bgra(
    buf: &mut [u8],
    w: usize,
    h: usize,
    cx: f32,
    cy: f32,
    radius: f32,
    bgr: [u8; 3],
    alpha: f32,
) {
    let min_x = ((cx - radius - 1.0).floor() as i32).max(0);
    let max_x = ((cx + radius + 1.0).ceil() as i32).min(w as i32 - 1);
    let min_y = ((cy - radius - 1.0).floor() as i32).max(0);
    let max_y = ((cy + radius + 1.0).ceil() as i32).min(h as i32 - 1);
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
            if d <= radius + 0.5 {
                let cov = (radius + 0.5 - d).clamp(0.0, 1.0);
                blend_px_bgra(buf, w, x as usize, y as usize, bgr, alpha * cov);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_ring_bgra(
    buf: &mut [u8],
    w: usize,
    h: usize,
    cx: f32,
    cy: f32,
    radius: f32,
    thickness: f32,
    bgr: [u8; 3],
    alpha: f32,
) {
    let r_outer = radius + thickness;
    let min_x = ((cx - r_outer).floor() as i32).max(0);
    let max_x = ((cx + r_outer).ceil() as i32).min(w as i32 - 1);
    let min_y = ((cy - r_outer).floor() as i32).max(0);
    let max_y = ((cy + r_outer).ceil() as i32).min(h as i32 - 1);

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
            let dist_to_ring = (d - radius).abs();
            if dist_to_ring <= thickness {
                let cov = (1.0 - dist_to_ring / thickness).clamp(0.0, 1.0);
                blend_px_bgra(buf, w, x as usize, y as usize, bgr, alpha * cov);
            }
        }
    }
}

/// Rasterizes a sharp rotated white vector arrow cursor with dark outline at `(cx, cy)`.
#[allow(clippy::too_many_arguments)]
fn draw_arrow_cursor_bgra(
    buf: &mut [u8],
    w: usize,
    h: usize,
    cx: f32,
    cy: f32,
    size: f32,
    sway_rad: f32,
    opacity: f32,
) {
    let pts: [(f32, f32); 7] = [
        (0.0, 0.0),
        (0.0, 1.0),
        (0.28, 0.74),
        (0.45, 1.06),
        (0.58, 0.99),
        (0.42, 0.68),
        (0.74, 0.68),
    ];
    let cos_r = sway_rad.cos();
    let sin_r = sway_rad.sin();
    let poly: Vec<(f32, f32)> = pts
        .iter()
        .map(|(x, y)| {
            let sx = x * size;
            let sy = y * size;
            (cx + sx * cos_r - sy * sin_r, cy + sx * sin_r + sy * cos_r)
        })
        .collect();

    let (mut min_xf, mut max_xf) = (f32::MAX, f32::MIN);
    let (mut min_yf, mut max_yf) = (f32::MAX, f32::MIN);
    for &(px, py) in &poly {
        min_xf = min_xf.min(px);
        max_xf = max_xf.max(px);
        min_yf = min_yf.min(py);
        max_yf = max_yf.max(py);
    }

    let min_x = ((min_xf - 3.0).floor() as i32).max(0);
    let max_x = ((max_xf + 3.0).ceil() as i32).min(w as i32 - 1);
    let min_y = ((min_yf - 3.0).floor() as i32).max(0);
    let max_y = ((max_yf + 3.0).ceil() as i32).min(h as i32 - 1);

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let inside = point_in_poly(px, py, &poly);
            if inside {
                blend_px_bgra(buf, w, x as usize, y as usize, [255, 255, 255], opacity);
            } else if point_near_poly(px, py, &poly, 1.7) {
                blend_px_bgra(buf, w, x as usize, y as usize, [12, 12, 16], opacity);
            }
        }
    }
}

fn point_in_poly(px: f32, py: f32, poly: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        let intersects = ((yi > py) != (yj > py))
            && (px
                < (xj - xi) * (py - yi) / ((yj - yi).abs().max(1e-5) * (yj - yi).signum()) + xi);
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn point_near_poly(px: f32, py: f32, poly: &[(f32, f32)], max_dist: f32) -> bool {
    let max_sq = max_dist * max_dist;
    for i in 0..poly.len() {
        let (x1, y1) = poly[i];
        let (x2, y2) = poly[(i + 1) % poly.len()];
        let dx = x2 - x1;
        let dy = y2 - y1;
        let len_sq = dx * dx + dy * dy;
        let t = if len_sq > 1e-6 {
            (((px - x1) * dx + (py - y1) * dy) / len_sq).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let proj_x = x1 + t * dx;
        let proj_y = y1 + t * dy;
        let dist_sq = (px - proj_x).powi(2) + (py - proj_y).powi(2);
        if dist_sq <= max_sq {
            return true;
        }
    }
    false
}

#[inline]
fn blend_px_bgra(buf: &mut [u8], w: usize, x: usize, y: usize, bgr: [u8; 3], alpha: f32) {
    let off = (y * w + x) * 4;
    let inv = 1.0 - alpha;
    buf[off] = (buf[off] as f32 * inv + bgr[0] as f32 * alpha) as u8;
    buf[off + 1] = (buf[off + 1] as f32 * inv + bgr[1] as f32 * alpha) as u8;
    buf[off + 2] = (buf[off + 2] as f32 * inv + bgr[2] as f32 * alpha) as u8;
}

// ---------------------------------------------------------------------------
// Compact crisp 5x7 ASCII bitmap font for burned-in callouts & captions
// ---------------------------------------------------------------------------

fn measure_text_px(text: &str, scale: usize) -> usize {
    let count = text.chars().count();
    if count == 0 {
        0
    } else {
        count * (6 * scale) - scale
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_centered_text_bgra(
    buf: &mut [u8],
    w: usize,
    h: usize,
    center_x: i32,
    center_y: i32,
    text: &str,
    scale: usize,
    bgr: [u8; 3],
) {
    let total_w = measure_text_px(text, scale) as i32;
    let total_h = (7 * scale) as i32;
    let mut cursor_x = center_x - total_w / 2;
    let start_y = center_y - total_h / 2;

    for ch in text.chars() {
        let glyph = glyph_5x7(ch);
        for (row_idx, &bits) in glyph.iter().enumerate() {
            for col in 0..5 {
                if (bits & (1 << (4 - col))) != 0 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let px = cursor_x + (col * scale + sx) as i32;
                            let py = start_y + (row_idx * scale + sy) as i32;
                            if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                                blend_px_bgra(buf, w, px as usize, py as usize, bgr, 1.0);
                            }
                        }
                    }
                }
            }
        }
        cursor_x += (6 * scale) as i32;
    }
}

fn glyph_5x7(c: char) -> [u8; 7] {
    match c.to_ascii_uppercase() {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x0E, 0x10, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x01, 0x0E],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x04, 0x04, 0x08],
        ':' => [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        '/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        '?' => [0x0E, 0x11, 0x01, 0x06, 0x04, 0x00, 0x04],
        '&' => [0x0C, 0x12, 0x14, 0x08, 0x15, 0x12, 0x0D],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '\'' => [0x04, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00],
        '%' => [0x18, 0x19, 0x02, 0x04, 0x08, 0x13, 0x03],
        ' ' => [0x00; 7],
        _ => [0x00, 0x00, 0x0E, 0x0A, 0x0E, 0x00, 0x00],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use recora_core::CaptionCue;

    #[test]
    fn composites_frame_with_bilinear_video_and_burned_in_captions() {
        let mut state = ProjectEditorState::default();
        state.auto_caption_settings.enabled = true;
        state.auto_captions.push(CaptionCue {
            id: "c1".into(),
            start_ms: 0.0,
            end_ms: 5000.0,
            text: "HELLO RECORA".into(),
            words: None,
        });
        let cam = CameraFrameState::default();
        let mut src = vec![0u8; 32 * 32 * 4];
        for px in src.chunks_exact_mut(4) {
            px[0] = 20;
            px[1] = 230;
            px[2] = 40;
            px[3] = 255;
        }
        let mut out = Vec::new();
        composite_frame_bgra(&src, 32, 32, 320, 180, &state, &cam, None, None, 1000.0, &mut out);
        assert_eq!(out.len(), 320 * 180 * 4);
        // Center pixel is green video
        let center_off = (90 * 320 + 160) * 4;
        assert!(out[center_off + 1] > 200);
        // Top-left pixel is wallpaper gradient
        assert!(out[1] < 180);
    }
}
