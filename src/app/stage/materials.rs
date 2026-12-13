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

/// What the two surface shaders of the detailed look share, with one of them.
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

/// Keeps the sun out of closed windows.
pub(super) const BLIND: &str =
    concat!(include_str!("../rooms.wgsl"), include_str!("../blind.wgsl"));

/// The sources of a set of materials.
struct Sources {
    /// For [`Materials::solid`].
    solid: &'static str,
    /// For [`Materials::open`].
    open: &'static str,
    /// For [`Materials::ground`].
    ground: &'static str,
    /// For [`Materials::sky`].
    sky: &'static str,
}

/// Solid and open surfaces made of texels.
const PAINTED: &str = concat!(
    include_str!("../rooms.wgsl"),
    include_str!("../surface.wgsl")
);

/// Surfaces made of texels, under a drawn sky.
const PIXELS: Sources = Sources {
    solid: PAINTED,
    open: PAINTED,
    ground: include_str!("../ground.wgsl"),
    sky: include_str!("../sky.wgsl"),
};

/// Everything computed per pixel.
const DETAILED: Sources = Sources {
    solid: detail!("../detail_solid.wgsl"),
    open: detail!("../detail_open.wgsl"),
    ground: concat!(
        include_str!("../noise.wgsl"),
        include_str!("../ground_fine.wgsl")
    ),
    sky: concat!(
        include_str!("../noise.wgsl"),
        include_str!("../sky_fine.wgsl"),
        "@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
            let dir = normalize(in.world - scene.eye_time.xyz);
            return vec4<f32>(sky_fine(dir, 6) * daylight(in.params.x), 1.0);
        }"
    ),
};

impl Materials {
    /// Surfaces made of texels, under a drawn sky.
    pub fn pixels(gfx: &mut Graphics) -> Self {
        Self::build(gfx, &PIXELS)
    }

    /// Surfaces computed per pixel. Compiling these takes a moment, in browsers without WebGPU
    /// even seconds, so do it only when someone wants to see them.
    pub fn detailed(gfx: &mut Graphics) -> Self {
        Self::build(gfx, &DETAILED)
    }

    /// Compile a set.
    fn build(gfx: &mut Graphics, sources: &Sources) -> Self {
        let solid = MaterialDesc::new("solid", sources.solid).with_texture();
        let open = MaterialDesc::new("open", sources.open)
            .with_texture()
            .with_casts_shadows(false);
        let ground = MaterialDesc::new("ground", sources.ground).with_casts_shadows(false);
        let sky = MaterialDesc::new("sky", sources.sky).with_casts_shadows(false);

        Self {
            solid: gfx.create_material(&solid),
            open: gfx.create_material(&open),
            ground: gfx.create_material(&ground),
            sky: gfx.create_material(&sky),
        }
    }
}

// In browsers the toolkit has no shader compiler of its own.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use game_toolkit::prelude::wgpu::naga::front::wgsl;
    use game_toolkit::prelude::wgpu::naga::valid::{Capabilities, ValidationFlags, Validator};
    use game_toolkit::prelude::{MATERIAL_TEXTURE_WGSL, MATERIAL_WGSL};

    use super::*;

    /// Compile `own` the way the toolkit does, without a GPU.
    fn check(name: &str, own: &str, textured: bool) {
        let texture = if textured { MATERIAL_TEXTURE_WGSL } else { "" };
        let source = format!("{MATERIAL_WGSL}{texture}{own}");
        let module = match wgsl::parse_str(&source) {
            Ok(module) => module,
            Err(why) => panic!("{name}: {}", why.emit_to_string(&source)),
        };
        let mut validator = Validator::new(ValidationFlags::all(), Capabilities::empty());
        if let Err(why) = validator.validate(&module) {
            panic!("{name}: {}", why.emit_to_string(&source));
        }

        let has_fragment = module.entry_points.iter().any(|e| e.name == "fs_main");
        assert!(has_fragment, "{name} draws nothing");
    }

    /// Those of the detailed look are only compiled once someone asks for it, so a mistake in them
    /// would not even show at the start.
    #[test]
    fn all_shaders_compile() {
        check("blind", BLIND, false);
        for (look, sources) in [("pixels", PIXELS), ("detailed", DETAILED)] {
            check(&format!("{look} solid"), sources.solid, true);
            check(&format!("{look} open"), sources.open, true);
            check(&format!("{look} ground"), sources.ground, false);
            check(&format!("{look} sky"), sources.sky, false);
        }
    }
}
