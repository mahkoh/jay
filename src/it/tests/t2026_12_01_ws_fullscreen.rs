use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::NodeId;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::WorkspaceNode;
use jay_config::input::Timeline;
use std::rc::Rc;

testcase!();

fn fullscreen_id(ws: &WorkspaceNode) -> Option<NodeId> {
    ws.node_state[LiveTL].fullscreen.get().map(|n| n.node_id())
}

/// Test fullscreen windows on workspaces that are hidden, re-shown, and moved between outputs.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;
    let second = run.create_second_output().await?;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let tl = win.tl.server.clone();
    let ws1 = ds.output.workspace2()?;

    run.cfg.focus_parent(ds.seat.id())?;
    let root = ws1.node_state[LiveTL].container.get();
    tassert_eq!(
        Some(ds.seat.get_keyboard_node().node_id()),
        root.map(|c| c.node_id()),
    );
    run.cfg.set_fullscreen(ds.seat.id(), true)?;
    client.sync().await;
    tassert!(fullscreen_id(&ws1).is_none());
    tassert!(!tl.tl_data().is_fullscreen[LiveTL].get());

    ds.seat.focus_node(tl.clone());
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), tl.node_id());
    run.cfg.set_fullscreen(ds.seat.id(), true)?;
    client.sync().await;
    tassert_eq!(fullscreen_id(&ws1), Some(tl.node_id()));
    tassert!(tl.tl_data().is_fullscreen[LiveTL].get());

    ws1.set_fullscreen_node(&(tl.clone() as Rc<dyn ToplevelNode>));
    tassert_eq!(fullscreen_id(&ws1), Some(tl.node_id()));
    tassert!(tl.node_visible(LiveTL));

    run.cfg.show_workspace(ds.seat.id(), "2")?;
    client.sync().await;
    tassert!(!tl.node_visible(LiveTL));
    tassert!(!ws1.node_state[LiveTL].visible.get());
    tassert_ne!(ds.seat.get_keyboard_node().node_id(), tl.node_id());

    run.cfg.show_workspace(ds.seat.id(), "1")?;
    client.sync().await;
    tassert!(tl.node_visible(LiveTL));
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        win.surface.server.node_id()
    );

    run.state.move_ws_to_output(&ws1, &second);
    client.sync().await;
    tassert_eq!(ws1.node_state[LiveTL].output.get().id, second.id);
    tassert_eq!(win.surface.server.get_output().id, second.id);
    tassert!(tl.tl_data().is_fullscreen[LiveTL].get());
    tassert_eq!(
        tl.node_absolute_position(LiveTL),
        second.node_absolute_position(LiveTL),
    );

    let ws3 = second.create_normal_workspace("3");
    run.state.show_workspace2(Some(&ds.seat), &second, &ws3);
    client.sync().await;
    tassert!(!tl.node_visible(LiveTL));
    tassert!(!ws1.node_state[LiveTL].visible.get());

    run.cfg.focus_history(ds.seat.id(), Timeline::Older)?;
    client.sync().await;
    tassert_eq!(second.workspace2()?.id, ws1.id);
    tassert!(tl.node_visible(LiveTL));
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        win.surface.server.node_id()
    );

    run.cfg.set_fullscreen(ds.seat.id(), false)?;
    client.sync().await;
    tassert!(fullscreen_id(&ws1).is_none());
    ws1.remove_fullscreen_node();
    tassert!(fullscreen_id(&ws1).is_none());
    tassert!(tl.node_visible(LiveTL));

    Ok(())
}
