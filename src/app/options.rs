//! What the user can choose, and how a start state is given: on the command line or in the
//! page's address, as `name=value` pairs.

use super::weather::{Time, Weather};
use crate::spec::{Kind, Look, Spec, Wear};

/// The state of all controls.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a switch of its own, in the panel or at the start"
)]
#[derive(Copy, Clone, Debug, PartialEq)]
pub(super) struct Options {
    /// The building.
    pub spec: Spec,
    /// How it is drawn: detailed at the start.
    pub look: Look,
    /// Large pixels and few colours. Without a choice, whatever suits the look.
    pub coarse: bool,
    /// Light and air.
    pub weather: Weather,
    /// Day or night.
    pub time: Time,
    /// Where the sun or moon stands, 0 to 1 around the sky.
    pub sun: f32,
    /// On foot rather than flying around.
    pub walking: bool,
    /// The panel is open.
    pub panel: bool,
    /// Where one looks from at the start: yaw and pitch in degrees, then the distance in metres.
    /// Without a choice, from where the whole building is in view.
    pub view: Option<[f32; 3]>,
    /// The seed of the city around the building; 0 for a single one.
    pub city: u32,
    /// Where one starts walking: `x`, `y` and `z` in building units.
    pub at: Option<[f32; 3]>,
    /// Corners and the foot of walls get less light from all around.
    pub occlusion: bool,
    /// Fly through the city for so many seconds, report how fast frames were and quit.
    pub tour: Option<f32>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            spec: Spec::default(),
            look: Look::Detailed,
            coarse: false,
            weather: Weather::default(),
            time: Time::default(),
            sun: 0.62,
            walking: false,
            panel: true,
            view: None,
            city: 0,
            at: None,
            occlusion: true,
            tour: None,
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
        let mut sections = None;
        for pair in text.split(['&', ' ']).filter_map(|p| p.split_once('=')) {
            let pair = (pair.0, &*decoded(pair.1));
            if options.set(pair.0, pair.1).is_none() {
                log::warn!("ignoring start option {}={}", pair.0, pair.1);
                continue;
            }

            if pair.0 == "coarse" {
                coarse = Some(options.coarse);
            }
            if pair.0 == "sections" {
                sections = Some(options.spec.sections);
            }
        }
        options.coarse = coarse.unwrap_or(options.look != Look::Detailed);
        options.spec = Spec {
            sections: sections.unwrap_or(options.spec.kind.usual_sections()),
            ..options.spec
        }
        .valid();

        options
    }

    /// Set one option; `None` if there is no such option or value.
    fn set(&mut self, name: &str, value: &str) -> Option<()> {
        match name {
            "type" => {
                let same = |k: &Kind| plain(k.name()) == plain(value);
                self.spec.kind = Kind::ALL.into_iter().find(same)?;
            }
            "seed" => self.spec.seed = value.parse().ok()?,
            "sections" => self.spec.sections = value.parse().ok()?,
            "look" => {
                self.look = match value {
                    "painted" => Look::Painted,
                    "detailed" => Look::Detailed,
                    "voxel" => Look::Voxel,
                    _ => return None,
                };
            }
            "coarse" => self.coarse = switch(value)?,
            "wear" => {
                let same = |w: &Wear| w.name().eq_ignore_ascii_case(value);
                self.spec.wear = Wear::ALL.into_iter().find(same)?;
            }
            "weather" => {
                let same = |w: &Weather| w.name().eq_ignore_ascii_case(value);
                self.weather = Weather::ALL.into_iter().find(same)?;
            }
            "time" => {
                let same = |t: &Time| t.name().eq_ignore_ascii_case(value);
                self.time = Time::ALL.into_iter().find(same)?;
            }
            "sun" => self.sun = number(value)?.rem_euclid(1.0),
            "walk" => self.walking = switch(value)?,
            "panel" => self.panel = switch(value)?,
            "city" => self.city = value.parse().ok()?,
            "view" => self.view = Some(triple(value)?),
            "at" => self.at = Some(triple(value)?),
            "ao" => self.occlusion = switch(value)?,
            "tour" => self.tour = Some(number(value).filter(|s| *s > 0.0)?),
            _ => return None,
        }

        Some(())
    }
}

