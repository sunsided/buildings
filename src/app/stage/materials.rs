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
            include_str!("../shadow.wgsl"),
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
            include_str!("../behind.wgsl"),
            include_str!("../detail_own.wgsl"),
            detail!($own)
        )
    };
}

/// Keeps the sun out of closed windows.
pub(super) const BLIND: &str = concat!(
    include_str!("../rooms.wgsl"),
    include_str!("../lamps.wgsl"),
    include_str!("../pattern.wgsl"),
    include_str!("../blind.wgsl")
);

/// The same for parts that many buildings share.
const PART_BLIND: &str = concat!(
    include_str!("../closed.wgsl"),
    include_str!("../lamps.wgsl"),
    include_str!("../blind.wgsl")
);

/// Parts that houses in front hide: they only cast shadows.
const PART_UNSEEN: &str = concat!(
    include_str!("../shadow.wgsl"),
    include_str!("../unseen.wgsl")
);

/// Houses far away.
pub(super) const FAR: &str = concat!(
    include_str!("../lamps.wgsl"),
    include_str!("../pattern.wgsl"),
    include_str!("../night.wgsl"),
    include_str!("../behind.wgsl"),
    include_str!("../far.wgsl")
);

/// Street lanterns.
pub(super) const LANTERN: &str = concat!(
    include_str!("../pattern.wgsl"),
    include_str!("../lantern.wgsl")
);

/// Aerials far away, see `aerials.rs`.
pub(super) const AERIAL: &str = include_str!("../aerial.wgsl");

/// House number plates.
pub(super) const PLATE: &str = concat!(
    include_str!("../lamps.wgsl"),
    include_str!("../pattern.wgsl"),
    include_str!("../plate.wgsl")
);

/// Lamps and signs on houses, see `fittings.rs`.
pub(super) const FITTING: &str = concat!(
    include_str!("../lamps.wgsl"),
    include_str!("../pattern.wgsl"),
    include_str!("../fitting.wgsl")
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
    include_str!("../behind.wgsl"),
    include_str!("../own.wgsl"),
    include_str!("../shadow.wgsl"),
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
            let color = sky_fine(dir, 6, length(fwidth(dir)) * in.params.y * 0.6) + grain;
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
        include_str!("../behind.wgsl"),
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
        include_str!("../shadow.wgsl"),
        include_str!("../surface.wgsl"),
    ]
    .concat();
    [painted.clone(), painted]
}

/// A material whose vertex shader leaves everything in place, or moves it only along the light while
/// shadows are drawn. So areas with shadows can leave out what is not in them.
pub(super) fn still<'a>(label: &'a str, wgsl: &'a str) -> MaterialDesc<'a> {
    MaterialDesc::new(label, wgsl).with_vertex_reach(0.0)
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
    /// Only casts the shadows of solid surfaces, for parts that houses in front hide.
    pub unseen: MaterialId,
}

