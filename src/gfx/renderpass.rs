use std::sync::Arc;

use anyhow::{Result};
use ash::vk;
use std::default::Default;

use crate::gfx;

pub struct RenderPass {
    device: Arc<gfx::Device>,
    pub render_pass: vk::RenderPass
}

impl RenderPass {
    pub fn new(
        device: Arc<gfx::Device>,
        swapchain: &gfx::Swapchain
    ) -> Result<Self> {
        unsafe {
            let color_attachment = vk::AttachmentDescription {
                format: swapchain.surface_format,
                samples: vk::SampleCountFlags::TYPE_1,
                load_op: vk::AttachmentLoadOp::CLEAR,
                store_op: vk::AttachmentStoreOp::STORE,
                stencil_load_op: vk::AttachmentLoadOp::DONT_CARE,
                stencil_store_op: vk::AttachmentStoreOp::DONT_CARE,
                initial_layout: vk::ImageLayout::UNDEFINED,
                final_layout: vk::ImageLayout::PRESENT_SRC_KHR,
                ..Default::default()
            };

            let dependency = vk::SubpassDependency {
                src_subpass: vk::SUBPASS_EXTERNAL,
                dst_subpass: 0,
                src_stage_mask: vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                src_access_mask: vk::AccessFlags::empty(),
                dst_stage_mask: vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                dst_access_mask: vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
                ..Default::default()
            };

            let color_attachment_ref = vk::AttachmentReference {
                attachment: 0,
                layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
            };

            let color_attachments = &[color_attachment_ref];

            let subpass = vk::SubpassDescription {
                pipeline_bind_point: vk::PipelineBindPoint::GRAPHICS,
                p_color_attachments: color_attachments.as_ptr(),
                color_attachment_count: color_attachments.len() as u32,
                ..Default::default()
            };

            let attachments = &[color_attachment];
            let subpasses = &[subpass];
            let dependencies = &[dependency];

            let info = vk::RenderPassCreateInfo {
                p_attachments: attachments.as_ptr(),
                attachment_count: attachments.len() as u32,
                p_subpasses: subpasses.as_ptr(),
                subpass_count: subpasses.len() as u32,
                p_dependencies: dependencies.as_ptr(),
                dependency_count: dependencies.len() as u32,
                ..Default::default()
            };

            let render_pass = device.device.create_render_pass(&info, None)?;

            Ok(Self {
                device: device,
                render_pass: render_pass
            })
        }
    }
}

impl Drop for RenderPass {
    fn drop(&mut self) {
        unsafe {
            self.device.device.destroy_render_pass(self.render_pass, None);
        }
    }
}