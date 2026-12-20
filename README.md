# Microdistrict

[![Built with game-toolkit](https://img.shields.io/badge/built%20with-game--toolkit-ffb85c)](https://game-toolkit.dev/)

> 🇺🇦 **Support Ukraine:** the first two building types here come from Kyiv, and homes like them are being destroyed by Russia's war. You can [donate through UNITED24](https://u24.gov.ua/donate), the official fundraising platform of Ukraine, or [read the stories of destroyed apartment buildings](https://u24.gov.ua/rebuild).

A generator for socialist-era mass housing, and some of its relatives elsewhere, in pixel-art 3D. Pick a type and a house number (that's the seed), and you get a building with stairwells, lifts, flats and somebody's questionable balcony glazing, and you can walk through all of it. Or let it build an endless city of them and get lost between the blocks, preferably at night.

**[Run it in the browser](https://sunsided.github.io/buildings/)**, or go [straight into the city at night](https://sunsided.github.io/buildings/?city=1&time=night). The download is about 5 MB.

![A twelve-storey KT block from Kyiv, with the control panel next to it](docs/pictures/kt.png)

![A Khrushchyovka at night, seen from between two street lanterns](docs/pictures/night.png)

## What's in it

There are 26 types so far:

| Region | Types |
|---|---|
| Ukraine | KT (111-161) and Khrushchivka (1-464), both as built in Kyiv |
| Soviet Union | Khrushchyovka (1-464), Brezhnevka (1-515/9), Stalinka, Kommunalka, P-44, the ring house of Moscow |
| East Germany | WBS 70, P2, QP 64, Frankfurter Tor |
| Poland, Latvia, Armenia | Falowiec, Series 119, tuff house, Series 111 |
| Asia | Danchi (Japan), Type 2 of 1955 and a tongzilou (Beijing), a dormitory in Changsha, HDB slab (Singapore), Ugsarmal (Ulaanbaatar), Khu tap the (Hanoi), Mark I and Twin Tower (Hong Kong) |
| The West | the terraced house over the motorway on Schlangenbader Straße (West Berlin) |

Every building comes new, worn or grimy, and in one of three finishes: painted pixels, detailed surfaces computed per pixel, and voxels, which are an experiment. Unless it is new, tenants have left their mark on it: some glazed their balconies, and those of the HDB slab hang out laundry on bamboo poles and have air conditioners. In Hanoi, they have put cages around their windows and balconies, and in the tongzilou, their stoves and cupboards stand in the corridor. The flats are empty, but at night someone has left a few lamps and televisions on. At night a lamp burns over every street door, and lamps hang on the landings, in the corridors and under the galleries; a few of them are dead or failing. How a house tells its number depends on where it stands: Soviet ones have lit boxes with the street and number at their corners and a plate with the flats over each door, German ones a lit house number and a panel of bells beside it, and in Asia the number of the block is painted on its end walls, or lit in Singapore.

## How true is it?

It depends on the type. Some layouts follow dimensioned drawings, such as those of both Kyiv types, the danchi, the Beijing house of 1955, the dormitory in Changsha, the HDB slab, the one from Ulaanbaatar and the Mark I block. The one from Hanoi follows a drawing, too, but that is a reconstruction that contradicts itself. The Twin Tower follows a floor plan without numbers, measured with its scale bar. The plan of the tongzilou has neither, so I derived its size from the area that is written into each room. For many others I only found storeys, years or the size of a panel, so their rooms follow what the type is known for and not a plan. The house on Schlangenbader Straße is such a case: its height, storeys, the 6.40 m between its cross walls and the size of its terraces are known, but its whole cross-section, with the steps and the two tubes of the motorway, is estimated. The comments at the top of each file in [`src/catalog`](src/catalog) say which numbers have a source, with links, and which ones are estimated. If you have a real plan of one of these, an issue with a link to it is very welcome.

The city itself is made up.

## Controls

| | Flying around | Walking |
|---|---|---|
| Look | drag with the left mouse button | mouse |
| Move | drag with the right mouse button, scroll to zoom | <kbd>W</kbd> <kbd>A</kbd> <kbd>S</kbd> <kbd>D</kbd> or arrow keys, <kbd>Shift</kbd> to run |
| Lift | | <kbd>E</kbd> up, <kbd>Q</kbd> down |
| Flashlight | | <kbd>F</kbd> |
| Go in or out | <kbd>Enter</kbd> | <kbd>Esc</kbd> |

<kbd>H</kbd> hides the panel and <kbd>V</kbd> switches the finish. <kbd>Tab</kbd> goes through the controls of the panel. Screen readers can read and operate them if you run the program locally, but not in the browser.

## Running it locally

You need Rust 1.95 or newer:

```sh
cargo run --release
```

For the browser build you also need [trunk](https://trunkrs.dev/) and the `wasm32-unknown-unknown` target:

```sh
rustup target add wasm32-unknown-unknown
trunk serve --release
```

The other commands (tests, lints and so on) are in the [Taskfile](Taskfile.dist.yaml); `task` lists them.

## Start options

Everything in the panel can also be given as `name=value`, on the command line or in the address of the page:

```sh
cargo run --release -- type=wbs70 seed=114 time=night look=detailed
```

| Option | Values |
|---|---|
| `type` | the name of a type in letters and digits, e.g. `p44`, `hdbslab`, `schlangenbaderstr` |
| `seed` | the house number |
| `sections` | number of stairwells |
| `wear` | `new`, `worn`, `grimy` |
| `look` | `detailed` (the start), `painted`, `voxel` |
| `coarse` | `1` for large pixels, `0` for fine ones; without it, large ones only for `painted` and `voxel` |
| `weather` | `clear`, `hazy` |
| `time` | `day`, `night` |
| `sun` | where the sun or moon stands, from 0 to 1 around the sky |
| `city` | the seed of the city; `0` for a single building |
| `walk` | `1` to start on foot |
| `panel` | `0` to start without the panel |
| `view` | yaw and pitch in degrees, then the distance in metres, e.g. `35,12,85` |
| `ao` | `0` to leave corners as light as open walls (no ambient occlusion) |
| `tour` | fly through the city for so many seconds, log how long frames took and quit (best with `RUST_LOG=warn`) |

## Known flaws

- The browser build uses WebGPU where it can and falls back to WebGL2. The detailed finish takes a while to compile with the latter.
- With WebGL2, corners and the foot of walls are not darkened: there is no ambient occlusion there.
- Screen readers cannot read the panel in the browser, as it is painted into a canvas. The options [above](#start-options) work there, too.
- A computer that is too slow for it draws the large pixels of the painted finish from fewer places each, and at worst from one. Distant railings and window bars flicker then while you walk.
- At night, in browsers without WebGPU, only the six nearest street lanterns light up walls, and none casts shadows; on the ground all of them do. Elsewhere the four nearest cast shadows, and the light of all others goes through houses.
- Seen from afar, a window shows the room of its house that looks most like the real one, with plain walls and floors and no furniture. Shared parts of the city show the rooms of the house they were made from, and up close the voxel finish shows none until the real rooms load.
- Lit windows and stairwells give no real light: a lamp lights its own room evenly, but nothing beyond the open door or in front of the house. The lamps over doors and under galleries only glow and light nothing at all.
- Televisions flicker softly, and a few house numbers and hallway lamps have a failing tube. They hold steady if the system asks for reduced motion, but only in the browser.

Plans for these and for more types are in the [issues](https://github.com/sunsided/buildings/issues).

## How it works

A type is a small drawing made of letters, one per room, plus a few rules for the facade. From those come rooms, then boxes, then meshes, and walking collides with the same boxes that are drawn. The daylight in the rooms is worked out along with their meshes: it comes in through the windows and spreads through open doors, so a hall without a window is dimmer than the living room next to it. In the city, nearby houses are put together from shared parts, while those further away are plain boxes with a picture of the facade on them. Rooms are only loaded near you, so until then each window shows the box of the real room behind it, looked into pixel by pixel and painted from a few rooms of the house; in the painted finish it moves in whole texels. Far boxes know only how wide and deep each room is, and take it as high as a storey. The module docs go into detail: `cargo doc --no-deps --document-private-items --open`.

It's built on my [game-toolkit](https://github.com/sunsided/game-toolkit).

## License

© 2026 Markus Mayer. Licensed under the [EUPL-1.2](LICENSE).

The PT Sans fonts in [`assets/fonts`](assets/fonts) are by ParaType and stay under the [SIL Open Font License 1.1](assets/fonts/OFL.txt). The notices of all libraries in the browser build are in [`THIRD_PARTY_LICENSES.html`](THIRD_PARTY_LICENSES.html); `task licenses` writes it anew.
