use crate::scale::Scale;
use crate::tree::PlaceholderNode;

pub trait TestPlaceholderNodeExt {
    fn has_texture(&self, scale: Scale) -> bool;
    fn texture_scales(&self) -> Vec<Scale>;
}

impl TestPlaceholderNodeExt for PlaceholderNode {
    fn has_texture(&self, scale: Scale) -> bool {
        self.textures
            .borrow()
            .get(&scale)
            .is_some_and(|t| t.texture().is_some())
    }

    fn texture_scales(&self) -> Vec<Scale> {
        let mut scales: Vec<_> = (&*self.textures.borrow())
            .into_iter()
            .map(|(s, _)| *s)
            .collect();
        scales.sort();
        scales
    }
}
