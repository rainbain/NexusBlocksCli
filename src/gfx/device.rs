use std::{collections::HashSet, ffi::CStr};
use std::ffi::CString;
use anyhow::{anyhow, Result};
use thiserror::Error;
use log::{info, warn};
use ash::{vk, khr, Entry, Instance};
use ash_window;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use crate::app::settings::AppSettings;
use winit::window::Window;
use std::default::Default;

const VALIDATION_LAYER: &CStr = c"VK_LAYER_KHRONOS_validation";
const SWAPCHAIN_EXTENSION: &CStr = c"VK_KHR_swapchain";

#[derive(Debug, Error)]
#[error("Missing {0}.")]
pub struct SuitabilityError(pub &'static str);

#[derive(Copy, Clone, Debug)]
pub struct QueueFamilyIndices {
    pub graphics: u32,
    pub present: u32
}


impl QueueFamilyIndices {
    unsafe fn get(
        instance: &Instance,
        surface_loader: &khr::surface::Instance,
        surface: vk::SurfaceKHR,
        physical_device: vk::PhysicalDevice
    ) -> Result<Self> {
        let properties = unsafe {instance.get_physical_device_queue_family_properties(physical_device)};

        let graphics = 
            properties.iter().position(|p| p.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            .map(|i| i as u32);

        let mut present = None;
        for (index, _) in properties.iter().enumerate() {
            if unsafe {surface_loader.get_physical_device_surface_support(physical_device, index as u32, surface).unwrap()} {
                present = Some(index as u32);
                break;
            }
        }

        if let (Some(graphics), Some(present)) = (graphics, present) {
            Ok(Self { graphics, present })
        } else {
            Err(anyhow!(SuitabilityError("Missing required queue families.")))
        }
    }
}

pub struct SwapchainSupport {
    pub capabilities: vk::SurfaceCapabilitiesKHR,
    pub formats: Vec<vk::SurfaceFormatKHR>,
    pub present_modes: Vec<vk::PresentModeKHR>
}

impl SwapchainSupport {
    pub unsafe fn get(
        surface_loader: &khr::surface::Instance,
        surface: vk::SurfaceKHR,
        physical_device: vk::PhysicalDevice
    ) -> Result<Self> {
        unsafe {
            Ok(Self {
                capabilities: surface_loader.get_physical_device_surface_capabilities(physical_device, surface)?,
                formats: surface_loader.get_physical_device_surface_formats(physical_device, surface)?,
                present_modes: surface_loader.get_physical_device_surface_present_modes(physical_device, surface)?
            })
        }
    }
}

pub struct Device {
    pub entry: Entry,
    pub instance: Instance,
    pub surface: vk::SurfaceKHR,
    pub surface_loader: khr::surface::Instance,
    pub physical_device: vk::PhysicalDevice,
    pub device: ash::Device,
    pub queue_indices: QueueFamilyIndices,
    pub graphics_queue: vk::Queue,
    pub present_queue: vk::Queue,
    pub transfer_pool: vk::CommandPool
}

impl Device {
    pub fn new(settings: &AppSettings, window: &Window) -> Result<Self> {
        unsafe {
            // Load Library
            let entry = Entry::load()?;

            // Make an instance
            let instance = Self::create_instance(settings, window, &entry)?;

            // Make a surface
            let surface = ash_window::create_surface(&entry, &instance, window.display_handle()?.as_raw(), window.window_handle()?.as_raw(), None)?;
            let surface_loader = khr::surface::Instance::new(&entry, &instance);

            // Choose the physical device
            let physical_device = Self::pick_physical_device(&instance, surface, &surface_loader)?;
            let device = Self::create_logical_device(&instance, &surface_loader, surface,  physical_device)?;

            // Discovered queues
            let queue_indices = QueueFamilyIndices::get(&instance, &surface_loader, surface, physical_device)?;
            let graphics_queue = device.get_device_queue(queue_indices.graphics, 0);
            let present_queue = device.get_device_queue(queue_indices.present, 0);

            // Setup the transfer pool
            let transfer_pool_info = vk::CommandPoolCreateInfo::default()
                .queue_family_index(queue_indices.graphics)
                .flags(vk::CommandPoolCreateFlags::TRANSIENT);

            let transfer_pool = device.create_command_pool(&transfer_pool_info, None)?;

            Ok(Self {
                entry: entry,
                instance: instance,
                surface: surface,
                surface_loader: surface_loader,
                physical_device: physical_device,
                device: device,
                queue_indices: queue_indices,
                graphics_queue: graphics_queue,
                present_queue: present_queue,
                transfer_pool: transfer_pool
            })
        }
    }

    unsafe fn create_instance(settings: &AppSettings, window: &Window, entry: &Entry) -> Result<Instance> {
        let app_name = CString::new(settings.name.as_str())?;
        let engine_name = CString::new("No Engine")?;

        unsafe {
            let application_info = vk::ApplicationInfo {
                p_application_name: app_name.as_ptr(),
                application_version: vk::make_api_version(0, settings.version.major, settings.version.minor, settings.version.patch),
                p_engine_name:  engine_name.as_ptr(),
                engine_version: vk::make_api_version(0, 1, 0, 0),
                api_version: vk::make_api_version(0, 1, 0, 0),
                ..Default::default()
            };

            let extensions = ash_window::enumerate_required_extensions(window.display_handle()?.as_raw())?;

            let available_layers = entry.enumerate_instance_layer_properties()?
                .iter().map(|l| CStr::from_ptr(l.layer_name.as_ptr()).to_owned())
                .collect::<HashSet<_>>();

            let layers;
            if settings.enable_vulkan_validation {
                info!("Vulkan Validation Layer Enabled");
                if !available_layers.contains(VALIDATION_LAYER) {
                    return Err(anyhow!("Validation layer requested but not supported."));
                }

                layers = vec![VALIDATION_LAYER.as_ptr()];
            } else {
                layers = Vec::new();
            }

            let info = vk::InstanceCreateInfo {
                p_application_info: &application_info,
                enabled_layer_count: layers.len() as u32,
                pp_enabled_layer_names: layers.as_ptr(),
                enabled_extension_count: extensions.len() as u32,
                pp_enabled_extension_names: extensions.as_ptr(),
                ..Default::default()
            };

            Ok(entry.create_instance(&info, None)?)
        }
    }

    unsafe fn pick_physical_device(
        instance: &Instance,
        surface: vk::SurfaceKHR,
        surface_loader: &khr::surface::Instance
    ) -> Result<vk::PhysicalDevice> {
        let devices = unsafe { instance.enumerate_physical_devices()? };

        for physical_device in devices {
            let properties = unsafe {instance.get_physical_device_properties(physical_device)};

            let result = unsafe { Self::check_physical_device(instance, surface, surface_loader, physical_device) };

            let name = unsafe {CStr::from_ptr(properties.device_name.as_ptr())}.to_string_lossy();

            if result.is_err() {
                warn!("Skipping physical device ('{}'): {}", name, result.unwrap_err());
            } else {
                info!("Selected physical device ('{}').", name);
            
                return Ok(physical_device);
            }
        }

        Err(anyhow!("Failed to find a suitable physical device."))
    }

    unsafe fn check_physical_device(
        instance: &Instance,
        surface: vk::SurfaceKHR,
        surface_loader: &khr::surface::Instance,
        physical_device: vk::PhysicalDevice
    ) -> Result<()> {
        unsafe {
            QueueFamilyIndices::get(instance, surface_loader, surface, physical_device)?;
            Self::check_physical_device_extensions(instance, physical_device)?;

            let support = SwapchainSupport::get(surface_loader, surface, physical_device)?;
            if support.formats.is_empty() || support.present_modes.is_empty() {
                return Err(anyhow!(SuitabilityError("Insufficient swapchain support.")))
            }
        }
        Ok(())
    }

    unsafe fn check_physical_device_extensions (
        instance: &Instance,
        physical_device: vk::PhysicalDevice
    ) -> Result<()> {
        unsafe {
            let extensions = instance.enumerate_device_extension_properties(physical_device)?
            .iter()
            .map(|e| CStr::from_ptr(e.extension_name.as_ptr()).to_owned())
            .collect::<HashSet<_>>();

            let all_supported = [SWAPCHAIN_EXTENSION]
                .iter().all(|e| extensions.contains(*e));

            if all_supported {
                Ok(())
            } else {
                Err(anyhow!(SuitabilityError("Missing required device extensions.")))
            }
        }
    }

    unsafe fn create_logical_device(
        instance: &Instance,
        surface_loader: &khr::surface::Instance,
        surface: vk::SurfaceKHR,
        physical_device: vk::PhysicalDevice
    ) -> Result<ash::Device> {
        let indices = unsafe{QueueFamilyIndices::get(instance, surface_loader, surface, physical_device).unwrap()};

        let queue_priorities = &[1.0f32];

        let extensions = vec![SWAPCHAIN_EXTENSION.as_ptr()];

        let features = vk::PhysicalDeviceFeatures::default();

        let mut unique_indices = HashSet::new();
        unique_indices.insert(indices.graphics);
        unique_indices.insert(indices.present);

        let queue_infos = unique_indices.iter().map(|i| vk::DeviceQueueCreateInfo {
            queue_family_index: *i,
            queue_count: 1,
            p_queue_priorities: queue_priorities.as_ptr(),
            ..Default::default()
        }).collect::<Vec<_>>();

        let info = vk::DeviceCreateInfo {
            queue_create_info_count: queue_infos.len() as u32,
            p_queue_create_infos: queue_infos.as_ptr(),
            enabled_extension_count: extensions.len() as u32,
            pp_enabled_extension_names: extensions.as_ptr(),
            p_enabled_features: &features,
            ..Default::default()
        };

        let device = unsafe { instance.create_device(physical_device, &info, None).unwrap() };

        return Ok(device)
    }

    pub fn with_transfer_cmd<F: FnOnce(vk::CommandBuffer)>(
        &self,
        f: F
    ) -> Result<()> {
        let alloc_info = vk::CommandBufferAllocateInfo::default()
            .command_pool(self.transfer_pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(1);

        let cmd = unsafe {self.device.allocate_command_buffers(&alloc_info)?[0]};

        let begin_info = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);

        unsafe {self.device.begin_command_buffer(cmd, &begin_info)?;}

        f(cmd);

        unsafe {self.device.end_command_buffer(cmd)?;}

        let submit_info = vk::SubmitInfo::default()
            .command_buffers(std::slice::from_ref(&cmd));

        unsafe {
            self.device.queue_submit(self.graphics_queue, &[submit_info], vk::Fence::null())?;
            self.device.queue_wait_idle(self.graphics_queue)?;
            self.device.free_command_buffers(self.transfer_pool, &[cmd]);
        }

        Ok(())
    }

}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_command_pool(self.transfer_pool, None);
            self.device.destroy_device(None);
            self.surface_loader.destroy_surface(self.surface, None);
            self.instance.destroy_instance(None);
        }
    }
}
