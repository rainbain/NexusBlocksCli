use std::sync::Arc;

use anyhow::Result;
use ash::vk;
use vk_mem::{self, Alloc, AllocationCreateFlags};
use std::default::Default;

use crate::gfx;

pub struct GpuBuffer {
    pub buffer:  vk::Buffer,
    allocation: vk_mem::Allocation,
    allocator: Arc<Allocator>
}

impl Drop for GpuBuffer {
    fn drop(&mut self) {
        unsafe {
            self.allocator.allocator.destroy_buffer(self.buffer, &mut self.allocation);
        }
    }
}

pub struct Allocator {
    allocator: vk_mem::Allocator,
    device: Arc<gfx::Device>
}

impl Allocator {
    pub fn new(
        device: Arc<gfx::Device>
    ) -> Result<Self> {
        let create_info = vk_mem::AllocatorCreateInfo::new(
            &device.instance,
            &device.device,
            device.physical_device
        );

        let allocator = unsafe {
            vk_mem::Allocator::new(create_info)?
        };

        Ok(Self {
            device: device,
            allocator: allocator
        })
    }

    pub fn upload_buffer(
        &self,
        self_arc: Arc<Allocator>,  // caller passes their Arc handle
        data: &[u8],
        usage: vk::BufferUsageFlags
    ) -> Result<GpuBuffer> {
        // Setup a staging buffer
        let staging_info = vk_mem::AllocationCreateInfo {
            usage: vk_mem::MemoryUsage::AutoPreferHost,
            flags: AllocationCreateFlags::MAPPED | AllocationCreateFlags::HOST_ACCESS_SEQUENTIAL_WRITE,
            ..Default::default()
        };

        let (staging_buf, mut staging_alloc) = unsafe {
            self.allocator.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(data.len() as u64)
                    .usage(vk::BufferUsageFlags::TRANSFER_SRC),
                    &staging_info)?
        };

        let staging_alloc_info = self.allocator.get_allocation_info(&staging_alloc);

        unsafe {
            std::ptr::copy_nonoverlapping(data.as_ptr(), staging_alloc_info.mapped_data as *mut u8, data.len());
        }

        // gpu local, in VRAM
        let gpu_info = vk_mem::AllocationCreateInfo {
            usage: vk_mem::MemoryUsage::AutoPreferDevice,
            ..Default::default()
        };

        let (gpu_buf, gpu_alloc) = unsafe {
            self.allocator.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(data.len() as u64)
                    .usage(vk::BufferUsageFlags::TRANSFER_DST | usage),
                &gpu_info
            )?
        };

        self.device.with_transfer_cmd(|cmd| unsafe {
            let region = vk::BufferCopy::default()
                .size(data.len() as u64);

            self.device.device.cmd_copy_buffer(cmd, staging_buf, gpu_buf, &[region]);
                
        })?;

        // destroy staging buffer after transfer completes
        unsafe { self.allocator.destroy_buffer(staging_buf, &mut staging_alloc) };

        Ok(GpuBuffer {
            buffer: gpu_buf,
            allocation: gpu_alloc,
            allocator: self_arc
        })

    }
}