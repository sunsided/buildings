//! A font of dots for signs, and the faces it is written on.
//!
//! The digits are those of the house number plates in `plate.wgsl`, three dots wide and five high. Letters
//! have the same height, Latin and Cyrillic; the few that need it are wider. The characters of Chinese and
//! Japanese signs need more dots, they are ten high: as high as digits written twice as large.

/// The height of a letter or digit, in dots.
pub(super) const HEIGHT: u32 = 5;

/// Each character with its rows of dots from the top, `#` for a dot. Some Cyrillic letters look like Latin
/// ones and are found by [`shape`] under those.
const GLYPHS: &[(char, &[&str])] = &[
    ('0', &["###", "#.#", "#.#", "#.#", "###"]),
    ('1', &[".#.", "##.", ".#.", ".#.", ".#."]),
    ('2', &["###", "..#", "###", "#..", "###"]),
    ('3', &["###", "..#", "###", "..#", "###"]),
    ('4', &["#.#", "#.#", "###", "..#", "..#"]),
    ('5', &["###", "#..", "###", "..#", "###"]),
    ('6', &["###", "#..", "###", "#.#", "###"]),
    ('7', &["###", "..#", "..#", "..#", "..#"]),
    ('8', &["###", "#.#", "###", "#.#", "###"]),
    ('9', &["###", "#.#", "###", "..#", "###"]),
    (' ', &["..", "..", "..", "..", ".."]),
    ('.', &[".", ".", ".", ".", "#"]),
    ('-', &["...", "...", "###", "...", "..."]),
    ('A', &[".#.", "#.#", "###", "#.#", "#.#"]),
    ('B', &["##.", "#.#", "##.", "#.#", "##."]),
    ('C', &[".##", "#..", "#..", "#..", ".##"]),
    ('D', &["##.", "#.#", "#.#", "#.#", "##."]),
    ('E', &["###", "#..", "##.", "#..", "###"]),
    ('F', &["###", "#..", "##.", "#..", "#.."]),
    ('G', &[".##", "#..", "#.#", "#.#", ".##"]),
    ('H', &["#.#", "#.#", "###", "#.#", "#.#"]),
    ('I', &["###", ".#.", ".#.", ".#.", "###"]),
    ('J', &["..#", "..#", "..#", "#.#", ".#."]),
    ('K', &["#.#", "#.#", "##.", "#.#", "#.#"]),
    ('L', &["#..", "#..", "#..", "#..", "###"]),
    ('M', &["#...#", "##.##", "#.#.#", "#...#", "#...#"]),
    ('N', &["#..#", "##.#", "#.##", "#..#", "#..#"]),
    ('O', &[".#.", "#.#", "#.#", "#.#", ".#."]),
    ('P', &["##.", "#.#", "##.", "#..", "#.."]),
    ('R', &["##.", "#.#", "##.", "#.#", "#.#"]),
    ('S', &[".##", "#..", ".#.", "..#", "##."]),
    ('T', &["###", ".#.", ".#.", ".#.", ".#."]),
    ('U', &["#.#", "#.#", "#.#", "#.#", "###"]),
    ('V', &["#.#", "#.#", "#.#", "#.#", ".#."]),
    ('W', &["#...#", "#...#", "#.#.#", "##.##", "#...#"]),
    ('X', &["#.#", "#.#", ".#.", "#.#", "#.#"]),
    ('Y', &["#.#", "#.#", ".#.", ".#.", ".#."]),
    ('Z', &["###", "..#", ".#.", "#..", "###"]),
    ('Б', &["###", "#..", "##.", "#.#", "##."]),
    ('Г', &["###", "#..", "#..", "#..", "#.."]),
    ('Д', &[".##.", ".#.#", ".#.#", "####", "#..#"]),
    ('Ж', &["#.#.#", "#.#.#", ".###.", "#.#.#", "#.#.#"]),
    ('З', &["##.", "..#", ".#.", "..#", "##."]),
    ('И', &["#..#", "#..#", "#.##", "##.#", "#..#"]),
    ('Л', &[".##", "#.#", "#.#", "#.#", "#.#"]),
    ('П', &["###", "#.#", "#.#", "#.#", "#.#"]),
    ('У', &["#.#", "#.#", ".##", "..#", "##."]),
    ('Ц', &["#.#.", "#.#.", "#.#.", "####", "...#"]),
    ('Ч', &["#.#", "#.#", ".##", "..#", "..#"]),
    ('Ш', &["#.#.#", "#.#.#", "#.#.#", "#.#.#", "#####"]),
    ('Ъ', &["##..", ".#..", ".##.", ".#.#", ".##."]),
    ('Ы', &["#...#", "#...#", "##..#", "#.#.#", "##..#"]),
    ('Ь', &["#..", "#..", "##.", "#.#", "##."]),
    ('Э', &["##.", "..#", ".##", "..#", "##."]),
    ('Ю', &["#..#.", "#.#.#", "###.#", "#.#.#", "#..#."]),
    ('Я', &[".##", "#.#", ".##", "#.#", "#.#"]),
    ('в', &["...", "##.", "##.", "#.#", "##."]),
    ('к', &["...", "#.#", "##.", "##.", "#.#"]),
    ('л', &["...", ".##", "#.#", "#.#", "#.#"]),
    ('у', &["...", "#.#", "#.#", ".##", "##."]),
    (
        '号',
        &[
            "..######..",
            "..#....#..",
            "..#....#..",
            "..######..",
            "..........",
            "##########",
            "...#......",
            "...#######",
            ".........#",
            "......###.",
        ],
    ),
    (
        '棟',
        &[
            ".#.....#....",
            ".#..########",
            "###..######.",
            ".#...#.#..#.",
            "###..######.",
            "#.#..#.#..#.",
            ".#...######.",
            ".#....###...",
            ".#...#.#.#..",
            ".#..#..#..#.",
        ],
    ),
    (
        '楼',
        &[
            ".#..#..#..#.",
            ".#...#.#.#..",
            "###.########",
            ".#....###...",
            "###..#.#.#..",
            "#.#....#....",
            ".#..########",
            ".#....#..#..",
            ".#.....##...",
            ".#...##..##.",
        ],
    ),
];

