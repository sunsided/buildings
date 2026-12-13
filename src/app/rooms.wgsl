// Whether the rooms behind a pane are on display. `place` is (faces a room, section, storey),
// the storey being -1 for the stairwell, which goes with every storey; `open` is the first and
// last section, and the first and last storey, on display.
fn is_open(place: vec3<f32>, open: vec4<f32>) -> bool {
    let section = place.y > open.x - 0.5 && place.y < open.y + 0.5;
    let storey = place.z > open.z - 0.5 && place.z < open.w + 0.5;
    return section && (storey || place.z < -0.5);
}
