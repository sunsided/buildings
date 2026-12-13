//! Light, air and colours: what makes the same building look different from day to day.
//!
//! Each weather is a complete, fixed set of numbers. To try another look, add a weather rather
//! than changing one, so that pictures made earlier can be made again.

use game_toolkit::prelude::{Color, DirectionalLight, DirectionalShadow, Fog, Lights};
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

/// The numbers behind a weather.
struct Conditions {
    /// Brightness of the light from the sky.
    sky: f32,
    /// Colour of the light from the sky.
    sky_color: Color,
    /// Brightness of the sun.
    sun: f32,
    /// Colour of the sun.
    sun_color: Color,
    /// Height of the sun, relative to its distance in plan.
    sun_height: f32,
    /// How quickly things fade with distance.
    density: f32,
    /// What they fade to; also the colour of the horizon.
    haze: Color,
    /// Distance at which the land has faded completely, in metres.
    horizon: f32,
    /// Shades per colour channel in the coarse picture.
    shades: f32,
}

impl Weather {
    /// Every weather, in display order.
    pub const ALL: [Self; 2] = [Self::Hazy, Self::Clear];

    /// Display name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Hazy => "Hazy",
            Self::Clear => "Clear",
        }
    }

    /// Its numbers.
    const fn conditions(self) -> Conditions {
        match self {
            Self::Hazy => Conditions {
                sky: 0.62,
                sky_color: Color::hex(0xb4_c6d8),
                sun: 0.85,
                sun_color: Color::hex(0xff_e9c4),
                sun_height: 0.78,
                density: 0.0016,
                haze: Color::hex(0xc3_cfd2),
                // Beyond the edge of the land: it ends abruptly.
                horizon: 1.0e6,
                shades: 20.0,
            },
            Self::Clear => Conditions {
                sky: 0.60,
                sky_color: Color::hex(0xa6_c0e0),
                sun: 1.55,
                sun_color: Color::hex(0xff_e6b8),
                sun_height: 0.72,
                density: 0.0005,
                haze: Color::hex(0xbf_d3de),
                horizon: 680.0,
                shades: 30.0,
            },
        }
    }

    /// The colour of the horizon.
    pub const fn haze(self) -> Color {
        self.conditions().haze
    }

    /// Distance at which the land has faded completely, in metres.
    pub const fn horizon(self) -> f32 {
        self.conditions().horizon
    }

    /// Parameters of the shader that reduces the colours of the coarse picture.
    pub const fn dither(self) -> [f32; 4] {
        [self.conditions().shades, 0.0, 0.0, 0.0]
    }

    /// Daylight with the sun at `turn`, 0 to 1 once around the sky in plan. Shadows are cast
    /// within `focus`, a point and the radius around it.
    pub fn lights(self, turn: f32, focus: (Vec3, f32)) -> Lights {
        let around = Vec2::from_angle(turn * std::f32::consts::TAU);
        let (center, radius) = focus;
        let now = self.conditions();

        Lights {
            ambient: now.sky_color,
            ambient_intensity: now.sky,
            directional: Some(DirectionalLight {
                direction: [around.x, now.sun_height, around.y],
                color: now.sun_color,
                intensity: now.sun,
                shadow: Some(DirectionalShadow {
                    center: center.to_array(),
                    radius,
                }),
            }),
            fog: Some(Fog {
                color: now.haze,
                density: now.density,
                height: None,
            }),
            ..Lights::default()
        }
    }
}
