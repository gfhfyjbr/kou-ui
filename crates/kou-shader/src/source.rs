//! [`GlslSource`] — a GLSL fragment shader behaving as a video source.
//!
//! The render path per frame:
//!
//! 1. update the Shadertoy uniform block (`iTime`, `iFrame`, …),
//! 2. draw one fullscreen triangle with the user's fragment shader into
//!    an offscreen `Rgba8Unorm` texture,
//! 3. copy the texture into a mappable buffer (rows padded to wgpu's
//!    256-byte alignment),
//! 4. block on the map, strip the row padding and return the pixels as a
//!    [`kou_video::Frame`].
//!
//! At terminal-friendly resolutions (≤ ~512×288) the whole round trip is
//! well under a millisecond on any integrated GPU, so the synchronous
//! readback never threatens the frame budget.

use std::borrow::Cow;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use kou_video::{Frame, VideoSource};

use crate::error::ShaderError;
use crate::gpu::GpuContext;

/// The uniform block every shader sees, in GLSL form.
///
/// Shadertoy-dialect sources get it injected automatically; raw sources
/// that want the uniforms paste this snippet verbatim. Layout is std140,
/// 48 bytes, matching the private `Uniforms` struct on the Rust side.
pub const SHADERTOY_UNIFORMS_GLSL: &str = r#"layout(set = 0, binding = 0) uniform KouShadertoyUniforms {
    vec3 iResolution;
    float iTime;
    vec4 iMouse;
    float iTimeDelta;
    int iFrame;
    float iFrameRate;
    float _kou_pad0;
};
"#;

/// Fullscreen-triangle vertex stage shared by every pipeline.
const FULLSCREEN_TRIANGLE_VS: &str = r#"#version 450
void main() {
    vec2 pos = vec2(float((gl_VertexIndex << 1) & 2), float(gl_VertexIndex & 2));
    gl_Position = vec4(pos * 2.0 - 1.0, 0.0, 1.0);
}
"#;

/// Upper bound (seconds) on the wall-clock delta folded into `iTime`
/// per frame. Stalls longer than this — playback paused, debugger
/// attached, terminal frozen — advance the clock by only this much, so
/// `iTime` effectively freezes across pauses and the shader never sees
/// a huge `iTimeDelta`. This matches Shadertoy's pause semantics.
const MAX_FRAME_DELTA: f32 = 0.25;

/// CPU mirror of [`SHADERTOY_UNIFORMS_GLSL`] (std140: vec3 pads to 16,
/// trailing scalars keep the struct at 48 bytes).
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    resolution: [f32; 3],
    time: f32,
    mouse: [f32; 4],
    time_delta: f32,
    frame: i32,
    frame_rate: f32,
    _pad0: f32,
}

/// Cloneable handle for feeding `iMouse` from app code (e.g. terminal
/// pointer events). Coordinates are in shader pixels, Shadertoy layout:
/// `xy` = current position while dragging, `zw` = position of the last
/// click.
#[derive(Clone, Debug, Default)]
pub struct MouseHandle(Rc<Cell<[f32; 4]>>);

impl MouseHandle {
    /// Replace the full `iMouse` vector.
    pub fn set(&self, mouse: [f32; 4]) {
        self.0.set(mouse);
    }

    /// Update only the live cursor position (`iMouse.xy`).
    pub fn set_position(&self, x: f32, y: f32) {
        let mut m = self.0.get();
        m[0] = x;
        m[1] = y;
        self.0.set(m);
    }

    fn get(&self) -> [f32; 4] {
        self.0.get()
    }
}

/// A compiled GLSL fragment shader exposed as a [`VideoSource`].
///
/// Construct with [`new`](Self::new) (dialect auto-detection),
/// [`shadertoy`](Self::shadertoy) or [`raw_fragment`](Self::raw_fragment),
/// wrap in [`kou_video::use_video`] / [`crate::use_glsl`], and hand to
/// [`kou_video::ascii_video`]. `iTime` accumulates the wall-clock time
/// between frame pulls (each delta clamped to 250 ms), so playback
/// speed is real-time while frames are flowing but a pause freezes the
/// clock — matching Shadertoy; [`reset`](VideoSource::reset) rewinds it
/// to zero.
pub struct GlslSource {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    target: wgpu::Texture,
    readback: wgpu::Buffer,
    width: u32,
    height: u32,
    padded_bytes_per_row: u32,
    fps: f32,
    mouse: MouseHandle,
    /// Accumulated `iTime`, fed by clamped per-frame deltas — see
    /// [`MAX_FRAME_DELTA`].
    time: f32,
    last_frame_at: Option<Instant>,
    frame_index: i32,
}

