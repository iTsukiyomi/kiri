//! Hardware-accelerated `wgpu` WGSL planar YUV420p viewer pipeline supporting accurate
//! BT.601 / BT.709 / BT.2020 colour matrices and limited (TV) vs full (PC) ranges.
//!
//! Zero `unsafe` code; registered into `egui_wgpu`'s callback resources.

use std::sync::Arc;

use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, wgpu};
use egui::PaintCallbackInfo;
use kiri_engine::{ColorMatrix, ColorRange, yuv_coefficients};

/// Planar 4:2:0 video frame uploaded directly to GPU textures.
#[derive(Debug, Clone)]
pub struct GpuYuvFrame {
    pub generation: u64,
    pub width: u32,
    pub height: u32,
    pub y: Arc<Vec<u8>>,
    pub u: Arc<Vec<u8>>,
    pub v: Arc<Vec<u8>>,
    pub color_matrix: ColorMatrix,
    pub color_range: ColorRange,
}

const YUV_WGSL: &str = r#"
struct Uniforms {
    y_params: vec4<f32>, // x=y_offset, y=y_scale, z=uv_scale, w=0.0
    rgb_r: vec4<f32>,    // x=r_cr
    rgb_g: vec4<f32>,    // x=g_cb, y=g_cr
    rgb_b: vec4<f32>,    // x=b_cb
};

@group(0) @binding(0) var y_tex: texture_2d<f32>;
@group(0) @binding(1) var u_tex: texture_2d<f32>;
@group(0) @binding(2) var v_tex: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;
@group(0) @binding(4) var<uniform> params: Uniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var out: VsOut;
    let x = f32((idx << 1u) & 2u);
    let y = f32(idx & 2u);
    out.uv = vec2<f32>(x, y);
    out.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let y_raw = textureSample(y_tex, samp, in.uv).r;
    let u_raw = textureSample(u_tex, samp, in.uv).r;
    let v_raw = textureSample(v_tex, samp, in.uv).r;

    let yy = (y_raw - params.y_params.x) * params.y_params.y;
    let u = (u_raw - (128.0 / 255.0)) * params.y_params.z;
    let v = (v_raw - (128.0 / 255.0)) * params.y_params.z;

    let r = clamp(yy + params.rgb_r.x * v, 0.0, 1.0);
    let g = clamp(yy + params.rgb_g.x * u + params.rgb_g.y * v, 0.0, 1.0);
    let b = clamp(yy + params.rgb_b.x * u, 0.0, 1.0);
    return vec4<f32>(r, g, b, 1.0);
}
"#;

/// GPU resources stored inside `egui_wgpu::CallbackResources`.
pub struct ViewerGpuResources {
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform_buffer: wgpu::Buffer,
    tex_size: (u32, u32),
    y_tex: Option<wgpu::Texture>,
    u_tex: Option<wgpu::Texture>,
    v_tex: Option<wgpu::Texture>,
    bind_group: Option<wgpu::BindGroup>,
    uploaded_generation: u64,
}

