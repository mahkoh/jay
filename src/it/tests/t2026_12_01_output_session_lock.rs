use crate::ifs::wl_surface::ext_session_lock_surface_v1::ExtSessionLockSurfaceV1;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::Direction;
use crate::tree::FindTreeResult;
use crate::tree::FindTreeUsecase;
use crate::tree::NodeBase;
use crate::tree::NodeId;
use crate::tree::NodeVisitorBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

#[derive(Default)]
struct Visitor {
    lock_surfaces: Vec<NodeId>,
}

impl NodeVisitorBase for Visitor {
    fn visit_lock_surface(&mut self, node: &Rc<ExtSessionLockSurfaceV1>) {
        self.lock_surfaces.push(node.node_id());
    }
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    client.sync().await;

    let output = &ds.output;
    let ns = &output.node_state[LiveTL];
    let (wx, wy) = win.tl.server.node_absolute_position(LiveTL).center();
    let source = win.tl.server.node_id();
    let bar = ns.rects.bar_with_separator.get();
    let bx = bar.x2() - 2;
    let by = bar.y1() + 1;
    tassert!(output.tile_drag_destination(source, bx, by).is_some());

    let lock = client.lock_session();
    client.sync().await;
    tassert!(run.state.lock.locked[LiveTL].get());

    tassert!(output.tile_drag_destination(source, bx, by).is_none());

    let root = run.state.root.node_id();
    ds.seat.focus_node(run.state.root.clone());
    output.node_do_focus(&ds.seat, Direction::Unspecified);
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), root);

    let surface = client.create_surface().await?;
    let wl_output = client.bind_output(output, 4).id;
    lock.get_lock_surface(&surface, wl_output);
    client.sync().await;
    let Some(lock_surface) = ns.lock_surface.get() else {
        bail!("output has no lock surface");
    };

    output.node_do_focus(&ds.seat, Direction::Unspecified);
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        surface.server.node_id()
    );

    let mut visitor = Visitor::default();
    output.node_visit_children(&mut visitor);
    tassert_eq!(visitor.lock_surfaces, [lock_surface.node_id()]);

    for usecase in [
        FindTreeUsecase::SelectToplevel,
        FindTreeUsecase::SelectToplevelOrPopup,
        FindTreeUsecase::SelectNormalWorkspace,
    ] {
        let mut tree = vec![];
        let res = output.node_find_tree_at(wx, wy, &mut tree, usecase);
        tassert!(matches!(res, FindTreeResult::AcceptsInput));
        tassert!(tree.is_empty());
    }
    let mut tree = vec![];
    output.node_find_tree_at(wx, wy, &mut tree, FindTreeUsecase::None);
    tassert_eq!(
        tree.first().map(|n| n.node.node_id()),
        Some(lock_surface.node_id())
    );

    lock.unlock_and_destroy();
    client.sync().await;
    tassert!(!run.state.lock.locked[LiveTL].get());
    tassert!(output.tile_drag_destination(source, bx, by).is_some());

    Ok(())
}
