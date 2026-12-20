//! Ambient occlusion: the light from all around reaches corners, the foot of walls and the inside of
//! loggias less. Worked out from the depth of the canvas once per pixel of the picture, so that in the
//! painted finish it comes in whole large pixels and a few shades, and then multiplied into the canvas.

use game_toolkit::prelude::*;
use glam::DMat4;

/// Format of the shade: how much light from all around reaches a place, 0 to 1.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
/// Shades of it in the painted finish.
const STEPS: f32 = 4.0;

/// Multiplies the colour of the canvas by the shade, and keeps its alpha.
const MULTIPLY: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::Src,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
};

/// Darkens what the sky sees little of.
pub struct Occlusion {
    /// What to draw with, made with the first frame.
    tools: Option<Tools>,
    /// The shade and its size.
    shade: Option<([u32; 2], wgpu::TextureView)>,
    /// Counts the frames, to turn the taps.
    frame: u16,
}

/// What is needed for drawing, whatever the size.
struct Tools {
    /// What finding the shade gets: the depth and `Occlusion` in the shader.
    find_layout: wgpu::BindGroupLayout,
    /// What laying it over the canvas gets: `Occlusion` and the shade.
    apply_layout: wgpu::BindGroupLayout,
    /// Finds the shade.
    find: wgpu::RenderPipeline,
    /// Multiplies it into the canvas.
    apply: wgpu::RenderPipeline,
    /// `Occlusion` in the shader.
    params: wgpu::Buffer,
}

/// How the picture is seen, for [`Occlusion::draw`].
#[derive(Copy, Clone, Debug)]
pub struct Sight {
    /// From the world to clip space, as drawn this frame.
    pub view_proj: DMat4,
    /// The camera's field of view from top to bottom, in radians.
    pub fov_y: f32,
    /// The size of the picture: one pixel of it may be several of the canvas.
    pub picture: [u32; 2],
    /// In few shades and whole pixels of the picture, for the painted finish.
    pub painted: bool,
}

impl Occlusion {
    /// Nothing made yet.
    pub fn new() -> Self {
        Self {
            tools: None,
            shade: None,
            frame: 0,
        }
    }

    /// Darken the canvas of `pass` where the sky is hidden; `scene` is the layout of the scene's bind
    /// group.
    pub fn draw(&mut self, pass: &mut CustomPass<'_>, scene: &wgpu::BindGroupLayout, sight: Sight) {
        let Some(depth) = pass.depth_view else { return };
        let canvas = pass.size();
        let size = sight.picture.map(|n| n.max(1));
        let tools = self.tools.get_or_insert_with(|| Tools::new(pass, scene));
        if self.shade.as_ref().is_none_or(|(of, _)| *of != size) {
            self.shade = Some((size, empty(pass.device, size)));
        }
        let Some((_, shade)) = &self.shade else {
            return;
        };
        self.frame = self.frame.wrapping_add(1);

        pass.queue
            .write_buffer(&tools.params, 0, &params(sight, size, canvas, self.frame));
        let find = tools.group(pass.device, &tools.find_layout, 0, depth);
        let apply = tools.group(pass.device, &tools.apply_layout, 2, shade);

        let scene_group = pass.scene_bind_group().clone();
        let writes = pass.pass_timestamps("occlusion");
        let mut drawing = pass.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("occlusion"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: shade,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            })],
            timestamp_writes: writes,
            ..wgpu::RenderPassDescriptor::default()
        });
        drawing.set_pipeline(&tools.find);
        drawing.set_bind_group(0, &find, &[]);
        drawing.set_bind_group(1, &scene_group, &[]);
        drawing.draw(0..3, 0..1);
        drop(drawing);

        let writes = pass.pass_timestamps("occlusion.apply");
        let mut drawing = pass.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("occlusion.apply"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: pass.view,
                depth_slice: None,
                resolve_target: pass.resolve_target,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            timestamp_writes: writes,
            ..wgpu::RenderPassDescriptor::default()
        });
        drawing.set_pipeline(&tools.apply);
        drawing.set_bind_group(0, &apply, &[]);
        drawing.draw(0..3, 0..1);
    }
}

/// `Occlusion` in the shader.
#[expect(
    clippy::cast_precision_loss,
    reason = "pictures are far less than 2^24 pixels wide"
)]
fn params(sight: Sight, [width, height]: [u32; 2], canvas: [u32; 2], frame: u16) -> Vec<u8> {
    let to_clip = sight.view_proj.as_mat4();
    let to_world = sight.view_proj.inverse().as_mat4();
    let lens = height as f32 * 0.5 / (sight.fov_y * 0.5).tan();
    let steps = if sight.painted { STEPS } else { 0.0 };
    let sizes = [width, height, canvas[0], canvas[1]].map(|n| n as f32);
    let numbers = to_world.to_cols_array().into_iter();
    let numbers = numbers.chain(to_clip.to_cols_array()).chain(sizes);
    let numbers = numbers.chain([lens, steps, f32::from(frame % 64), 0.0]);

    numbers.flat_map(f32::to_le_bytes).collect()
}

/// An empty shade of `size` texels.
fn empty(device: &wgpu::Device, [width, height]: [u32; 2]) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("occlusion"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });

    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// A layout with the uniform at binding 1 and a texture that cannot be filtered at `texture`.
fn layout(device: &wgpu::Device, texture: u32) -> wgpu::BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let entries = [
        entry(
            texture,
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
        ),
        entry(
            1,
            wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
        ),
    ];

    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("occlusion"),
        entries: &entries,
    })
}

impl Tools {
    /// For canvases like that of `pass`, with the scene's bind group laid out as `scene`.
    fn new(pass: &CustomPass<'_>, scene: &wgpu::BindGroupLayout) -> Self {
        let device = pass.device;
        let find_layout = layout(device, 0);
        let apply_layout = layout(device, 2);
        let source = format!("{SCENE_WGSL}{}", include_str!("occlusion.wgsl"));
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("occlusion"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline = |layouts: &[Option<&wgpu::BindGroupLayout>], fragment, target| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("occlusion"),
                bind_group_layouts: layouts,
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("occlusion"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(target)],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: pass.multisample(),
                multiview_mask: None,
                cache: None,
            })
        };
        let apply_target = wgpu::ColorTargetState {
            format: pass.format(),
            blend: Some(MULTIPLY),
            write_mask: wgpu::ColorWrites::ALL,
        };

        Self {
            find: pipeline(&[Some(&find_layout), Some(scene)], "fs_main", FORMAT.into()),
            apply: pipeline(&[Some(&apply_layout)], "fs_apply", apply_target),
            params: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("occlusion"),
                size: 160,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            find_layout,
            apply_layout,
        }
    }

    /// A bind group of `layout` with `params`, and `view` at binding `texture`.
    fn group(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        texture: u32,
        view: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let entries = [
            wgpu::BindGroupEntry {
                binding: texture,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: self.params.as_entire_binding(),
            },
        ];

        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("occlusion"),
            layout,
            entries: &entries,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_gets_what_it_expects() {
        let sight = Sight {
            view_proj: DMat4::IDENTITY,
            fov_y: 1.0,
            picture: [640, 400],
            painted: true,
        };
        let bytes = params(sight, [640, 400], [1920, 1200], 3);
        assert_eq!(bytes.len(), 160);
        let number = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!([number(32), number(35), number(37)], [640.0, 1200.0, STEPS]);
    }
}
