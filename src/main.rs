#![allow(dead_code)]

mod gfx;
mod app;

use std::sync::Arc;

use glam::{Vec2, Vec3};
use log::{LevelFilter, info};
use winit::{application::ApplicationHandler, event::WindowEvent, event_loop::{ActiveEventLoop, EventLoop}};
use winit::window::{Window, WindowId};
use anyhow::{anyhow, Result};
use ash::vk;

use crate::{app::settings::AppSettings, gfx::{Frames, allocator}};

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pos: Vec2,
    color: Vec3,
}

impl Vertex {
    const fn new(pos: Vec2, color: Vec3) -> Self {
        Self { pos, color }
    }

    fn binding_description() -> vk::VertexInputBindingDescription {
        vk::VertexInputBindingDescription {
            binding: 0,
            stride: size_of::<Vertex>() as u32,
            input_rate: vk::VertexInputRate::VERTEX,
        }
    }

    fn attribute_descriptions() -> [vk::VertexInputAttributeDescription; 2] {
        let pos = vk::VertexInputAttributeDescription {
            binding: 0,
            location: 0,
            format: vk::Format::R32G32_SFLOAT,
            offset: 0,
        };

        let color = vk::VertexInputAttributeDescription {
            binding: 0,
            location: 1,
            format: vk::Format::R32G32B32_SFLOAT,
            offset: size_of::<Vec2>() as u32,
        };

        [pos, color]
    }
}

static VERTICES: [Vertex; 3] = [
    Vertex::new(Vec2::new(0.0, -0.5), Vec3::new(1.0, 0.0, 0.0)),
    Vertex::new(Vec2::new(0.5, 0.5), Vec3::new(0.0, 1.0, 0.0)),
    Vertex::new(Vec2::new(-0.5, 0.5), Vec3::new(0.0, 0.0, 1.0)),
];

fn get_memory_type_index(
    device: &gfx::Device,
    properties: vk::MemoryPropertyFlags,
    requirements: vk::MemoryRequirements,
) -> Result<u32> {
    unsafe {
        let memory = device.instance.get_physical_device_memory_properties(device.physical_device);

        (0..memory.memory_type_count)
            .find(|i| {
                let suitable = (requirements.memory_type_bits & (1 << i)) != 0;
                let memory_type = memory.memory_types[*i as usize];
                suitable && memory_type.property_flags.contains(properties)
            })
            .ok_or_else(|| anyhow!("Failed to find suitable memory type."))
    }
}

struct AppData {
    // Order of these MATTERS
    // Its to free them in the correct order
    frames: gfx::Frames,
    pipeline: gfx::Pipeline,
    renderpass: gfx::RenderPass,
    swapchain: gfx::Swapchain,
    allocator: Arc<gfx::Allocator>,
    device: Arc<gfx::Device>,

    vertex_buffer: allocator::GpuBuffer
}

impl AppData {
    fn new(window: &Window, settings: &AppSettings) -> Result<Self> {
        let device = Arc::new(gfx::Device::new(settings, window)?);
        let allocator = Arc::new(gfx::Allocator::new(Arc::clone(&device))?);
        let swapchain = gfx::Swapchain::new(window, Arc::clone(&device))?;
        let renderpass = gfx::RenderPass::new(Arc::clone(&device), &swapchain)?;

        let vertex_buffer = allocator.upload_buffer(
            Arc::clone(&allocator),
            bytemuck::cast_slice(&VERTICES),
        vk::BufferUsageFlags::VERTEX_BUFFER)?;

        let binding_descriptions = &[Vertex::binding_description()];
        let attribute_descriptions = Vertex::attribute_descriptions();
        let vertex_shader = shader!("shader.vert");
        let fragment_shader = shader!("shader.frag");
        let pipeline = gfx::Pipeline::new(
            Arc::clone(&device),
            "main".to_string(),
            vertex_shader,
            fragment_shader,
            binding_descriptions,
            &attribute_descriptions,
            &swapchain,
            &renderpass,

        )?;

        let frames = Frames::new(Arc::clone(&device), &swapchain, &renderpass, settings.max_frames_in_flight)?;

        Ok(Self {
            frames,
            pipeline,
            renderpass,
            swapchain,
            allocator,
            device,
            vertex_buffer,
        })
    }

    fn render(&mut self) -> Result<()> {
        let mut frame = self.frames.get_frame(&self.swapchain)?;

        frame.begin(&self.renderpass, &self.pipeline)?;

        unsafe {
            self.device.device.cmd_bind_vertex_buffers(frame.cmd, 0, &[self.vertex_buffer.buffer], &[0]);
        }

        frame.draw(VERTICES.len() as u32, 1, 0, 0);

        frame.end()?;

        self.frames.show_frame(&self.swapchain, &frame)?;

        Ok(())
    }

    fn destroy(&mut self) {
    }
}

#[derive(Default)]
struct App {
    settings: Option<AppSettings>,
    data: Option<AppData>,
    window: Option<Window>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let settings = AppSettings::new();

        let window = event_loop.create_window(
            Window::default_attributes()
                .with_title("NexusBlocksCli")
                .with_inner_size(winit::dpi::LogicalSize::new(settings.window_size.x, settings.window_size.y))
        ).unwrap();

        let data = AppData::new(&window, &settings).unwrap();

        self.window = Some(window);
        self.settings = Some(settings);
        self.data = Some(data);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                info!("Closing...");
                if let Some(data) = self.data.as_mut() {
                    data.destroy();
                }
                event_loop.exit();
            },
            WindowEvent::RedrawRequested => {
                if let Some(data) = self.data.as_mut() {
                    data.render().unwrap();
                }
                self.window.as_ref().unwrap().request_redraw();
            },
            _ => ()
        }
    }
}

fn main() {
    pretty_env_logger::formatted_builder()
        .filter_level(LevelFilter::Info)
        .init();

    let event_loop = EventLoop::new().unwrap();
    let mut app = App::default();
    event_loop.run_app(&mut app).unwrap();

    info!("Main Exit");
}