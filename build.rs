use std::{path::Path, process::Command, fs};

fn main() {
    let shader_directory = Path::new("shaders");
    let out_directory = std::env::var("OUT_DIR").unwrap();

    for entry in fs::read_dir(shader_directory).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();

        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");

        if !matches!(ext, "vert" | "frag" | "comp") {
            continue;
        }

        // Tell cargo to build this script if this file changes
        println!("cargo:rerun-if-changed={}", path.display());

        let stem = path.file_name().unwrap().to_str().unwrap();
        let out = Path::new(&out_directory).join(format!("{}.spv", stem));

        let status = Command::new("glslc")
            .arg(&path)
            .arg("-o").arg(&out)
            .status()
            .expect("glslc not found - install the Vulkan SDK");

        if !status.success() {
            panic!("shader compilation failed: {}", path.display());
        }
    }
}