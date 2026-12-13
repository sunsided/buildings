//! The shaders things are drawn with, one set per kind of look.

use game_toolkit::prelude::{Graphics, MaterialDesc, MaterialId};

/// The materials of everything in view.
#[derive(Copy, Clone, Debug)]
pub(super) struct Materials {
    /// Solid surfaces of buildings.
    pub solid: MaterialId,
    /// Their windows and railings, which cast no shadows.
    pub open: MaterialId,
    /// The land.
    pub ground: MaterialId,
    /// The sky.
    pub sky: MaterialId,
}

impl Materials {
    /// Surfaces made of texels, under a drawn sky.
    pub fn pixels(gfx: &mut Graphics) -> Self {
        let surface = concat!(
            include_str!("../rooms.wgsl"),
            include_str!("../surface.wgsl")
        );

        Self::build(
            gfx,
            [surface, surface],
            [include_str!("../ground.wgsl"), include_str!("../sky.wgsl")],
        )
    }

    /// Surfaces computed per pixel. Compiling these takes a moment, in browsers without WebGPU
    /// even seconds, so do it only when someone wants to see them.
    pub fn detailed(gfx: &mut Graphics) -> Self {
        /// What the two surface shaders share, with one of them.
        macro_rules! detail {
            ($own:literal) => {
                concat!(
                    include_str!("../rooms.wgsl"),
                    include_str!("../noise.wgsl"),
                    include_str!("../sky_fine.wgsl"),
                    include_str!("../detail.wgsl"),
                    include_str!($own)
                )
            };
        }
        let ground = concat!(
            include_str!("../noise.wgsl"),
            include_str!("../ground_fine.wgsl")
        );
        let sky = concat!(
            include_str!("../noise.wgsl"),
            include_str!("../sky_fine.wgsl"),
            "@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
                let dir = normalize(in.world - scene.eye_time.xyz);
                return vec4<f32>(sky_fine(dir, 6) * daylight(in.params.x), 1.0);
            }"
        );

        Self::build(
            gfx,
            [
                detail!("../detail_solid.wgsl"),
                detail!("../detail_open.wgsl"),
            ],
            [ground, sky],
        )
    }

    /// Compile a set: shaders of solid and open surfaces, then of ground and sky.
    fn build(gfx: &mut Graphics, [solid, open]: [&str; 2], [ground, sky]: [&str; 2]) -> Self {
        let solid = MaterialDesc::new("solid", solid).with_texture();
        let open = MaterialDesc::new("open", open)
            .with_texture()
            .with_casts_shadows(false);
        let ground = MaterialDesc::new("ground", ground).with_casts_shadows(false);
        let sky = MaterialDesc::new("sky", sky).with_casts_shadows(false);

        Self {
            solid: gfx.create_material(&solid),
            open: gfx.create_material(&open),
            ground: gfx.create_material(&ground),
            sky: gfx.create_material(&sky),
        }
    }
}
