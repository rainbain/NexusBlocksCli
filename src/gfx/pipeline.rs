use std::{ffi::CString, sync::Arc};

use anyhow::{Result};
use ash::vk;
use std::io::Cursor;
use std::default::Default;
use crate::gfx;

#[macro_export]
macro_rules! shader {
    ($name:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".spv"))
    };
}

pub struct Pipeline {
    device: Arc<gfx::Device>,
    pub pipeline: vk::Pipeline,
    pub pipeline_layout: vk::PipelineLayout
}

impl Pipeline {
    pub fn new(
        device: Arc<gfx::Device>,
        name: String,
        vertex_shader: &[u8],
        fragment_shader: &[u8],
        binding_descriptions: &[vk::VertexInputBindingDescription],
        attribute_descriptions: &[vk::VertexInputAttributeDescription],
        swapchain: &gfx::Swapchain,
        render_pass: &gfx::RenderPass
    ) -> Result<Self> {
        unsafe {
            let shader_name = CString::new(name.as_str())?;

            let vert_shader_module = Self::create_shader_module(&device, &vertex_shader[..])?;
            let frag_shader_module = Self::create_shader_module(&device, &fragment_shader[..])?;

            let vert_stage = vk::PipelineShaderStageCreateInfo {
                stage: vk::ShaderStageFlags::VERTEX,
                module: vert_shader_module,
                p_name: shader_name.as_ptr(),
                ..Default::default()
            };

            let frag_stage = vk::PipelineShaderStageCreateInfo {
                stage: vk::ShaderStageFlags::FRAGMENT,
                module: frag_shader_module,
                p_name: shader_name.as_ptr(),
                ..Default::default()
            };

            let vertex_input_state = vk::PipelineVertexInputStateCreateInfo {
                vertex_binding_description_count: binding_descriptions.len() as u32,
                p_vertex_binding_descriptions: binding_descriptions.as_ptr(),
                vertex_attribute_description_count: attribute_descriptions.len() as u32,
                p_vertex_attribute_descriptions: attribute_descriptions.as_ptr(),
                ..Default::default()
            };

            let input_assembly_state = vk::PipelineInputAssemblyStateCreateInfo {
                topology: vk::PrimitiveTopology::TRIANGLE_LIST,
                primitive_restart_enable: vk::FALSE,
                ..Default::default()
            };

            let viewport = vk::Viewport {
                x: 0.0,
                y: 0.0,
                width: swapchain.extent.width as f32,
                height: swapchain.extent.height as f32,
                min_depth: 0.0,
                max_depth: 1.0,
            };

            let scissor = vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: swapchain.extent,
            };

            let viewports = &[viewport];
            let scissors = &[scissor];
            let viewport_state = vk::PipelineViewportStateCreateInfo {
                viewport_count: viewports.len() as u32,
                p_viewports: viewports.as_ptr(),
                scissor_count: scissors.len() as u32,
                p_scissors: scissors.as_ptr(),
                ..Default::default()
            };

            let rasterizer_state = vk::PipelineRasterizationStateCreateInfo {
                depth_clamp_enable: vk::FALSE,
                rasterizer_discard_enable: vk::FALSE,
                polygon_mode: vk::PolygonMode::FILL,
                line_width: 1.0,
                cull_mode: vk::CullModeFlags::BACK,
                front_face: vk::FrontFace::CLOCKWISE,
                depth_bias_enable: vk::FALSE,
                ..Default::default()
            };

            let multisample_state = vk::PipelineMultisampleStateCreateInfo {
                sample_shading_enable: vk::FALSE,
                rasterization_samples: vk::SampleCountFlags::TYPE_1,
                ..Default::default()
            };

            let attachment = vk::PipelineColorBlendAttachmentState {
                color_write_mask: vk::ColorComponentFlags::RGBA,
                blend_enable: vk::FALSE,
                src_color_blend_factor: vk::BlendFactor::ONE,
                dst_color_blend_factor: vk::BlendFactor::ZERO,
                color_blend_op: vk::BlendOp::ADD,
                src_alpha_blend_factor: vk::BlendFactor::ONE,
                dst_alpha_blend_factor: vk::BlendFactor::ZERO,
                alpha_blend_op: vk::BlendOp::ADD,
            };

            let attachments = &[attachment];
            let color_blend_state = vk::PipelineColorBlendStateCreateInfo {
                logic_op_enable: vk::FALSE,
                logic_op: vk::LogicOp::COPY,
                attachment_count: attachments.len() as u32,
                p_attachments: attachments.as_ptr(),
                blend_constants: [0.0, 0.0, 0.0, 0.0],
                ..Default::default()
            };

            let layout_info = vk::PipelineLayoutCreateInfo::default();
            let pipeline_layout = device.device.create_pipeline_layout(&layout_info, None)?;

            let stages = &[vert_stage, frag_stage];
            let info = vk::GraphicsPipelineCreateInfo {
                stage_count: stages.len() as u32,
                p_stages: stages.as_ptr(),
                p_vertex_input_state: &vertex_input_state,
                p_input_assembly_state: &input_assembly_state,
                p_viewport_state: &viewport_state,
                p_rasterization_state: &rasterizer_state,
                p_multisample_state: &multisample_state,
                p_color_blend_state: &color_blend_state,
                layout: pipeline_layout,
                render_pass: render_pass.render_pass,
                subpass: 0,
                base_pipeline_handle: vk::Pipeline::null(),
                base_pipeline_index: -1,
                ..Default::default()
            };

            let pipeline = device.device.create_graphics_pipelines(
                vk::PipelineCache::null(),
                &[info],
                None
            ).map_err(|e| e.1)?[0];

            device.device.destroy_shader_module(vert_shader_module, None);
            device.device.destroy_shader_module(frag_shader_module, None);

            Ok( Self {
                device: device,
                pipeline: pipeline,
                pipeline_layout: pipeline_layout
            })
        }
    }

    unsafe fn create_shader_module(
        device: &gfx::Device,
        bytecode: &[u8]
    ) -> Result<vk::ShaderModule> {
        let mut cursor = Cursor::new(bytecode);
        let code = ash::util::read_spv(&mut cursor)?;
        let info = vk::ShaderModuleCreateInfo {
            p_code: code.as_ptr(),
            code_size: code.len() * size_of::<u32>(),

            ..Default::default()
        };
    
        Ok(unsafe { device.device.create_shader_module(&info, None)? })
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        unsafe {
            self.device.device.destroy_pipeline(self.pipeline, None);
            self.device.device.destroy_pipeline_layout(self.pipeline_layout, None);
        }
    }
}