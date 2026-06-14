use std::sync::Arc;
use anyhow::Result;
use ash::vk;

use crate::gfx::{self, FrameEncoder};

pub struct Frames {
    device: Arc<gfx::Device>,
    framebuffers: Vec<vk::Framebuffer>,
    command_pool: vk::CommandPool,
    command_buffers: Vec<vk::CommandBuffer>,
    image_available_semaphores: Vec<vk::Semaphore>,
    render_finished_semaphores: Vec<vk::Semaphore>,
    frame: usize,
    in_flight_fences: Vec<vk::Fence>,
    image_in_flight: Vec<vk::Fence>,
    max_frames_in_flight: usize,
}

impl Frames {
    pub fn new(
        device: Arc<gfx::Device>,
        swapchain: &gfx::Swapchain,
        renderpass: &gfx::RenderPass,
        max_frames_in_flight: usize,
    ) -> Result<Self> {
        unsafe {
            let framebuffers = Self::create_framebuffer(&device.device, &swapchain.swapchain_image_views, renderpass.render_pass, swapchain.extent)?;
            let command_pool = Self::create_command_pool(&device.device, &device.queue_indices)?;
            let command_buffers = Self::create_command_buffer(&device.device, command_pool, framebuffers.len() as u32)?;

            let semaphore_info = vk::SemaphoreCreateInfo::default();
            let fence_info = vk::FenceCreateInfo {
                flags: vk::FenceCreateFlags::SIGNALED,
                ..Default::default()
            };

            let mut image_available_semaphores = vec![];
            let mut render_finished_semaphores = vec![];
            let mut in_flight_fences = vec![];

            for _ in 0..max_frames_in_flight {
                image_available_semaphores.push(device.device.create_semaphore(&semaphore_info, None)?);
                render_finished_semaphores.push(device.device.create_semaphore(&semaphore_info, None)?);
                in_flight_fences.push(device.device.create_fence(&fence_info, None)?);
            }

            let image_in_flight = swapchain.swapchain_images.iter().map(|_| vk::Fence::null()).collect();

            Ok(Self {
                device,
                framebuffers,
                command_pool,
                command_buffers,
                image_available_semaphores,
                render_finished_semaphores,
                frame: 0,
                in_flight_fences,
                image_in_flight,
                max_frames_in_flight,
            })
        }
    }

    unsafe fn create_framebuffer(
        device: &ash::Device,
        swapchain_image_views: &[vk::ImageView],
        render_pass: vk::RenderPass,
        swapchain_extent: vk::Extent2D,
    ) -> Result<Vec<vk::Framebuffer>> {
        let framebuffers = swapchain_image_views.iter().map(|i| {
            let attachments = &[*i];
            let create_info = vk::FramebufferCreateInfo {
                render_pass,
                attachment_count: attachments.len() as u32,
                p_attachments: attachments.as_ptr(),
                width: swapchain_extent.width,
                height: swapchain_extent.height,
                layers: 1,
                ..Default::default()
            };
            unsafe { device.create_framebuffer(&create_info, None) }
        }).collect::<Result<Vec<_>, _>>()?;

        Ok(framebuffers)
    }

    unsafe fn create_command_pool(
        device: &ash::Device,
        indices: &gfx::device::QueueFamilyIndices,
    ) -> Result<vk::CommandPool> {
        let info = vk::CommandPoolCreateInfo {
            flags: vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER,
            queue_family_index: indices.graphics,
            ..Default::default()
        };

        Ok(unsafe { device.create_command_pool(&info, None)? })
    }

    unsafe fn create_command_buffer(
        device: &ash::Device,
        command_pool: vk::CommandPool,
        count: u32,
    ) -> Result<Vec<vk::CommandBuffer>> {
        let allocate_info = vk::CommandBufferAllocateInfo {
            command_pool,
            level: vk::CommandBufferLevel::PRIMARY,
            command_buffer_count: count,
            ..Default::default()
        };

        Ok(unsafe { device.allocate_command_buffers(&allocate_info)? })
    }

