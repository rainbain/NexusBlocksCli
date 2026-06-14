use std::sync::Arc;
use anyhow::Result;
use ash::vk;

use crate::gfx;

pub struct FrameEncoder {
    device: Arc<gfx::Device>,
    pub cmd: vk::CommandBuffer,
    pub image_index: usize,
    pub frame: usize,
    pub extent: vk::Extent2D,
    framebuffer: vk::Framebuffer,
}

impl FrameEncoder {
    pub fn new(
        device: Arc<gfx::Device>,
        cmd: vk::CommandBuffer,
        image_index: usize,
        frame: usize,
        extent: vk::Extent2D,
        framebuffer: vk::Framebuffer,
    ) -> FrameEncoder {
        Self { device, cmd, image_index, frame, extent, framebuffer }
    }

    pub fn begin(&mut self, renderpass: &gfx::RenderPass, pipeline: &gfx::Pipeline) -> Result<()> {
        unsafe {
            let info = vk::CommandBufferBeginInfo {
                flags: vk::CommandBufferUsageFlags::empty(),
                ..Default::default()
            };

            self.device.device.begin_command_buffer(self.cmd, &info)?;

            let render_area = vk::Rect2D {
                offset: vk::Offset2D::default(),
                extent: self.extent,
            };

            let color_clear_value = vk::ClearValue {
                color: vk::ClearColorValue {
                    float32: [0.0, 0.0, 0.0, 1.0],
                },
            };

            let clear_values = &[color_clear_value];
            let info = vk::RenderPassBeginInfo {
                render_pass: renderpass.render_pass,
                framebuffer: self.framebuffer,
                render_area,
                clear_value_count: clear_values.len() as u32,
                p_clear_values: clear_values.as_ptr(),
                ..Default::default()
            };

            self.device.device.cmd_begin_render_pass(self.cmd, &info, vk::SubpassContents::INLINE);
            self.device.device.cmd_bind_pipeline(self.cmd, vk::PipelineBindPoint::GRAPHICS, pipeline.pipeline);

            Ok(())
        }
    }

    pub fn end(&mut self) -> Result<()> {
        unsafe {
            self.device.device.cmd_end_render_pass(self.cmd);
            self.device.device.end_command_buffer(self.cmd)?;
            Ok(())
        }
    }

    pub fn draw(&mut self, vertex_count: u32, instance_count: u32, first_vertex: u32, first_instance: u32) {
        unsafe {
            self.device.device.cmd_draw(self.cmd, vertex_count, instance_count, first_vertex, first_instance);
        }
    }
}