/// How Cyrillic letters that look like Latin ones are written.
const ALIKE: [(char, char); 13] = [
    ('А', 'A'),
    ('В', 'B'),
    ('Е', 'E'),
    ('К', 'K'),
    ('М', 'M'),
    ('Н', 'H'),
    ('О', 'O'),
    ('Р', 'P'),
    ('С', 'C'),
    ('Т', 'T'),
    ('Х', 'X'),
    ('І', 'I'),
    ('и', 'И'),
];

/// The rows of `c` from the top; `None` for a character the font does not have.
fn shape(c: char) -> Option<&'static [&'static str]> {
    let c = ALIKE
        .iter()
        .find(|(like, _)| *like == c)
        .map_or(c, |(_, is)| *is);
    let found = GLYPHS.iter().find(|(glyph, _)| *glyph == c);

    found.map(|(_, rows)| *rows)
}

/// The width of a character, in dots.
fn width(rows: &[&str]) -> u32 {
    rows.iter()
        .map(|row| row.len())
        .max()
        .map_or(0, super::count)
}

/// A texel of a face: sRGB colour, then 0 where there is nothing and else 1 plus how much of the light of
/// its lamp it gives off, up to 254.
pub(in crate::app::stage) type Texel = [u8; 4];

/// A texel that is not there.
pub(super) const HOLE: Texel = [0; 4];

/// The front of a sign, a texel per dot, row by row from the top left.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::app::stage) struct Face {
    /// Width and height, in dots.
    pub size: [u32; 2],
    /// Its texels.
    pub texels: Vec<Texel>,
}

impl Face {
    /// One of `size` dots, all `ground`.
    pub fn new(size: [u32; 2], ground: Texel) -> Self {
        Self {
            size,
            texels: vec![ground; (size[0] * size[1]) as usize],
        }
    }

    /// Paint the dot at `at`, if it is on the face.
    pub fn dot(&mut self, at: [u32; 2], texel: Texel) {
        let [x, y] = at;
        if x < self.size[0] && y < self.size[1] {
            self.texels[(y * self.size[0] + x) as usize] = texel;
        }
    }

