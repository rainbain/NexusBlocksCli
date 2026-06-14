use std::sync::Arc;

use anyhow::{Result};
use winit::window::Window;
use ash::{vk, khr};

use crate::gfx;


pub struct Swapchain {
    device: Arc<gfx::Device>,
    pub swapchain_loader: khr::swapchain::Device,
    pub swapchain: vk::SwapchainKHR,
    pub surface_format: vk::Format,
    pub extent: vk::Extent2D,
    pub swapchain_images: Vec<vk::Image>,
    pub swapchain_image_views: Vec<vk::ImageView>
}

impl Swapchain {
    pub fn new(window: &Window, device: Arc<gfx::Device>) -> Result<Self> {
        unsafe {
            let support = gfx::device::SwapchainSupport::get(&device.surface_loader, device.surface, device.physical_device)?;
            let surface_format = Self::get_swapchain_surface_format(&support.formats);
            let present_mode = Self::get_swapchain_present_mode();
            let extent = Self::get_swapchain_extent(window, support.capabilities);

            let mut image_count = support.capabilities.min_image_count + 1;
            if support.capabilities.max_image_count != 0 && image_count > support.capabilities.max_image_count {
                image_count = support.capabilities.max_image_count;
            }

            let mut queue_family_indices = vec![];
            let image_sharing_mode = if device.queue_indices.graphics != device.queue_indices.present {
                queue_family_indices.push(device.queue_indices.graphics);
                queue_family_indices.push(device.queue_indices.present);
                vk::SharingMode::CONCURRENT
            } else {
                vk::SharingMode::EXCLUSIVE
            };

            let swapchain_loader = khr::swapchain::Device::new(&device.instance, &device.device);

            let info = vk::SwapchainCreateInfoKHR {
                surface: device.surface,
                image_format: surface_format.format,
                min_image_count: image_count,
                image_color_space: surface_format.color_space,
                image_extent: extent,
                image_array_layers: 1,
                image_usage: vk::ImageUsageFlags::COLOR_ATTACHMENT,
                image_sharing_mode,
                queue_family_index_count: queue_family_indices.len() as u32,
                p_queue_family_indices: queue_family_indices.as_ptr(),
                pre_transform: support.capabilities.current_transform,
                composite_alpha: vk::CompositeAlphaFlagsKHR::OPAQUE,
                present_mode,
                clipped: vk::TRUE,
                old_swapchain: vk::SwapchainKHR::null(),
            ..Default::default()
            };

            let swapchain = swapchain_loader.create_swapchain(&info, None)?;
            let swapchain_images = swapchain_loader.get_swapchain_images(swapchain)?;

            let swapchain_image_views = Self::create_swapchain_image_views(&device, &swapchain_images, surface_format.format)?;

            Ok(Self {
                device: device,
                swapchain_loader: swapchain_loader,
                swapchain: swapchain,
                surface_format: surface_format.format,
                extent: extent,
                swapchain_images: swapchain_images,
                swapchain_image_views: swapchain_image_views
            })
        }
    }


    fn get_swapchain_surface_format(
        formats: &[vk::SurfaceFormatKHR]
    ) -> vk::SurfaceFormatKHR {
        formats.iter().cloned().find(|f| {
        f.format == vk::Format::B8G8R8A8_SRGB && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
        })
        .unwrap_or_else(|| formats[0])
    }

    fn get_swapchain_present_mode(
    ) -> vk::PresentModeKHR {
        // Use FIFO mode because low power, FPS is not critical
        vk::PresentModeKHR::FIFO
    }

    fn get_swapchain_extent(
        window: &Window,
        capabilities: vk::SurfaceCapabilitiesKHR
    ) -> vk::Extent2D {
        if capabilities.current_extent.width != u32::MAX {
            capabilities.current_extent
        } else {
            vk::Extent2D {
                width: window.inner_size().width.clamp(
                    capabilities.min_image_extent.width,
                    capabilities.max_image_extent.width
                ),
                height: window.inner_size().height.clamp(
                capabilities.min_image_extent.height,
                capabilities.max_image_extent.height,
                )
            }
        }
    }

    unsafe fn create_swapchain_image_views(
        device: &gfx::Device,
        swapchain_images: &Vec<vk::Image>,
        swapchain_format: vk::Format
    ) -> Result<Vec<vk::ImageView>> {
        let result = swapchain_images
            .iter()
            .map(|i| {
                let components = vk::ComponentMapping {
                    r: vk::ComponentSwizzle::IDENTITY,
                    g: vk::ComponentSwizzle::IDENTITY,
                    b: vk::ComponentSwizzle::IDENTITY,
                    a: vk::ComponentSwizzle::IDENTITY
                };

                let subresource_range = vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1
                };

                let info = vk::ImageViewCreateInfo {
                    image: *i,
                    view_type: vk::ImageViewType::TYPE_2D,
                    format: swapchain_format,
                    components: components,
                    subresource_range: subresource_range,
                    ..Default::default()
                };

                unsafe { device.device.create_image_view(&info, None) }
            })
        .collect::<Result<Vec<_>, _>>()?;

        Ok(result)
    }
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        unsafe {
            self.swapchain_image_views.iter().for_each(|v| self.device.device.destroy_image_view(*v, None));
            self.swapchain_loader.destroy_swapchain(self.swapchain, None);
        }
    }
}