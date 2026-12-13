# Looks to keep

Pictures of looks worth returning to, with the start options that make them again. Give the
options on the command line or in the page's address. They name everything, so that later
changes of a default do not matter.

All share `type=Khrushchyovka&seed=17&sections=4&coarse=1&weather=hazy&sun=0.62`, plus:

| Picture | Options |
|---|---|
| `hazy-painted.png` | `look=painted&panel=0&view=20,5,20` |
| `hazy-voxel.png` | `look=voxel&panel=0&view=20,5,20` |
| `hazy-overview.png` | `look=painted&panel=1&view=32,16,62` |
| `hazy-street.png` | `look=painted&walk=1&view=25,30,0&at=400,0,-120` |

Taken in Chrome at 1280 x 800, where one coarse pixel is two screen pixels. The building in the
overview now stands further right, clear of the panel, which has gained controls since; clouds
drift with time.

What makes the look:

- `src/app/weather.rs`: light, haze and number of shades. Add a weather to try another look
  instead of changing one.
- `src/app/*.wgsl` and `COARSE_ROWS` in `src/app.rs`: shading, ground, sky and pixel size.
- `src/paint` and `src/catalog`: textures and the building itself.

Compare with these pictures after changing any of the last two.

## The detailed look

Not pinned, still changing: `look=detailed`, for example with `panel=0&view=20,5,20`. Its edges
get rougher on computers that cannot keep up, so pictures of it are not exactly repeatable.