    pub fn get_frame(&mut self, swapchain: &gfx::Swapchain) -> Result<FrameEncoder> {
        unsafe {
            self.device.device.wait_for_fences(&[self.in_flight_fences[self.frame]], true, u64::MAX)?;

            // acquire_next_image moves to the swapchain loader
            let image_index = swapchain.swapchain_loader.acquire_next_image(
                swapchain.swapchain,
                u64::MAX,
                self.image_available_semaphores[self.frame],
                vk::Fence::null(),
            )?.0 as usize;

            if self.image_in_flight[image_index] != vk::Fence::null() {
                self.device.device.wait_for_fences(&[self.image_in_flight[image_index]], true, u64::MAX)?;
            }

            self.image_in_flight[image_index] = self.in_flight_fences[self.frame];
            self.device.device.reset_fences(&[self.in_flight_fences[self.frame]])?;
            self.device.device.reset_command_buffer(self.command_buffers[image_index], vk::CommandBufferResetFlags::empty())?;

            Ok(FrameEncoder::new(
                Arc::clone(&self.device),
                self.command_buffers[image_index],
                image_index,
                self.frame,
                swapchain.extent,
                self.framebuffers[image_index],
            ))
        }
    }

    pub fn show_frame(&mut self, swapchain: &gfx::Swapchain, encoder: &FrameEncoder) -> Result<()> {
        unsafe {
            let wait_semaphores = &[self.image_available_semaphores[encoder.frame]];
            let wait_stages = &[vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT];
            let command_buffers = &[self.command_buffers[encoder.image_index]];
            let signal_semaphores = &[self.render_finished_semaphores[self.frame]];

            let submit_info = vk::SubmitInfo {
                wait_semaphore_count: wait_semaphores.len() as u32,
                p_wait_semaphores: wait_semaphores.as_ptr(),
                p_wait_dst_stage_mask: wait_stages.as_ptr(),
                command_buffer_count: command_buffers.len() as u32,
                p_command_buffers: command_buffers.as_ptr(),
                signal_semaphore_count: signal_semaphores.len() as u32,
                p_signal_semaphores: signal_semaphores.as_ptr(),
                ..Default::default()
            };

            self.device.device.queue_submit(self.device.graphics_queue, &[submit_info], self.in_flight_fences[self.frame])?;

            let swapchains = &[swapchain.swapchain];
            let image_indices = &[encoder.image_index as u32];
            let present_info = vk::PresentInfoKHR {
                wait_semaphore_count: signal_semaphores.len() as u32,
                p_wait_semaphores: signal_semaphores.as_ptr(),
                swapchain_count: swapchains.len() as u32,
                p_swapchains: swapchains.as_ptr(),
                p_image_indices: image_indices.as_ptr(),
                ..Default::default()
            };

            // queue_present moves to the swapchain loader
            swapchain.swapchain_loader.queue_present(self.device.present_queue, &present_info)?;
            self.device.device.queue_wait_idle(self.device.present_queue)?;

            self.frame = (self.frame + 1) % self.max_frames_in_flight;
        }
        Ok(())
    }
}

impl Drop for Frames {
    fn drop(&mut self) {
        unsafe {
            self.device.device.device_wait_idle().unwrap();

            self.render_finished_semaphores.iter().for_each(|s| self.device.device.destroy_semaphore(*s, None));
            self.image_available_semaphores.iter().for_each(|s| self.device.device.destroy_semaphore(*s, None));
            self.in_flight_fences.iter().for_each(|f| self.device.device.destroy_fence(*f, None));

            self.device.device.destroy_command_pool(self.command_pool, None);
            self.framebuffers.iter().for_each(|f| self.device.device.destroy_framebuffer(*f, None));
        }
    }
}