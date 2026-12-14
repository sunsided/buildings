//! Light, air and colours: what makes the same building look different from day to day.
//!
//! Each weather is a complete, fixed set of numbers. To try another look, add a weather rather
//! than changing one, so that pictures made earlier can be made again.

use game_toolkit::prelude::{
    Color, DirectionalLight, DirectionalShadow, Fog, HeightFog, Lights, PointLight,
};
use glam::{Vec2, Vec3};

/// The weathers to choose from.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum Weather {
    /// Milky air and soft light on a humid summer day: the program's first look.
    Hazy,
    /// Strong sun, deep shadows and a view to the horizon.
    #[default]
    Clear,
}

/// The time of day.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum Time {
    /// The sun is up.
    #[default]
    Day,
    /// Only the moon gives light, low above the roofs, and mist lies on the ground.
    Night,
}

impl Time {
    /// Day and night.
    pub const ALL: [Self; 2] = [Self::Day, Self::Night];

    /// Display name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Day => "Day",
            Self::Night => "Night",
        }
    }
}

/// The numbers behind a weather at some time of day.
#[derive(Clone)]
pub(super) struct Conditions {
    /// Brightness of the light from the sky.
    sky: f32,
    /// Colour of the light from the sky.
    sky_color: Color,
    /// Brightness of the sun, or the moon at night.
    sun: f32,
    /// Its colour.
    sun_color: Color,
    /// Its height, relative to its distance in plan.
    sun_height: f32,
    /// The largest radius with shadows that are still crisp enough, in metres: their map has the same
    /// number of texels for any. The faint ones at night may be softer.
    crisp: f32,
    /// How quickly things fade with distance.
    density: f32,
    /// What they fade to; also the colour of the horizon.
    haze: Color,
    /// Distance at which the land has faded completely, in metres.
    horizon: f32,
    /// Mist above the ground, if there is any.
    mist: Option<HeightFog>,
    /// Shades per colour channel in the coarse picture.
    shades: f32,
    /// Street lanterns are on.
    has_lanterns: bool,
}

impl Weather {
    /// A clear night. Its light is far brighter than that of a real moon, so that one finds the way
    /// outside without a lamp.
    const MOONLIGHT: Conditions = Conditions {
        sky: 0.17,
        sky_color: Color::hex(0x7c_94c8),
        sun: 0.30,
        sun_color: Color::hex(0xb4_caf2),
        sun_height: 0.46,
        crisp: 190.0,
        density: 0.0010,
        haze: Color::hex(0x20_2b3e),
        horizon: 520.0,
        mist: Some(HeightFog {
            base: 0.0,
            falloff: 1.1,
            density: 0.034,
        }),
        shades: 44.0,
        has_lanterns: true,
    };

    /// Every weather, in display order.
    pub const ALL: [Self; 2] = [Self::Hazy, Self::Clear];

    /// Display name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Hazy => "Hazy",
            Self::Clear => "Clear",
        }
    }

    /// Its numbers at `time`.
    pub const fn at(self, time: Time) -> Conditions {
        match (self, time) {
            (Self::Hazy, Time::Day) => Conditions {
                sky: 0.62,
                sky_color: Color::hex(0xb4_c6d8),
                sun: 0.85,
                sun_color: Color::hex(0xff_e9c4),
                sun_height: 0.78,
                crisp: 150.0,
                density: 0.0016,
                haze: Color::hex(0xc3_cfd2),
                // Beyond the edge of the land: it ends abruptly.
                horizon: 1.0e6,
                mist: None,
                shades: 20.0,
                has_lanterns: false,
            },
            (Self::Clear, Time::Day) => Conditions {
                sky: 0.60,
                sky_color: Color::hex(0xa6_c0e0),
                sun: 1.55,
                sun_color: Color::hex(0xff_e6b8),
                sun_height: 0.72,
                crisp: 150.0,
                density: 0.0005,
                haze: Color::hex(0xbf_d3de),
                horizon: 680.0,
                mist: None,
                shades: 30.0,
                has_lanterns: false,
            },
            (Self::Hazy, Time::Night) => Conditions {
                density: 0.0026,
                haze: Color::hex(0x2b_3442),
                mist: Some(HeightFog {
                    base: 0.0,
                    falloff: 2.2,
                    density: 0.055,
                }),
                ..Self::MOONLIGHT
            },
            (Self::Clear, Time::Night) => Self::MOONLIGHT,
        }
    }
}