/// `value` as a browser sent it in an address: `%20` and `+` for a space, and so on.
fn decoded(value: &str) -> String {
    let mut bytes = Vec::with_capacity(value.len());
    let mut rest = value.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        let hex = after
            .get(..2)
            .filter(|h| h.iter().all(u8::is_ascii_hexdigit));
        let hex = hex.and_then(|h| u8::from_str_radix(str::from_utf8(h).ok()?, 16).ok());
        match (byte, hex) {
            (b'%', Some(code)) => {
                bytes.push(code);
                rest = &after[2..];
                continue;
            }
            (b'+', _) => bytes.push(b' '),
            _ => bytes.push(byte),
        }

        rest = after;
    }

    String::from_utf8_lossy(&bytes).into_owned()
}

/// Only the letters and digits of a name, all small: `WBS 70` may be given as `wbs70`.
fn plain(name: &str) -> String {
    let letters = name.chars().filter(char::is_ascii_alphanumeric);
    letters.map(|c| c.to_ascii_lowercase()).collect()
}

/// Whether something is on: `1` or `0`.
fn switch(text: &str) -> Option<bool> {
    match text {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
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

/// Whether the one in front of the screen asked the system for less motion. Nothing should flicker then.
#[cfg(target_arch = "wasm32")]
pub(super) fn is_calm() -> bool {
    /// Asked once, as that takes time.
    static CALM: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

    *CALM.get_or_init(|| {
        let query = "(prefers-reduced-motion: reduce)";
        let answer = web_sys::window().and_then(|w| w.match_media(query).ok().flatten());

        answer.is_some_and(|answer| answer.matches())
    })
}

/// The same; only browsers can tell.
#[cfg(not(target_arch = "wasm32"))]
pub(super) const fn is_calm() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Names as a browser writes them into an address are found.
    #[test]
    fn addresses_are_decoded() {
        assert_eq!(decoded("WBS%2070"), "WBS 70");
        assert_eq!(decoded("a+b%"), "a b%");
        assert_eq!(decoded("%zz%e2%80%93"), "%zz\u{2013}");
        assert_eq!(Options::parse("type=WBS%2070").spec.kind, Kind::Wbs70);
    }

    #[test]
    fn options_are_checked() {
        let mut options = Options::default();

        assert_eq!(options.set("view", "10,-5,30"), Some(()));
        assert_eq!(options.view, Some([10.0, -5.0, 30.0]));
        assert_eq!(options.set("view", "10,30"), None);
        assert_eq!(options.set("weather", "hazy"), Some(()));
        assert_eq!(options.weather, Weather::Hazy);
        assert_eq!(options.set("wear", "new"), Some(()));
        assert_eq!(options.spec.wear, Wear::New);
        assert_eq!(options.set("wear", "spotless"), None);
        assert_eq!(options.set("sun", "inf"), None);
        assert_eq!(options.set("walk", "1"), Some(()));
        assert_eq!(options.set("walk", "true"), None);
        assert!(options.walking);
    }

    #[test]
    fn the_time_is_day_or_night() {
        assert_eq!(Options::parse("").time, Time::Day);
        assert_eq!(Options::parse("time=night").time, Time::Night);
        assert_eq!(Options::parse("time=noon").time, Time::Day);
    }

    #[test]
    fn a_city_has_a_seed() {
        assert_eq!(Options::parse("").city, 0);
        assert_eq!(Options::parse("city=25").city, 25);
        assert_eq!(Options::parse("city=here").city, 0);
    }

    #[test]
    fn a_type_decides_how_many_sections_there_can_be() {
        for (text, kind, sections) in [
            ("", Kind::Kt, 2),
            ("sections=900", Kind::Kt, 8),
            ("sections=2&type=wbs70", Kind::Wbs70, 2),
            ("type=RingHouse&sections=3", Kind::RingHouse, 26),
            ("type=Falowiec", Kind::Falowiec, 5),
            ("type=Falowiec&sections=many", Kind::Falowiec, 5),
            ("type=schlangenbaderstr", Kind::Schlangenbader, 2),
        ] {
            let spec = Options::parse(text).spec;
            assert_eq!((spec.kind, spec.sections), (kind, sections), "{text}");
        }
    }

    #[test]
    fn the_look_decides_how_coarse_only_if_nobody_does() {
        for (text, coarse) in [
            ("", false),
            ("look=painted", true),
            ("look=detailed", false),
            ("coarse=1&look=detailed", true),
            ("coarse=0 look=painted", false),
            ("look=detailed&coarse=no", false),
        ] {
            assert_eq!(Options::parse(text).coarse, coarse, "{text}");
        }
    }
}
