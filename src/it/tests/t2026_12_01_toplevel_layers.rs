use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::test_utils::test_workspace_node_ext::TestWorkspaceNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainerSplit;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::NodeLayer;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::toplevel_create_split;
use crate::tree::toplevel_set_floating;
use crate::utils::rc_eq::rc_eq;
use std::rc::Rc;

testcase!();

/// Test the layers of toplevels, focusing containers, the tile drag bounds of
/// toplevels, and moving toplevels between containers inside a float.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let ws = ds.output.workspace2()?;

    let client = run.create_client()?;
    let win1 = client.create_window().await?;
    win1.map2().await?;
    let win2 = client.create_window().await?;
    win2.map2().await?;
    let win3 = client.create_window().await?;
    win3.map2().await?;
    let tl1 = win1.tl.server.clone();
    let tl2 = win2.tl.server.clone();
    let tl3 = win3.tl.server.clone();
    let root = ws.container()?;
    tassert_eq!(
        root.child_ids(),
        [tl1.node_id(), tl2.node_id(), tl3.node_id()],
    );
    tassert_eq!(tl1.tl_data().node_layer().layer(), NodeLayer::Tiled);
    tassert_eq!(root.tl_data().node_layer().layer(), NodeLayer::Tiled);

    // Focusing a container activates it.
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        win3.surface.server.node_id(),
    );
    tassert!(!root.tl_data().active());
    ds.seat.focus_parent();
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), root.node_id());
    tassert!(root.tl_data().active());
    ds.seat.focus_tiles();
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), root.node_id());
    tassert!(!tl1.tl_data().active());
    tl1.tl_data().update_self_active(&*tl1, false);
    tassert!(!tl1.tl_data().active());
    ds.seat.focus_node(win3.surface.server.clone());
    tassert!(!root.tl_data().active());
    tassert!(tl3.tl_data().active());

    // The default tile drag bounds are a fifth of the size of the toplevel.
    let pos2 = tl2.node_absolute_position(LiveTL);
    tassert_eq!(
        tl2.tl_tile_drag_bounds(ContainerSplit::Horizontal, true),
        pos2.width() / 5,
    );
    tassert_eq!(
        tl2.tl_tile_drag_bounds(ContainerSplit::Vertical, false),
        pos2.height() / 5,
    );
    toplevel_create_split(&run.state, tl3.clone(), ContainerSplit::Vertical);
    let nested = win3.tl.container_parent()?;
    tassert!(!rc_eq(&nested, &root));
    client.sync().await;
    let nested_pos = nested.node_absolute_position(LiveTL);
    tassert_eq!(
        nested.tl_tile_drag_bounds(ContainerSplit::Horizontal, true),
        nested_pos.width() / 5,
    );
    let (x, y) = pos2.center();
    let dest = root.tile_drag_destination(tl1.node_id(), root.node_absolute_position(LiveTL), x, y);
    tassert!(dest.is_some());

    // Move a toplevel into a container inside a float.
    root.clone().move_child(tl2.clone(), Direction::Right);
    tassert_eq!(root.child_ids(), [tl1.node_id(), nested.node_id()]);
    tassert_eq!(nested.child_ids(), [tl3.node_id(), tl2.node_id()]);
    toplevel_set_floating(&run.state, nested.clone(), true);
    tassert!(nested.tl_data().parent_is_float.get());
    let Some(float) = nested.tl_data().float.get() else {
        bail!("nested container has no float");
    };
    tassert!(tl2.tl_data().float.get().is_some_and(|f| rc_eq(&f, &float)));
    tassert!(tl3.tl_data().float.get().is_some_and(|f| rc_eq(&f, &float)));
    tassert_eq!(tl3.tl_data().node_layer().layer(), NodeLayer::Stacked);
    toplevel_create_split(&run.state, tl2.clone(), ContainerSplit::Horizontal);
    let inner = win2.tl.container_parent()?;
    tassert!(!rc_eq(&inner, &nested));
    tassert!(
        inner
            .tl_data()
            .float
            .get()
            .is_some_and(|f| rc_eq(&f, &float))
    );
    nested.clone().move_child(tl3.clone(), Direction::Down);
    tassert!(rc_eq(&win3.tl.container_parent()?, &inner));
    tassert_eq!(inner.child_ids(), [tl2.node_id(), tl3.node_id()]);
    tassert!(tl3.tl_data().float.get().is_some_and(|f| rc_eq(&f, &float)));

    // Tiled and fullscreen toplevels in overlay workspaces.
    let overlay = run.state.create_overlay_workspace("o1");
    win1.set_workspace(&overlay);
    tassert_eq!(win1.workspace_id(), Some(overlay.id));
    tassert!(!tl1.tl_data().parent_is_float.get());
    tassert_eq!(tl1.tl_data().node_layer().layer(), NodeLayer::OverlayTiled);
    tl1.clone().tl_set_fullscreen(true, None);
    tassert!(tl1.tl_data().is_fullscreen[LiveTL].get());
    tassert_eq!(
        tl1.tl_data().node_layer().layer(),
        NodeLayer::OverlayFullscreen,
    );
    tl1.clone().tl_set_fullscreen(false, None);
    tassert_eq!(tl1.tl_data().node_layer().layer(), NodeLayer::OverlayTiled);

    Ok(())
}
