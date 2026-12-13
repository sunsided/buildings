// The roads around a block of the city, see `city.rs`. All lengths are in metres.

// Edge length of a block, from the middle of one road to that of the next.
const BLOCK: f32 = 250.0;

// Where a place on a block is.
struct Street {
    // From the edge of the nearest roadway: negative on it.
    edge: f32,
    // From the outer edge of the nearest pavement: negative on it and on the road.
    paved: f32,
    // From the middle of the road that is nearer.
    middle: f32,
    // Along that road, and how far the one that crosses it is: not on it if positive.
    along: f32,
    crossing: f32,
};

// The street at `q` from the lowest corner of a block, with roadways that are `lanes` wide from
// their middle: at low and high `x`, then `z`.
fn street_at(q: vec2<f32>, lanes: vec4<f32>) -> Street {
    let is_low = q < vec2<f32>(BLOCK * 0.5);
    let away = select(BLOCK - q, q, is_low);
    let lane = select(lanes.yw, lanes.xz, is_low);
    let pavement = select(vec2<f32>(3.0), vec2<f32>(4.0), lane > vec2<f32>(6.0));
    let edge = away - lane;
    let paved = edge - pavement;
    var street = Street(min(edge.x, edge.y), min(paved.x, paved.y), away.x, q.y, edge.y);
    if away.y < away.x {
        street.middle = away.y;
        street.along = q.x;
        street.crossing = edge.x;
    }
    return street;
}

// The ground passes on its tint as it is: in `gb` the pattern's place, which is no colour.
@vertex
fn vs_main(in: MeshVertexIn) -> VsOut {
    var out = mesh_vertex(in);
    out.color = vec4<f32>(out.color.r, in.inst_color.gba);
    return out;
}
