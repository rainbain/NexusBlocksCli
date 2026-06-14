use glam::UVec2;

pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32
}

impl Version {
    pub fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self { major, minor, patch }
    }
}

pub struct AppSettings {
    pub name: String,
    pub version: Version,

        // Window Size
    pub window_size: UVec2,
    
    // Enabling this will enable the validation layer to Vulkan
    // This will add assertions to graphics calls debugging the graphics API.
    pub enable_vulkan_validation: bool,

    // Number of frames prepared ahead of time
    pub max_frames_in_flight: usize
}

impl AppSettings {
    pub fn new() -> Self {

        Self {
            name: "NexusBlocksCli".to_string(),
            version: Version::new(1, 0, 0),

            window_size: UVec2::new(1024, 768),

            enable_vulkan_validation: true,
            max_frames_in_flight: 2
        }
    }
}