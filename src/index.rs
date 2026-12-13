//! Finding boxes by place: a uniform grid over the building with the solids in each block.

use glam::IVec3;

use crate::solids::Solid;
use crate::units::{IBox, id, index};

/// Edge length of a block, in units: about a room's width.
const BLOCK: i32 = 32;

/// Which solids touch which block.
#[derive(Clone, Debug)]
pub struct Index {
    /// The lowest block.
    origin: IVec3,
    /// Number of blocks along each axis.
    size: IVec3,
    /// Where each block's entries start in `entries`, with the total count at the end.
    starts: Vec<u32>,
    /// Indices of solids, ascending within a block.
    entries: Vec<u32>,
}

impl Index {
    /// Index `solids` by their position.
    #[must_use]
    pub fn new(solids: &[Solid]) -> Self {
        let bounds = solids.iter().map(|s| s.bounds).reduce(|a, b| a.union(&b));
        let blocks = blocks(&bounds.unwrap_or(IBox::new([0, 1], [0, 1], [0, 1])));
        let mut this = Self {
            origin: blocks.min,
            size: blocks.size(),
            starts: Vec::new(),
            entries: Vec::new(),
        };

        let mut lists = vec![Vec::new(); index(this.size.x * this.size.y * this.size.z)];
        for (i, solid) in solids.iter().enumerate() {
            for block in cells(self::blocks(&solid.bounds)) {
                lists[this.slot(block)].push(id(i));
            }
        }

        for list in lists {
            this.starts.push(id(this.entries.len()));
            this.entries.extend(list);
        }

        this.starts.push(id(this.entries.len()));
        this
    }

    /// Solids that may contain the cell `p`, in order.
    #[must_use]
    pub fn near(&self, p: IVec3) -> &[u32] {
        let block = p.div_euclid(IVec3::splat(BLOCK));
        let local = block - self.origin;
        if local.min_element() < 0 || local.cmpge(self.size).any() {
            return &[];
        }

        let slot = self.slot(block);
        &self.entries[self.starts[slot] as usize..self.starts[slot + 1] as usize]
    }

    /// Solids that may touch `bounds`: ascending, each once.
    #[must_use]
    pub fn touching(&self, bounds: &IBox) -> Vec<u32> {
        let all = IBox {
            min: self.origin,
            max: self.origin + self.size,
        };
        let Some(common) = blocks(bounds).intersect(&all) else {
            return Vec::new();
        };
        let lists = cells(common).map(|block| self.near(block * BLOCK));
        let mut found: Vec<u32> = lists.flatten().copied().collect();
        found.sort_unstable();
        found.dedup();

        found
    }

    /// The position of a block's list. The block has to be inside the grid.
    fn slot(&self, block: IVec3) -> usize {
        let p = block - self.origin;
        index((p.y * self.size.z + p.z) * self.size.x + p.x)
    }
}

/// The blocks `bounds` touches.
fn blocks(bounds: &IBox) -> IBox {
    let block = IVec3::splat(BLOCK);
    IBox {
        min: bounds.min.div_euclid(block),
        max: (bounds.max - 1).div_euclid(block) + 1,
    }
}

/// Every cell of `bounds`.
fn cells(bounds: IBox) -> impl Iterator<Item = IVec3> {
    let IBox { min, max } = bounds;
    (min.y..max.y).flat_map(move |y| {
        (min.z..max.z).flat_map(move |z| (min.x..max.x).map(move |x| IVec3::new(x, y, z)))
    })
}