    /// Paint the box from `low` to `high`, both included.
    pub fn fill(&mut self, low: [u32; 2], high: [u32; 2], texel: Texel) {
        for y in low[1]..=high[1] {
            for x in low[0]..=high[0] {
                self.dot([x, y], texel);
            }
        }
    }

    /// Write `text` with its top left at `at`, each dot `scale` dots large. Returns how wide it is.
    pub fn write(&mut self, at: [u32; 2], text: &str, scale: u32, ink: Texel) -> u32 {
        let mut x = at[0];
        for rows in text.chars().filter_map(shape) {
            for (y, row) in (0..).zip(rows.iter()) {
                let dots = (0..).zip(row.chars()).filter(|(_, c)| *c == '#');
                for (column, _) in dots {
                    let corner = [x + column * scale, at[1] + y * scale];
                    let far = corner.map(|c| c + scale - 1);
                    self.fill(corner, far, ink);
                }
            }

            x += (width(rows) + 1) * scale;
        }

        (x - at[0]).saturating_sub(scale)
    }

    /// The mean of its texels that are there, and whether all are.
    pub fn mean(&self) -> (Texel, bool) {
        let there = self.texels.iter().filter(|t| t[3] > 0);
        let (sum, count) = there.fold(([0_u32; 4], 0_u32), |(sum, count), texel| {
            let mut sum = sum;
            for (s, t) in sum.iter_mut().zip(texel) {
                *s += u32::from(*t);
            }

            (sum, count + 1)
        });
        let mean = sum.map(|s| u8::try_from(s / count.max(1)).unwrap_or(u8::MAX));

        (mean, count == super::count(self.texels.len()))
    }
}

/// How wide `text` is when written at `scale`, in dots.
pub(super) fn measure(text: &str, scale: u32) -> u32 {
    let widths = text
        .chars()
        .filter_map(shape)
        .map(|rows| (width(rows) + 1) * scale);

    widths.sum::<u32>().saturating_sub(scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The digits are the same as on the house number plates.
    #[test]
    fn digits_are_those_of_the_plates() {
        let shader = include_str!("../../plate.wgsl");
        let (_, rest) = shader.split_once("array<u32, 10>(").unwrap_or_default();
        let (rows, _) = rest.split_once(')').unwrap_or_default();
        let bits = rows.split(',').map(|hex| {
            let hex = hex.trim().trim_start_matches("0x").trim_end_matches('u');
            u32::from_str_radix(hex, 16).unwrap_or_default()
        });
        for (digit, bits) in ('0'..='9').zip(bits) {
            let rows = shape(digit).unwrap_or_default();
            for (y, row) in (0..).zip(rows) {
                for (x, c) in (0..).zip(row.chars()) {
                    assert_eq!(c == '#', (bits >> (y * 3 + x)) & 1 == 1, "{digit}");
                }
            }
        }
    }

    #[test]
    fn letters_have_the_height_of_digits_and_signs_of_asia_twice_that() {
        for (c, rows) in GLYPHS {
            let height = super::super::count(rows.len());
            let expected = if c.is_ascii() || !c.is_alphabetic() || ('А'..='я').contains(c) {
                HEIGHT
            } else {
                HEIGHT * 2
            };
            assert_eq!(height, expected, "{c}");
            assert!(
                rows.iter()
                    .all(|row| row.chars().all(|d| d == '#' || d == '.'))
            );
        }
        for (_, like) in ALIKE {
            assert!(shape(like).is_some(), "{like}");
        }
    }

    #[test]
    fn writing_takes_as_much_room_as_measured() {
        let ink = [0, 0, 0, 1];
        for (text, scale) in [
            ("ул. САДОВАЯ", 1),
            ("3号棟", 2),
            ("12", 3),
            ("SKOLAS IELA", 1),
        ] {
            let mut face = Face::new([200, 30], HOLE);
            let wide = face.write([1, 1], text, scale, ink);
            assert_eq!(wide, measure(text, scale), "{text}");
            let inked = (0..face.size[1]).flat_map(|y| (0..face.size[0]).map(move |x| [x, y]));
            let right = inked
                .filter(|[x, y]| face.texels[(y * 200 + x) as usize] == ink)
                .map(|[x, _]| x)
                .max();
            assert_eq!(right, Some(wide), "{text}");
        }
    }
}
