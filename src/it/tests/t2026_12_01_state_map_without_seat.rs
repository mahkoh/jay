use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::generic_node_visitor;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let state = &run.state;
    let seat = run.get_seat("default")?;
    let Some(dummy) = state.dummy_output.get() else {
        bail!("no dummy output");
    };
    tassert!(state.seat_queue.last().is_none());
    tassert!(state.root.outputs.is_empty());
    tassert!(state.fallback_output.get().is_none());

    run.cfg.show_workspace(seat.id(), "not-shown")?;
    tassert!(state.workspaces.get("not-shown").is_none());

    let dummy_ws = state.float_map_ws();
    tassert_eq!(dummy_ws.node_state[LiveTL].output.get().id, dummy.id);

    let client = run.create_client()?;
    let dummy_win = client.create_window().await?;
    dummy_win.map().await?;
    let Some(dummy_win_ws) = dummy_win.tl.server.tl_data().workspace[LiveTL].get() else {
        bail!("window has no workspace");
    };
    tassert_eq!(dummy_win_ws.node_state[LiveTL].output.get().id, dummy.id);

    let overlay = state.create_overlay_workspace("overlay-on-dummy");
    tassert_eq!(overlay.node_state[LiveTL].output.get().id, dummy.id);
    let mut visited = vec![];
    state.visit_all_nodes(&mut generic_node_visitor(|node| {
        visited.push(node.node_id());
    }));
    tassert!(visited.contains(&dummy_ws.node_id()));
    tassert!(visited.contains(&overlay.node_id()));

    run.backend.install_default().await?;
    tassert!(state.seat_queue.last().is_none());
    let Some(output) = state.root.outputs.lock().values().next().cloned() else {
        bail!("no output");
    };
    let ws = state.float_map_ws();
    tassert_eq!(ws.node_state[LiveTL].output.get().id, output.id);

    let win = client.create_window().await?;
    win.map().await?;
    let Some(win_ws) = win.tl.server.tl_data().workspace[LiveTL].get() else {
        bail!("window has no workspace");
    };
    tassert_eq!(win_ws.node_state[LiveTL].output.get().id, output.id);
    tassert_ne!(seat.get_keyboard_node().node_id(), win.tl.server.node_id());

    let new_overlay = run.cfg.get_overlay("overlay-shown")?;
    run.cfg.show_workspace_id(seat.id(), new_overlay)?;
    let Some(shown) = state.workspaces.get("overlay-shown") else {
        bail!("overlay was not created");
    };
    tassert_eq!(output.node_state[LiveTL].overlay.id(), Some(shown.id));

    run.cfg
        .set_input_device_seat(run.backend.default_mouse.common.id, seat.id())?;
    run.backend.default_mouse.click(1);
    run.sync().await;
    tassert!(state.seat_queue.last().is_some());
    let seat_ws = state.float_map_ws();
    tassert_eq!(seat_ws.node_state[LiveTL].output.get().id, output.id);

    Ok(())
}
