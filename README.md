# Install Dependencies
## Debian
```
sudo apt install vulkan-tools libvulkan-dev vulkan-validationlayers-dev glslc
```

## Fedora
```
sudo dnf install vulkan-tools vulkan-loader-devel vulkan-validation-layers-devel
```

## Compile Shaders
```
glslc shaders/shader.vert -o shaders/vert.spv
glslc shaders/shader.frag -o shaders/frag.spv
```



