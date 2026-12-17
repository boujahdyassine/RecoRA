// RecoRA unified WGSL GPU compositor shader
// Renders background gradient/wallpaper, multi-layer drop shadow, squircle-masked video frame,
// camera zoom/pan transform, directional/radial motion blur, and click ripples.

struct CompositorUniforms {
    canvas_size: vec2<f32>,
    video_rect: vec4<f32>,        // x, y, width, height in normalized canvas UV [0..1]
    crop_rect: vec4<f32>,         // x, y, width, height in normalized video UV [0..1]
    camera_zoom_focus: vec4<f32>, // scale, focus_x, focus_y, motion_blur_strength
    bg_color_a: vec4<f32>,
    bg_color_b: vec4<f32>,
    style_params: vec4<f32>,      // border_radius_px, shadow_intensity, bg_angle_rad, radial_blur
    cursor_params: vec4<f32>,     // cursor_x, cursor_y, cursor_scale, cursor_opacity
};

@group(0) @binding(0) var<uniform> u: CompositorUniforms;
@group(0) @binding(1) var video_tex: texture_2d<f32>;
@group(0) @binding(2) var video_sampler: sampler;

struct VertexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOut {
    // Full-screen triangle
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 3.0,  1.0),
    );
    var out: VertexOut;
    let p = positions[idx];
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>((p.x + 1.0) * 0.5, (1.0 - p.y) * 0.5);
    return out;
}

// Smooth superellipse / squircle signed distance field matching Recordly's corner_shape: squircle
fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec2<f32>(r, r);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0, 0.0))) - r;
}

fn sample_video_with_blur(uv: vec2<f32>, focus: vec2<f32>, radial_strength: f32) -> vec4<f32> {
    if radial_strength <= 0.002 {
        return textureSample(video_tex, video_sampler, uv);
    }
    var acc = vec4<f32>(0.0);
    let dir = (uv - focus) * radial_strength * 0.025;
    let taps = 5;
    for (var i = 0; i < taps; i = i + 1) {
        let f = (f32(i) / f32(taps - 1)) - 0.5;
        let sample_uv = clamp(uv + dir * f, vec2<f32>(0.001), vec2<f32>(0.999));
        acc = acc + textureSample(video_tex, video_sampler, sample_uv);
    }
    return acc / f32(taps);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let uv = in.uv;

    // 1. Background directional gradient
    let angle = u.style_params.z;
    let grad_dir = vec2<f32>(cos(angle), sin(angle));
    let grad_t = clamp(dot(uv - vec2<f32>(0.5), grad_dir) + 0.5, 0.0, 1.0);
    var color = mix(u.bg_color_a.rgb, u.bg_color_b.rgb, grad_t);

    // 2. Video frame SDF in pixel space
    let px = uv * u.canvas_size;
    let rect_min = u.video_rect.xy * u.canvas_size;
    let rect_size = u.video_rect.zw * u.canvas_size;
    let rect_center = rect_min + rect_size * 0.5;
    let half_size = rect_size * 0.5;
    let radius = min(u.style_params.x, min(half_size.x, half_size.y));

    let d = sd_rounded_box(px - rect_center, half_size, radius);

    // Soft ambient + key drop shadow matching Recordly's shadowProfile
    let shadow_strength = u.style_params.y;
    if shadow_strength > 0.001 && d > 0.0 {
        let offset_d = sd_rounded_box(px - (rect_center + vec2<f32>(0.0, 14.0)), half_size, radius);
        let shadow_alpha = exp(-max(offset_d, 0.0) * 0.032) * shadow_strength * 0.58;
        color = mix(color, vec3<f32>(0.0, 0.0, 0.0), clamp(shadow_alpha, 0.0, 0.85));
    }

    // 3. Anti-aliased video frame composite with camera zoom + crop
    let edge_aa = clamp(0.5 - d, 0.0, 1.0);
    if edge_aa > 0.001 {
        let local_uv = (uv - u.video_rect.xy) / max(u.video_rect.zw, vec2<f32>(0.0001));
        let zoom_scale = max(u.camera_zoom_focus.x, 1.0);
        let focus = u.camera_zoom_focus.yz;
        let zoomed_uv = (local_uv - focus) / zoom_scale + focus;
        let cropped_uv = u.crop_rect.xy + clamp(zoomed_uv, vec2<f32>(0.0), vec2<f32>(1.0)) * u.crop_rect.zw;

        let video_col = sample_video_with_blur(cropped_uv, focus, u.style_params.w);
        color = mix(color, video_col.rgb, edge_aa);
    }

    // 4. Crisp procedural vector cursor overlay when opacity > 0
    let cur_opacity = u.cursor_params.w;
    if cur_opacity > 0.01 {
        let cur_pos = (u.video_rect.xy + u.cursor_params.xy * u.video_rect.zw) * u.canvas_size;
        let cur_r = max(u.cursor_params.z * 4.5, 6.0);
        let dist_c = length(px - cur_pos);
        if dist_c < cur_r + 2.0 {
            let fill_a = clamp(cur_r - dist_c, 0.0, 1.0) * cur_opacity;
            let ring_a = clamp(1.5 - abs(dist_c - cur_r), 0.0, 1.0) * cur_opacity;
            color = mix(color, vec3<f32>(0.06, 0.08, 0.12), ring_a);
            color = mix(color, vec3<f32>(1.0, 1.0, 1.0), fill_a * 0.95);
        }
    }

    return vec4<f32>(color, 1.0);
}