impl std::fmt::Debug for GlslSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GlslSource")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("fps", &self.fps)
            .field("frame_index", &self.frame_index)
            .finish_non_exhaustive()
    }
}

impl GlslSource {
    /// Compile `source`, auto-detecting the dialect: a `mainImage`
    /// mention means Shadertoy-style (the source gets wrapped); failing
    /// that, a `void main(` definition means raw Vulkan-GLSL. Shadertoy
    /// is probed first so commented-out `void main(` leftovers in a
    /// ported shader don't route it to [`raw_fragment`](Self::raw_fragment).
    /// Call [`shadertoy`](Self::shadertoy) / [`raw_fragment`](Self::raw_fragment)
    /// directly to override the detection.
    pub fn new(source: &str, width: u32, height: u32) -> Result<Self, ShaderError> {
        if !source.contains("mainImage")
            && (source.contains("void main(") || source.contains("void main ("))
        {
            Self::raw_fragment(source, width, height)
        } else {
            Self::shadertoy(source, width, height)
        }
    }

    /// Compile a Shadertoy-style source — anything defining
    /// `void mainImage(out vec4 fragColor, in vec2 fragCoord)`.
    pub fn shadertoy(source: &str, width: u32, height: u32) -> Result<Self, ShaderError> {
        let wrapped = format!(
            "#version 450\n\
             layout(location = 0) out vec4 _kou_frag_color;\n\
             {SHADERTOY_UNIFORMS_GLSL}\n\
             {source}\n\
             void main() {{\n\
             \x20   vec2 _kou_frag_coord = vec2(gl_FragCoord.x, iResolution.y - gl_FragCoord.y);\n\
             \x20   vec4 _kou_color = vec4(0.0, 0.0, 0.0, 1.0);\n\
             \x20   mainImage(_kou_color, _kou_frag_coord);\n\
             \x20   _kou_frag_color = vec4(_kou_color.rgb, 1.0);\n\
             }}\n"
        );
        Self::build(&wrapped, width, height)
    }

    /// Compile a complete Vulkan-flavoured GLSL fragment shader (entry
    /// point `main`, explicit `layout(location = 0) out vec4`). Include
    /// [`SHADERTOY_UNIFORMS_GLSL`] in the source to read the uniforms.
    pub fn raw_fragment(source: &str, width: u32, height: u32) -> Result<Self, ShaderError> {
        Self::build(source, width, height)
    }

    /// Frame-rate hint carried on every produced [`Frame`] as `delay_ms`
    /// — the cadence the player uses with [`kou_video::Fps::Native`].
    /// Defaults to 30.
    pub fn with_fps(mut self, fps: f32) -> Self {
        self.fps = fps.clamp(0.1, 240.0);
        self
    }

    /// Handle for feeding the `iMouse` uniform — clone it before the
    /// source is consumed by [`kou_video::video_handle`] / `use_video`.
    pub fn mouse_handle(&self) -> MouseHandle {
        self.mouse.clone()
    }