impl Parts {
    /// Compile them for `look`.
    pub fn new(gfx: &mut Graphics, look: Look) -> Self {
        let [solid, open] = part_sources(look);
        let solid = still("part solid", &solid).with_texture();
        let open = MaterialDesc::new("part open", &open)
            .with_texture()
            .with_casts_shadows(false);

        Self {
            solid: gfx.create_material(&solid),
            open: gfx.create_material(&open),
            blind: gfx.create_material(&still("part blind", PART_BLIND)),
            unseen: gfx.create_material(&still("part unseen", PART_UNSEEN)),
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
        let solid = still("solid", sources.solid).with_texture();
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
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    use std::time::Duration;

    use game_toolkit::prelude::wgpu::naga::front::wgsl;
    use game_toolkit::prelude::wgpu::naga::valid::{Capabilities, ValidationFlags, Validator};
    use game_toolkit::prelude::{MATERIAL_TEXTURE_WGSL, MATERIAL_WGSL, SCENE_WGSL};

    use super::*;

    /// All shaders by name, as the toolkit compiles them.
    fn shaders() -> Vec<(String, String)> {
        let plain = [
            ("blind", BLIND),
            ("lantern", LANTERN),
            ("aerial", AERIAL),
            ("plate", PLATE),
            ("part blind", PART_BLIND),
            ("part unseen", PART_UNSEEN),
            ("dust", DUST),
            ("insects", INSECTS),
            ("halo", HALO),
            ("pixels sky", PIXELS.sky),
            ("detailed sky", DETAILED.sky),
        ];
        let textured = [
            ("far", FAR),
            ("fitting", FITTING),
            ("pixels solid", PIXELS.solid),
            ("pixels open", PIXELS.open),
            ("pixels ground", PIXELS.ground),
            ("detailed solid", DETAILED.solid),
            ("detailed open", DETAILED.open),
            ("detailed ground", DETAILED.ground),
        ];
        let plain = plain.map(|(name, own)| (name.to_owned(), format!("{MATERIAL_WGSL}{own}")));
        let textured = textured.map(|(name, own)| (name.to_owned(), own.to_owned()));
        let parts = [Look::Painted, Look::Detailed]
            .into_iter()
            .flat_map(|look| part_sources(look).map(|source| (format!("part {look:?}"), source)));
        let textured = textured.into_iter().chain(parts).map(|(name, own)| {
            let source = format!("{MATERIAL_WGSL}{MATERIAL_TEXTURE_WGSL}{own}");
            (name, source)
        });

        // These come with their own pipelines, so without the toolkit's part.
        let steady = (
            "steady".to_owned(),
            include_str!("../steady.wgsl").to_owned(),
        );
        let occlusion = format!("{SCENE_WGSL}{}", include_str!("../occlusion.wgsl"));
        let occlusion = ("occlusion".to_owned(), occlusion);
        let own = [steady, occlusion];
        plain.into_iter().chain(textured).chain(own).collect()
    }

    /// Those of the detailed look are only compiled once someone asks for it, so a mistake in them
    /// would not even show at the start.
    #[test]
    fn all_shaders_compile() {
        for (name, source) in shaders() {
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
    }

    /// Chrome is stricter than the compiler used above. Without a canvas it needs no GPU for this.
    #[test]
    #[ignore = "needs Google Chrome"]
    fn chrome_accepts_all_shaders() {
        /// Logs the errors in the shaders of the page, and a last line when it is done.
        const SCRIPT: &str = r#"<script type="module">
            setTimeout(() => console.log("SHADERS DONE: too late"), 60000);
            try {
                const device = await (await navigator.gpu.requestAdapter()).requestDevice();
                let count = 0;
                for (const shader of document.querySelectorAll("[title]")) {
                    const module = device.createShaderModule({ code: shader.textContent });
                    for (const found of (await module.getCompilationInfo()).messages) {
                        if (found.type == "error") console.log(`SHADERS ${shader.title}: ${found.message}`);
                    }
                    count++;
                }
                console.log(`SHADERS DONE: ${count}`);
            } catch (error) {
                console.log(`SHADERS DONE: ${error}`);
            }
        </script>"#;
        let shaders = shaders();
        let sources = shaders.iter().map(|(name, source)| {
            format!("<script type=\"text/plain\" title=\"{name}\">{source}</script>")
        });
        let dir = std::env::temp_dir().join(format!("shaders-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a place for the page");
        let page = dir.join("index.html");
        std::fs::write(&page, sources.collect::<String>() + SCRIPT).expect("the page");

        let mut chrome = Command::new("google-chrome")
            .args([
                "--headless=new",
                "--no-first-run",
                "--enable-logging=stderr",
            ])
            .args(["--enable-unsafe-webgpu", "--use-webgpu-adapter=swiftshader"])
            // Chrome 159 and later offer SwiftShader to WebGPU only with this.
            .arg("--enable-unsafe-swiftshader")
            .arg(format!("--user-data-dir={}", dir.join("profile").display()))
            .arg(format!("file://{}", page.display()))
            .stderr(Stdio::piped())
            .spawn()
            .expect("Google Chrome");
        let log = BufReader::new(chrome.stderr.take().expect("its log"));
        let mut found = Vec::new();
        for line in log.lines().map_while(Result::ok) {
            if let Some((_, text)) = line.split_once("\"SHADERS ") {
                let text = text
                    .rsplit_once("\", source")
                    .map_or(text, |(text, _)| text);
                found.push(text.to_owned());
                if text.starts_with("DONE") {
                    break;
                }
            }
        }
        chrome.kill().expect("Chrome ends");
        chrome.wait().expect("Chrome ends");
        // Its other processes may go on writing there for a moment.
        let is_gone = || {
            std::thread::sleep(Duration::from_millis(50));
            std::fs::remove_dir_all(&dir).is_ok()
        };
        assert!((0..40).any(|_| is_gone()), "{} is left", dir.display());

        assert_eq!(found, [format!("DONE: {}", shaders.len())]);
    }
}
