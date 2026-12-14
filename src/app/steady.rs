//! Temporal anti-aliasing: the picture is the mean of the last frames, each drawn from a place a
//! fraction of a pixel away.

use game_toolkit::prelude::*;
use glam::{DMat4, Mat4, Vec2, Vec3};

/// Format of the means: finer than that of a picture, as each new frame only counts a little.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The share of the new frame, and by how many standard deviations old colours may differ from what
/// is around a pixel now, where nothing moves. The more of the first and the less of the second, the
/// sooner something that has gone is forgotten, and the more thin bright edges twinkle.
const REST: [f32; 2] = [0.04, 2.5];
/// The same for what moves by a pixel per frame or more.
const MOVING: [f32; 2] = [0.1, 1.25];
/// After this many frames the places within a pixel repeat.
const PLACES: u16 = 8;

/// Takes the mean of the last frames.
pub struct Steady {
    /// From the world to clip space in the last frame, if it is worth anything.
    last: Option<DMat4>,
    /// From clip space in this frame to that in the last one; zero if that one is worth nothing.
    motion: Mat4,
    /// Counts the places within a pixel, from 1.
    place: u16,
    /// What to draw with.
    tools: Option<Tools>,
    /// The size of the picture, its last mean and where the next one goes.
    means: Option<([u32; 2], [wgpu::TextureView; 2])>,
}

/// What is needed for drawing, whatever the size.
struct Tools {
    /// What the shader gets.
    layout: wgpu::BindGroupLayout,
    /// Takes the mean.
    mean: wgpu::RenderPipeline,
    /// Puts it onto the picture.
    show: wgpu::RenderPipeline,
    /// Reads between the pixels of the last mean.
    sampler: wgpu::Sampler,
    /// `Steady` in the shader.
    params: wgpu::Buffer,
}

impl Steady {
    /// No frames yet.
    pub fn new() -> Self {
        Self {
            last: None,
            motion: Mat4::ZERO,
            place: 0,
            tools: None,
            means: None,
        }
    }

    /// Forget the last frames, which take a lot of memory.
    pub fn forget(&mut self) {
        self.last = None;
        self.means = None;
    }

    /// The origin has changed, so that everything including the camera moves by `by`, unseen.
    pub fn shift(&mut self, by: Vec3) {
        let back = DMat4::from_translation(-by.as_dvec3());
        self.last = self.last.map(|last| last * back);
    }

    /// Move `camera`, which is about to draw `rows` of pixels, within one of them.
    pub fn nudge(&mut self, camera: &mut Camera3D, rows: u32) {
        let now = camera.view_proj_reversed_z().map(|c| c.map(f64::from));
        let now = DMat4::from_cols_array_2d(&now);
        let last = self.last.replace(now);
        self.motion = last.map_or(Mat4::ZERO, |last| (last * now.inverse()).as_mat4());

        self.place = self.place % PLACES + 1;
        let place = Vec2::new(spread(self.place, 2), spread(self.place, 3)) - 0.5;
        let rows = f32::from(u16::try_from(rows).unwrap_or(u16::MAX));
        camera.shift = (place * 2.0 * (camera.fov_y * 0.5).tan() / rows).to_array();
    }

    /// Replace the frame on the canvas of `pass` by the mean of it and the last ones.
    pub fn draw(&mut self, pass: &mut CustomPass<'_>) {
        let Some(depth) = pass.depth_view else { return };
        let size = pass.size();
        let tools = self.tools.get_or_insert_with(|| Tools::new(pass));
        if self.means.as_ref().is_none_or(|(of, _)| *of != size) {
            self.means = Some((size, [(); 2].map(|()| empty(pass))));
            self.motion = Mat4::ZERO;
        }
        let Some((_, [old, new])) = &mut self.means else {
            return;
        };

        let motion = self.motion.to_cols_array().into_iter();
        let params = motion.chain(REST).chain(MOVING);
        let params: Vec<u8> = params.flat_map(f32::to_le_bytes).collect();
        pass.queue.write_buffer(&tools.params, 0, &params);

        tools.draw(pass, &tools.mean, [pass.view, depth, old], new);
        tools.draw(pass, &tools.show, [new, depth, old], pass.view);
        std::mem::swap(old, new);
    }
}

/// A number from 0 to 1; those for 1, 2, 3 and so on are spread evenly, differently for each prime
/// `base` (a Halton sequence).
fn spread(mut index: u16, base: u16) -> f32 {
    let (mut sum, mut step) = (0.0, 1.0);
    while index > 0 {
        step /= f32::from(base);
        sum += step * f32::from(index % base);
        index /= base;
    }

    sum
}

