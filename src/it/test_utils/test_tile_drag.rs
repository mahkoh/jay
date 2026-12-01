use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::ContainerSplit;
use crate::tree::NodeBase;
use crate::tree::NodeId;
use crate::tree::TddType;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum TestTdd {
    None,
    Replace {
        node: NodeId,
    },
    Split {
        node: NodeId,
        split: ContainerSplit,
        before: bool,
    },
    Insert {
        container: NodeId,
        neighbor: NodeId,
        before: bool,
    },
    NewContainer,
    Other,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct TestTddResult {
    pub ty: TestTdd,
    pub highlight: Option<Rect>,
}

impl TestRun {
    pub fn tile_drag_destination(&self, source: NodeId, x: i32, y: i32) -> TestTddResult {
        let Some(dest) = self.state.root.tile_drag_destination(source, x, y) else {
            return TestTddResult {
                ty: TestTdd::None,
                highlight: None,
            };
        };
        let ty = match dest.ty {
            TddType::Replace(node) => TestTdd::Replace {
                node: node.node_id(),
            },
            TddType::Split {
                node,
                split,
                before,
            } => TestTdd::Split {
                node: node.node_id(),
                split,
                before,
            },
            TddType::Insert {
                container,
                neighbor,
                before,
            } => TestTdd::Insert {
                container: container.node_id(),
                neighbor: neighbor.node_id(),
                before,
            },
            TddType::NewContainer { .. } => TestTdd::NewContainer,
            _ => TestTdd::Other,
        };
        TestTddResult {
            ty,
            highlight: Some(dest.highlight),
        }
    }

    pub fn tile_drag_type(&self, source: NodeId, x: i32, y: i32) -> TestTdd {
        self.tile_drag_destination(source, x, y).ty
    }
}