impl ViewerGpuResources {
    /// Creates the WGSL YUV->RGB render pipeline for `target_format`.
    #[must_use]
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kiri_yuv_viewer_shader"),
            source: wgpu::ShaderSource::Wgsl(YUV_WGSL.into()),
        });

        let tex_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kiri_yuv_bind_group_layout"),
            entries: &[
                tex_entry(0),
                tex_entry(1),
                tex_entry(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kiri_yuv_pipeline_layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kiri_yuv_render_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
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
            multiview_mask: None,
            cache: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("kiri_yuv_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kiri_yuv_uniforms"),
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            pipeline,
            bind_group_layout,
            sampler,
            uniform_buffer,
            tex_size: (0, 0),
            y_tex: None,
            u_tex: None,
            v_tex: None,
            bind_group: None,
            uploaded_generation: 0,
        }
    }

    fn ensure_textures(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if self.tex_size == (width, height) && self.bind_group.is_some() {
            return;
        }
        let make_plane = |label: &str, w: u32, h: u32| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: w.max(1),
                    height: h.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let cw = (width / 2).max(1);
        let ch = (height / 2).max(1);
        let y_tex = make_plane("kiri_y_plane", width, height);
        let u_tex = make_plane("kiri_u_plane", cw, ch);
        let v_tex = make_plane("kiri_v_plane", cw, ch);
        let y_view = y_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let u_view = u_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let v_view = v_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kiri_yuv_bind_group"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&y_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&u_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&v_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: self.uniform_buffer.as_entire_binding(),
                },
            ],
        });

        self.y_tex = Some(y_tex);
        self.u_tex = Some(u_tex);
        self.v_tex = Some(v_tex);
        self.bind_group = Some(bind_group);
        self.tex_size = (width, height);
        self.uploaded_generation = 0;
    }

    fn upload_frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &GpuYuvFrame) {
        self.ensure_textures(device, frame.width, frame.height);
        if self.uploaded_generation == frame.generation {
            return;
        }
        let cw = (frame.width / 2).max(1);
        let ch = (frame.height / 2).max(1);
        let write_plane = |tex: &wgpu::Texture, data: &[u8], w: u32, h: u32| {
            let expected = (w as usize).saturating_mul(h as usize);
            if data.len() < expected {
                return;
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &data[..expected],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
        };

        if let (Some(y_tex), Some(u_tex), Some(v_tex)) = (&self.y_tex, &self.u_tex, &self.v_tex) {
            write_plane(y_tex, &frame.y, frame.width, frame.height);
            write_plane(u_tex, &frame.u, cw, ch);
            write_plane(v_tex, &frame.v, cw, ch);
        }

        let coeffs = yuv_coefficients(frame.color_matrix, frame.color_range);
        let floats: [f32; 16] = [
            coeffs.y_offset,
            coeffs.y_scale,
            coeffs.uv_scale,
            0.0,
            coeffs.r_cr,
            0.0,
            0.0,
            0.0,
            coeffs.g_cb,
            coeffs.g_cr,
            0.0,
            0.0,
            coeffs.b_cb,
            0.0,
            0.0,
            0.0,
        ];
        let mut bytes = [0_u8; 64];
        for (i, f) in floats.iter().enumerate() {
            let slice = f.to_le_bytes();
            bytes[i * 4..(i + 1) * 4].copy_from_slice(&slice);
        }
        queue.write_buffer(&self.uniform_buffer, 0, &bytes);
        self.uploaded_generation = frame.generation;
    }
}

/// Registers [`ViewerGpuResources`] inside `render_state` once on startup.
pub fn init_viewer_gpu(render_state: &egui_wgpu::RenderState) {
    let resources = ViewerGpuResources::new(&render_state.device, render_state.target_format);
    let mut renderer = render_state.renderer.write();
    renderer.callback_resources.insert(resources);
}

/// `egui_wgpu` paint callback rendering a planar YUV420p frame inside the viewer rect.
pub struct YuvViewerCallback {
    pub frame: GpuYuvFrame,
}

impl CallbackTrait for YuvViewerCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(res) = callback_resources.get_mut::<ViewerGpuResources>() {
            res.upload_frame(device, queue, &self.frame);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &CallbackResources,
    ) {
        if let Some(res) = callback_resources.get::<ViewerGpuResources>()
            && let Some(bg) = &res.bind_group
        {
            render_pass.set_pipeline(&res.pipeline);
            render_pass.set_bind_group(0, bg, &[]);
            render_pass.draw(0..3, 0..1);
        }
    }
}

/// Creates an `egui::PaintCallback` drawing `frame` inside `rect`.
#[must_use]
pub fn yuv_paint_callback(rect: egui::Rect, frame: GpuYuvFrame) -> egui::PaintCallback {
    egui_wgpu::Callback::new_paint_callback(rect, YuvViewerCallback { frame })
}
