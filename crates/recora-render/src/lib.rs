//! Unified `wgpu` 22 compositor for RecoRA.
//! Compiles the WGSL compositor once and renders identically to either the live `egui`
//! preview texture or an offscreen headless export frame buffer.

pub mod software;

use bytemuck::{Pod, Zeroable};
use recora_core::{ProjectEditorState, BUILT_IN_WALLPAPERS};
use recora_timeline::{CameraFrameState, CursorPose};
pub use software::{composite_frame_bgra, load_wallpaper_backdrop, BackdropImage};

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct CompositorUniforms {
    pub canvas_size: [f32; 2],
    pub _pad0: [f32; 2],
    pub video_rect: [f32; 4],
    pub crop_rect: [f32; 4],
    pub camera_zoom_focus: [f32; 4],
    pub bg_color_a: [f32; 4],
    pub bg_color_b: [f32; 4],
    pub style_params: [f32; 4],
    pub cursor_params: [f32; 4],
}

/// Computes exact normalized canvas layout and shader uniforms for any frame timestamp.
pub fn build_compositor_uniforms(
    state: &ProjectEditorState,
    camera: &CameraFrameState,
    cursor: Option<&CursorPose>,
    canvas_w: u32,
    canvas_h: u32,
    source_w: u32,
    source_h: u32,
) -> CompositorUniforms {
    let cw = canvas_w.max(1) as f32;
    let ch = canvas_h.max(1) as f32;

    let pad_l = (state.padding.left / 100.0).clamp(0.0, 0.42);
    let pad_r = (state.padding.right / 100.0).clamp(0.0, 0.42);
    let pad_t = (state.padding.top / 100.0).clamp(0.0, 0.42);
    let pad_b = (state.padding.bottom / 100.0).clamp(0.0, 0.42);

    let avail_w = (1.0 - pad_l - pad_r).max(0.1) * cw;
    let avail_h = (1.0 - pad_t - pad_b).max(0.1) * ch;

    let cropped_src_w = (source_w.max(1) as f32) * state.crop_region.width.clamp(0.05, 1.0);
    let cropped_src_h = (source_h.max(1) as f32) * state.crop_region.height.clamp(0.05, 1.0);
    let src_aspect = cropped_src_w / cropped_src_h.max(1.0);
    let avail_aspect = avail_w / avail_h.max(1.0);

    let (fit_w, fit_h) = if src_aspect > avail_aspect {
        (avail_w, avail_w / src_aspect)
    } else {
        (avail_h * src_aspect, avail_h)
    };

    let vx = (pad_l * cw + (avail_w - fit_w) * 0.5) / cw;
    let vy = (pad_t * ch + (avail_h - fit_h) * 0.5) / ch;
    let vw = fit_w / cw;
    let vh = fit_h / ch;

    let (bg_a, bg_b, angle_deg) = resolve_wallpaper_colors(&state.wallpaper);

    let cursor_params = match cursor {
        Some(c) if state.show_cursor => [c.x, c.y, c.scale, c.opacity],
        _ => [0.5, 0.5, 0.0, 0.0],
    };

    CompositorUniforms {
        canvas_size: [cw, ch],
        _pad0: [0.0, 0.0],
        video_rect: [vx, vy, vw, vh],
        crop_rect: [
            state.crop_region.x.clamp(0.0, 0.95),
            state.crop_region.y.clamp(0.0, 0.95),
            state.crop_region.width.clamp(0.05, 1.0),
            state.crop_region.height.clamp(0.05, 1.0),
        ],
        camera_zoom_focus: [
            camera.scale.max(1.0),
            camera.focus_x.clamp(0.0, 1.0),
            camera.focus_y.clamp(0.0, 1.0),
            camera.directional_blur_px,
        ],
        bg_color_a: [bg_a[0], bg_a[1], bg_a[2], 1.0],
        bg_color_b: [bg_b[0], bg_b[1], bg_b[2], 1.0],
        style_params: [
            state.border_radius.max(0.0),
            state.shadow_intensity.clamp(0.0, 1.0),
            angle_deg.to_radians(),
            camera.radial_blur_strength,
        ],
        cursor_params,
    }
}

pub fn resolve_wallpaper_colors(wallpaper_id: &str) -> ([f32; 3], [f32; 3], f32) {
    if let Some(preset) = BUILT_IN_WALLPAPERS.iter().find(|p| p.id == wallpaper_id) {
        return (
            [
                preset.color_a[0] as f32 / 255.0,
                preset.color_a[1] as f32 / 255.0,
                preset.color_a[2] as f32 / 255.0,
            ],
            [
                preset.color_b[0] as f32 / 255.0,
                preset.color_b[1] as f32 / 255.0,
                preset.color_b[2] as f32 / 255.0,
            ],
            preset.angle_deg,
        );
    }
    if let Some(hex) = wallpaper_id.strip_prefix('#') {
        if hex.len() == 6 {
            if let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&hex[0..2], 16),
                u8::from_str_radix(&hex[2..4], 16),
                u8::from_str_radix(&hex[4..6], 16),
            ) {
                let c = [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0];
                return (c, c, 135.0);
            }
        }
    }
    // Default clean obsidian dark background (#09090B)
    ([0.035, 0.035, 0.043], [0.035, 0.035, 0.043], 135.0)
}

/// Live `wgpu` rendering pipeline backing both the preview viewport and offscreen export.
pub struct GpuCompositor {
    pipeline: wgpu::RenderPipeline,
    uniform_buf: wgpu::Buffer,
    bind_group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

impl GpuCompositor {
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("recora-compositor-wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("compositor.wgsl").into()),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("recora-compositor-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("recora-compositor-layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("recora-compositor-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs_main",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs_main",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("recora-compositor-uniforms"),
            size: std::mem::size_of::<CompositorUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("recora-video-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        Self {
            pipeline,
            uniform_buf,
            bind_group_layout,
            sampler,
        }
    }

    pub fn render_frame(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        source_video_view: &wgpu::TextureView,
        uniforms: &CompositorUniforms,
    ) {
        queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(uniforms));

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("recora-compositor-bg"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(source_video_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("recora-compositor-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_valid_centered_video_rect_with_padding() {
        let state = ProjectEditorState::default();
        let cam = CameraFrameState::default();
        let u = build_compositor_uniforms(&state, &cam, None, 1920, 1080, 1920, 1080);
        assert!(u.video_rect[0] > 0.0 && u.video_rect[0] < 0.5);
        assert!(u.video_rect[2] > 0.4 && u.video_rect[2] < 1.0);
        assert!((u.camera_zoom_focus[0] - 1.0).abs() < 1e-6);
    }
}
