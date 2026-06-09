//! Process-wide GPU context.
//!
//! One `wgpu` instance/device/queue pair serves every [`GlslSource`]
//! (crate::GlslSource) in the process — creating a device per shader view
//! would burn ~100 ms and a few dozen MB each. Initialisation happens on
//! first use and the result (including failure) is cached.

use std::sync::OnceLock;

use crate::error::ShaderError;

/// Shared device + queue. `wgpu` handles are internally reference-counted,
/// so cloning out of the static is cheap.
#[derive(Debug)]
pub(crate) struct GpuContext {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl GpuContext {
    /// Get (or lazily create) the process-wide context.
    pub fn get() -> Result<&'static GpuContext, ShaderError> {
        static CONTEXT: OnceLock<Result<GpuContext, ShaderError>> = OnceLock::new();
        CONTEXT.get_or_init(GpuContext::init).as_ref().map_err(Clone::clone)
    }

    fn init() -> Result<GpuContext, ShaderError> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            // Terminal shaders are tiny; the low-power iGPU is plenty and
            // keeps laptop fans quiet.
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            compatible_surface: None,
        }))
        .map_err(|err| ShaderError::NoAdapter(err.to_string()))?;

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("kou-shader"),
            ..Default::default()
        }))
        .map_err(|err| ShaderError::Device(err.to_string()))?;

        Ok(GpuContext { device, queue })
    }
}