    fn build(fragment_glsl: &str, width: u32, height: u32) -> Result<Self, ShaderError> {
        let width = width.max(1);
        let height = height.max(1);
        let gpu = GpuContext::get()?;
        let device = gpu.device.clone();
        let queue = gpu.queue.clone();

        // Validation errors (bad GLSL above all) surface through error
        // scopes — without one, wgpu's uncaptured-error handler panics
        // with no way to report the diagnostic to the caller.
        device.push_error_scope(wgpu::ErrorFilter::Validation);

        let vs = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kou-shader fullscreen vs"),
            source: wgpu::ShaderSource::Glsl {
                shader: Cow::Borrowed(FULLSCREEN_TRIANGLE_VS),
                stage: wgpu::naga::ShaderStage::Vertex,
                defines: Default::default(),
            },
        });
        let fs = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kou-shader user fragment"),
            source: wgpu::ShaderSource::Glsl {
                shader: Cow::Borrowed(fragment_glsl),
                stage: wgpu::naga::ShaderStage::Fragment,
                defines: Default::default(),
            },
        });

        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kou-shader uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kou-shader bind group layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kou-shader bind group"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kou-shader pipeline layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kou-shader pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &vs,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &fs,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    // Plain (non-sRGB) so readback bytes are exactly the
                    // shader's output × 255, matching Shadertoy.
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        if let Some(err) = pollster::block_on(device.pop_error_scope()) {
            return Err(ShaderError::Compile(err.to_string()));
        }

        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kou-shader target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });

        let unpadded_bytes_per_row = width * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kou-shader readback"),
            size: u64::from(padded_bytes_per_row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        Ok(Self {
            device,
            queue,
            pipeline,
            uniforms,
            bind_group,
            target,
            readback,
            width,
            height,
            padded_bytes_per_row,
            fps: 30.0,
            mouse: MouseHandle::default(),
            time: 0.0,
            last_frame_at: None,
            frame_index: 0,
        })
    }

    fn render(&mut self, time: f32, time_delta: f32) -> Result<Vec<u8>, ShaderError> {
        let uniforms = Uniforms {
            resolution: [self.width as f32, self.height as f32, 1.0],
            time,
            mouse: self.mouse.get(),
            time_delta,
            frame: self.frame_index,
            frame_rate: self.fps,
            _pad0: 0.0,
        };
        self.queue
            .write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));

        let view = self
            .target
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("kou-shader frame"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("kou-shader pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_bytes_per_row),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));

        let slice = self.readback.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        let mapped = self
            .device
            .poll(wgpu::PollType::Wait)
            .map_err(|err| ShaderError::Readback(err.to_string()))
            .and_then(|_| {
                rx.recv()
                    .map_err(|err| ShaderError::Readback(err.to_string()))?
                    .map_err(|err| ShaderError::Readback(err.to_string()))
            });
        if let Err(err) = mapped {
            // Bail out through `unmap`: it cancels a still-pending
            // mapping, so the next frame's `copy_texture_to_buffer`
            // doesn't hit a mapped buffer — a validation error that
            // panics via the uncaptured-error handler. If the mapping
            // already failed and the buffer is back to idle, the unmap
            // itself raises a benign `NotMapped` validation error, so
            // capture it in an error scope and drop it.
            self.device.push_error_scope(wgpu::ErrorFilter::Validation);
            self.readback.unmap();
            let _ = pollster::block_on(self.device.pop_error_scope());
            return Err(err);
        }

        let mut rgba = Vec::with_capacity((self.width * self.height * 4) as usize);
        {
            let data = slice.get_mapped_range();
            let row_bytes = (self.width * 4) as usize;
            for row in data.chunks_exact(self.padded_bytes_per_row as usize) {
                rgba.extend_from_slice(&row[..row_bytes]);
            }
        }
        self.readback.unmap();
        Ok(rgba)
    }
}

impl VideoSource for GlslSource {
    fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn next_frame(&mut self) -> Option<Frame> {
        let now = Instant::now();
        // `iTime` accumulates clamped wall-clock deltas instead of
        // reading `now - started`: a pause freezes the clock, and
        // resuming can't jump `iTime` forward or feed the shader a huge
        // `iTimeDelta` — Shadertoy semantics.
        let time_delta = self
            .last_frame_at
            .map(|last| {
                let delta = now.duration_since(last).as_secs_f32().min(MAX_FRAME_DELTA);
                self.time += delta;
                delta
            })
            .unwrap_or(1.0 / self.fps)
            .max(f32::EPSILON);
        self.last_frame_at = Some(now);

        // A GPU fault mid-playback (device lost, driver reset) ends the
        // stream; with `looping(true)` the player calls `reset` and the
        // source retries on the same device — the process-wide
        // `GpuContext` is created once, so there is no device recovery.
        let rgba = self.render(self.time, time_delta).ok()?;
        self.frame_index = self.frame_index.wrapping_add(1);

        Some(Frame {
            width: self.width,
            height: self.height,
            rgba,
            delay_ms: (1000.0 / self.fps).round().max(1.0) as u32,
        })
    }

    fn reset(&mut self) {
        self.time = 0.0;
        self.last_frame_at = None;
        self.frame_index = 0;
    }
}
