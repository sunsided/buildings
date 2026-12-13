//! What the user can choose, and how a start state is given: on the command line or in the
//! page's address, as `name=value` pairs.

use super::weather::Weather;
use crate::spec::{Kind, Look, Spec};

/// The state of all controls.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(super) struct Options {
    /// The building.
    pub spec: Spec,
    /// How it is drawn.
    pub look: Look,
    /// Large pixels and few colours. Without a choice, whatever suits the look.
    pub coarse: bool,
    /// Light and air.
    pub weather: Weather,
    /// Where the sun stands, 0 to 1 around the sky.
    pub sun: f32,
    /// On foot rather than flying around.
    pub walking: bool,
    /// The panel is open.
    pub panel: bool,
    /// Where one looks from at the start: yaw and pitch in degrees, then the distance in metres.
    pub view: [f32; 3],
    /// Where one starts walking: `x`, `y` and `z` in building units.
    pub at: Option<[f32; 3]>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            spec: Spec::default(),
            look: Look::default(),
            coarse: true,
            weather: Weather::default(),
            sun: 0.62,
            walking: false,
            panel: true,
            view: [32.0, 16.0, 62.0],
            at: None,
        }
    }
}

impl Options {
    /// The defaults, changed by what the program was started with. Example:
    /// `seed=5 look=voxel view=200,10,40`.
    pub fn from_start() -> Self {
        Self::parse(&start_text())
    }

    /// The defaults, changed by the pairs in `text`.
    fn parse(text: &str) -> Self {
        let mut options = Self::default();
        let mut coarse = None;
        for pair in text.split(['&', ' ']).filter_map(|p| p.split_once('=')) {
            if options.set(pair.0, pair.1).is_none() {
                log::warn!("ignoring start option {}={}", pair.0, pair.1);
            }
            if pair.0 == "coarse" {
                coarse = Some(options.coarse);
            }
        }
        options.coarse = coarse.unwrap_or(options.look != Look::Detailed);

        options
    }

    /// Set one option; `None` if there is no such option or value.
    fn set(&mut self, name: &str, value: &str) -> Option<()> {
        match name {
            "type" => {
                let same = |k: &Kind| k.name().eq_ignore_ascii_case(value);
                self.spec.kind = Kind::ALL.into_iter().find(same)?;
            }
            "seed" => self.spec.seed = value.parse().ok()?,
            "sections" => self.spec.sections = value.parse::<i32>().ok()?.clamp(1, 8),
            "look" => {
                self.look = match value {
                    "painted" => Look::Painted,
                    "detailed" => Look::Detailed,
                    "voxel" => Look::Voxel,
                    _ => return None,
                };
            }
            "coarse" => self.coarse = value == "1",
            "weather" => {
                let same = |w: &Weather| w.name().eq_ignore_ascii_case(value);
                self.weather = Weather::ALL.into_iter().find(same)?;
            }
            "sun" => self.sun = number(value)?.rem_euclid(1.0),
            "walk" => self.walking = value == "1",
            "panel" => self.panel = value == "1",
            "view" => self.view = triple(value)?,
            "at" => self.at = Some(triple(value)?),
            _ => return None,
        }

        Some(())
    }
}

/// A finite number.
fn number(text: &str) -> Option<f32> {
    text.parse().ok().filter(|n: &f32| n.is_finite())
}

/// Three numbers separated by commas.
fn triple(text: &str) -> Option<[f32; 3]> {
    let numbers: Option<Vec<f32>> = text.split(',').map(number).collect();
    numbers?.try_into().ok()
}

/// The command line.
#[cfg(not(target_arch = "wasm32"))]
fn start_text() -> String {
    std::env::args().skip(1).collect::<Vec<_>>().join(" ")
}

/// The query part of the page's address.
#[cfg(target_arch = "wasm32")]
fn start_text() -> String {
    let query = web_sys::window().and_then(|w| w.location().search().ok());
    query.unwrap_or_default().trim_start_matches('?').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_checked() {
        let mut options = Options::default();

        assert_eq!(options.set("view", "10,-5,30"), Some(()));
        assert_eq!(options.view, [10.0, -5.0, 30.0]);
        assert_eq!(options.set("view", "10,30"), None);
        assert_eq!(options.set("weather", "hazy"), Some(()));
        assert_eq!(options.weather, Weather::Hazy);
        assert_eq!(options.set("sun", "inf"), None);
        assert_eq!(options.set("sections", "900"), Some(()));
        assert_eq!(options.spec.sections, 8);
    }

    #[test]
    fn the_look_decides_how_coarse_only_if_nobody_does() {
        for (text, coarse) in [
            ("", true),
            ("look=detailed", false),
            ("coarse=1&look=detailed", true),
            ("coarse=0 look=painted", false),
        ] {
            assert_eq!(Options::parse(text).coarse, coarse, "{text}");
        }
    }
}
