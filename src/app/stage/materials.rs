//! The shaders things are drawn with, one set per kind of look.

use game_toolkit::prelude::{Graphics, MaterialDesc, MaterialId};

use crate::paint::palette::Ramp;
use crate::paint::{OPEN, Rgb, part};
use crate::spec::Look;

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

/// What the surface shaders of the detailed look share, with one more file.
macro_rules! detail {
    ($own:literal) => {
        concat!(
            include_str!("../noise.wgsl"),
            include_str!("../sky_fine.wgsl"),
            include_str!("../detail.wgsl"),
            include_str!($own)
        )
    };
}

/// The same for buildings with meshes of their own.
macro_rules! detail_own {
    ($own:literal) => {
        concat!(
            include_str!("../rooms.wgsl"),
            include_str!("../lamps.wgsl"),
            include_str!("../pattern.wgsl"),
            include_str!("../night.wgsl"),
            include_str!("../lamp.wgsl"),
            include_str!("../detail_own.wgsl"),
            detail!($own)
        )
    };
}

/// Keeps the sun out of closed windows.
pub(super) const BLIND: &str = concat!(
    include_str!("../rooms.wgsl"),
    include_str!("../lamps.wgsl"),
    include_str!("../blind.wgsl")
);

/// The same for parts that many buildings share.
const PART_BLIND: &str = concat!(
    include_str!("../closed.wgsl"),
    include_str!("../lamps.wgsl"),
    include_str!("../blind.wgsl")
);

/// Houses far away.
pub(super) const FAR: &str = concat!(
    include_str!("../lamps.wgsl"),
    include_str!("../pattern.wgsl"),
    include_str!("../far.wgsl")
);

/// Street lanterns.
pub(super) const LANTERN: &str = concat!(
    include_str!("../pattern.wgsl"),
    include_str!("../lantern.wgsl")
);

/// House number plates.
pub(super) const PLATE: &str = concat!(
    include_str!("../lamps.wgsl"),
    include_str!("../pattern.wgsl"),
    include_str!("../plate.wgsl")
);

/// Dust in rooms.
pub(super) const DUST: &str = concat!(
    include_str!("../night.wgsl"),
    include_str!("../lamp.wgsl"),
    include_str!("../speck.wgsl"),
    include_str!("../dust.wgsl")
);

/// Insects around lanterns.
pub(super) const INSECTS: &str = concat!(
    include_str!("../speck.wgsl"),
    include_str!("../insects.wgsl")
);

/// The light in the air around lanterns.
pub(super) const HALO: &str = concat!(include_str!("../speck.wgsl"), include_str!("../halo.wgsl"));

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
    include_str!("../lamps.wgsl"),
    include_str!("../pattern.wgsl"),
    include_str!("../night.wgsl"),
    include_str!("../lamp.wgsl"),
    include_str!("../own.wgsl"),
    include_str!("../surface.wgsl")
);

/// Surfaces made of texels, under a drawn sky.
const PIXELS: Sources = Sources {
    solid: PAINTED,
    open: PAINTED,
    ground: concat!(
        include_str!("../street.wgsl"),
        include_str!("../lamp.wgsl"),
        include_str!("../glow.wgsl"),
        include_str!("../ground.wgsl")
    ),
    sky: concat!(include_str!("../night.wgsl"), include_str!("../sky.wgsl")),
};

/// Everything computed per pixel.
const DETAILED: Sources = Sources {
    solid: detail_own!("../detail_solid.wgsl"),
    open: detail_own!("../detail_open.wgsl"),
    ground: concat!(
        include_str!("../noise.wgsl"),
        include_str!("../street.wgsl"),
        include_str!("../lamp.wgsl"),
        include_str!("../glow.wgsl"),
        include_str!("../ground_fine.wgsl")
    ),
    sky: concat!(
        include_str!("../night.wgsl"),
        include_str!("../noise.wgsl"),
        include_str!("../sky_fine.wgsl"),
        "@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
            let dir = normalize(in.world - scene.eye_time.xyz);
            // At night there are too few shades for an even glow: grains hide the steps.
            let grain = (hash_cell(in.clip.xy).x - 0.5) * 0.0016 * night();
            let color = sky_fine(dir, 6, length(fwidth(dir)) * 0.6) + grain;
            return vec4<f32>(color * daylight(in.params.x), 1.0);
        }"
    ),
};

/// The sources for solid and open surfaces of parts that copies bring their own colours to.
fn part_sources(look: Look) -> [String; 2] {
    let ramps = part::ramps();
    let shades = ramps.iter().flat_map(Ramp::shades);
    let colours: Vec<String> = shades
        .map(|Rgb(rgb)| {
            let [r, g, b] = rgb.map(linear);
            format!("vec3<f32>({r:.6}, {g:.6}, {b:.6})")
        })
        .collect();
    let palette = format!(
        "const OPEN: i32 = {OPEN};\nconst RAMPS = array({});\n",
        colours.join(", ")
    );
    let shared = [
        &palette,
        include_str!("../closed.wgsl"),
        include_str!("../lamps.wgsl"),
        include_str!("../pattern.wgsl"),
        include_str!("../night.wgsl"),
        include_str!("../lamp.wgsl"),
    ]
    .concat();
    if look == Look::Detailed {
        let detail = detail!("../detail_kit.wgsl");
        return [
            include_str!("../detail_solid.wgsl"),
            include_str!("../detail_open.wgsl"),
        ]
        .map(|own| [&shared, detail, own].concat());
    }

    let painted = [
        &shared,
        include_str!("../kit.wgsl"),
        include_str!("../surface.wgsl"),
    ]
    .concat();
    [painted.clone(), painted]
}

/// The light that an sRGB component stands for.
fn linear(component: u8) -> f32 {
    let c = f32::from(component) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// The materials of parts that many buildings share.
#[derive(Copy, Clone, Debug)]
pub(super) struct Parts {
    /// Solid surfaces.
    pub solid: MaterialId,
    /// Windows and railings, which cast no shadows.
    pub open: MaterialId,
    /// Only casts the shadows of windows.
    pub blind: MaterialId,
}

impl Parts {
    /// Compile them for `look`.
    pub fn new(gfx: &mut Graphics, look: Look) -> Self {
        let [solid, open] = part_sources(look);
        let solid = MaterialDesc::new("part solid", &solid).with_texture();
        let open = MaterialDesc::new("part open", &open)
            .with_texture()
            .with_casts_shadows(false);

        Self {
            solid: gfx.create_material(&solid),
            open: gfx.create_material(&open),
            blind: gfx.create_material(&MaterialDesc::new("part blind", PART_BLIND)),
        }
    }
}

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
        let ground = MaterialDesc::new("ground", sources.ground)
            .with_texture()
            .with_casts_shadows(false);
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
        check("lantern", LANTERN, false);
        check("plate", PLATE, false);
        check("part blind", PART_BLIND, false);
        check("far", FAR, true);
        check("dust", DUST, false);
        check("insects", INSECTS, false);
        check("halo", HALO, false);
        for look in [Look::Painted, Look::Detailed] {
            for source in part_sources(look) {
                check(&format!("part {look:?}"), &source, true);
            }
        }
        for (look, sources) in [("pixels", PIXELS), ("detailed", DETAILED)] {
            check(&format!("{look} solid"), sources.solid, true);
            check(&format!("{look} open"), sources.open, true);
            check(&format!("{look} ground"), sources.ground, true);
            check(&format!("{look} sky"), sources.sky, false);
        }
    }
}