/// An empty picture as large as that of `pass`.
fn empty(pass: &CustomPass<'_>) -> wgpu::TextureView {
    let [width, height] = pass.size();
    let texture = pass.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("steady"),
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

/// What `steady.wgsl` gets: the picture, its depth, the last mean, a sampler and `Steady`.
fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let texture = |filterable| wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let types = [
        texture(true),
        texture(false),
        texture(true),
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
    ];
    let entries: Vec<_> = (0..)
        .zip(types)
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        })
        .collect();

    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("steady"),
        entries: &entries,
    })
}

impl Tools {
    /// For pictures like that of `pass`.
    fn new(pass: &CustomPass<'_>) -> Self {
        let device = pass.device;
        let layout = layout(device);
        let whole = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("steady"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("steady"),
            source: wgpu::ShaderSource::Wgsl(include_str!("steady.wgsl").into()),
        });
        let pipeline = |fragment, format: wgpu::TextureFormat| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("steady"),
                layout: Some(&whole),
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
                    targets: &[Some(format.into())],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };

        Self {
            mean: pipeline("fs_main", FORMAT),
            show: pipeline("fs_show", pass.format()),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..wgpu::SamplerDescriptor::default()
            }),
            params: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("steady"),
                size: 80,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            layout,
        }
    }

    /// Fill `target` from the picture, its depth and the last mean.
    fn draw(
        &self,
        pass: &mut CustomPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        [picture, depth, old]: [&wgpu::TextureView; 3],
        target: &wgpu::TextureView,
    ) {
        let resources = [
            wgpu::BindingResource::TextureView(picture),
            wgpu::BindingResource::TextureView(depth),
            wgpu::BindingResource::TextureView(old),
            wgpu::BindingResource::Sampler(&self.sampler),
            self.params.as_entire_binding(),
        ];
        let entries: Vec<_> = (0..)
            .zip(resources)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let group = pass.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("steady"),
            layout: &self.layout,
            entries: &entries,
        });

        let mut drawing = pass.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("steady"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            })],
            ..wgpu::RenderPassDescriptor::default()
        });
        drawing.set_pipeline(pipeline);
        drawing.set_bind_group(0, &group, &[]);
        drawing.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec4;

    use super::*;

    /// A camera at `eye` that looks ahead.
    fn camera(eye: Vec3) -> Camera3D {
        let mut camera = Camera3D::new(1.6);
        camera.eye = eye.to_array();
        camera.target = (eye + Vec3::new(1.0, 0.1, 2.0)).to_array();
        camera.far = 2000.0;
        camera
    }

    /// Where `camera` sees `place`, in clip space.
    fn seen(camera: &Camera3D, place: Vec3) -> Vec4 {
        Mat4::from_cols_array_2d(&camera.view_proj_reversed_z()) * place.extend(1.0)
    }

    #[test]
    fn places_within_a_pixel_are_balanced() {
        for base in [2, 3] {
            let places = (1..=PLACES).map(|i| spread(i, base));
            let mean = places.sum::<f32>() / f32::from(PLACES);
            assert!((mean - 0.5).abs() < 0.07, "the picture is off by {mean}");
        }
    }

    #[test]
    fn a_nudge_stays_within_a_pixel() {
        let (mut steady, place) = (Steady::new(), Vec3::new(40.0, 3.0, 90.0));
        for _ in 0..PLACES {
            let mut nudged = camera(Vec3::ZERO);
            let still = seen(&nudged, place);
            steady.nudge(&mut nudged, 800);
            let off = seen(&nudged, place);
            let rows = (off.y / off.w - still.y / still.w) * 400.0;
            assert!(rows.abs() <= 0.51, "{rows} rows");
        }
    }

    #[test]
    fn motion_leads_to_the_last_frame_also_when_the_origin_changes() {
        let (before, after) = (camera(Vec3::ZERO), camera(Vec3::new(0.3, 0.0, 0.1)));
        let (place, by) = (Vec3::new(40.0, 3.0, 90.0), Vec3::new(-300.0, 0.0, 120.0));
        let mut steady = Steady::new();
        steady.nudge(&mut before.clone(), 800);
        steady.shift(by);
        steady.nudge(&mut camera(Vec3::from(after.eye) + by), 800);

        let was = steady.motion * seen(&after, place);
        let wanted = seen(&before, place);
        let off = was.truncate() / was.w - wanted.truncate() / wanted.w;
        assert!(off.length() < 1e-4, "off by {off}");
    }
}