impl Conditions {
    /// The colour of the horizon.
    pub const fn haze(&self) -> Color {
        self.haze
    }

    /// Whether street lanterns are on.
    pub const fn has_lanterns(&self) -> bool {
        self.has_lanterns
    }

    /// Distance at which the land has faded completely, in metres.
    pub const fn horizon(&self) -> f32 {
        self.horizon
    }

    /// Height of the sun or moon, relative to its distance in plan.
    pub const fn sun_height(&self) -> f32 {
        self.sun_height
    }

    /// The largest radius with shadows that are still crisp enough, in metres.
    pub const fn crisp(&self) -> f32 {
        self.crisp
    }

    /// Parameters of the shader that reduces the colours of the coarse picture.
    pub const fn dither(&self) -> [f32; 4] {
        [self.shades, 0.0, 0.0, 0.0]
    }

    /// The direction towards the sun or moon at `turn`, 0 to 1 once around the sky in plan.
    pub fn toward(&self, turn: f32) -> Vec3 {
        let around = Vec2::from_angle(turn * std::f32::consts::TAU);

        Vec3::new(around.x, self.sun_height, around.y).normalize()
    }

    /// The light with the sun or moon at `turn`, 0 to 1 once around the sky in plan. Shadows are cast
    /// within `focus`, a point and the radius around it. `lamp` is where a flashlight is and a point
    /// it shines at; `lamp.wgsl` makes it out of two lights that are dark themselves.
    pub fn lights(&self, turn: f32, focus: (Vec3, f32), lamp: Option<[Vec3; 2]>) -> Lights {
        let (center, radius) = focus;
        let points = lamp.into_iter().flatten().map(|place| PointLight {
            position: place.to_array(),
            color: Color::BLACK,
            intensity: 0.0,
            range: 1.0,
            shadow: None,
        });

        Lights {
            ambient: self.sky_color,
            ambient_intensity: self.sky,
            directional: Some(DirectionalLight {
                direction: self.toward(turn).to_array(),
                color: self.sun_color,
                intensity: self.sun,
                shadow: Some(DirectionalShadow {
                    center: center.to_array(),
                    radius,
                }),
            }),
            fog: Some(Fog {
                color: self.haze,
                density: self.density,
                height: self.mist,
            }),
            points: points.collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shaders take it for night if less blue light than this comes from the sky.
    const DARK: f32 = 0.15;

    #[test]
    fn shaders_see_night_when_lanterns_are_on() {
        for weather in Weather::ALL {
            for time in Time::ALL {
                let conditions = weather.at(time);
                let blue = conditions.sky_color.b;
                let light = ((blue + 0.055) / 1.055).powf(2.4) * conditions.sky;

                assert_eq!(
                    light < DARK,
                    conditions.has_lanterns,
                    "{weather:?} {time:?}"
                );
            }
        }
    }

    #[test]
    fn shaders_agree_on_night() {
        for shader in [
            include_str!("night.wgsl"),
            include_str!("lamps.wgsl"),
            include_str!("halo.wgsl"),
            include_str!("glow.wgsl"),
            include_str!("insects.wgsl"),
            include_str!("lantern.wgsl"),
        ] {
            let comparisons = ["<", ">="].map(|sign| format!("scene.ambient.b {sign} {DARK}"));
            let count = |text: &String| shader.matches(text.as_str()).count();
            let known: usize = comparisons.iter().map(count).sum();

            assert!(known > 0);
            assert_eq!(known, shader.matches("scene.ambient.b").count(), "{shader}");
        }
    }
}
