use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::input::Timeline;
use std::rc::Rc;

testcase!();

/// Test a fullscreen window on an overlay workspace that is hidden and moved back to an
/// output.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let dummy = run.state.dummy_output.get().unwrap();

    let overlay = run.state.create_overlay_workspace("o");
    run.state
        .show_workspace2(Some(&ds.seat), &ds.output, &overlay);

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let tl = win.tl.server.clone();
    ds.seat.focus_node(tl.clone());
    run.cfg.set_fullscreen(ds.seat.id(), true)?;
    client.sync().await;
    let fullscreen = overlay.node_state[LiveTL].fullscreen.get();
    tassert_eq!(fullscreen.map(|n| n.node_id()), Some(tl.node_id()));

    ds.output.hide_overlay();
    client.sync().await;
    tassert!(ds.output.node_state[LiveTL].overlay.is_none());
    tassert_eq!(overlay.node_state[LiveTL].output.get().id, dummy.id);
    tassert_eq!(win.surface.server.get_output().id, dummy.id);
    tassert!(tl.tl_data().is_fullscreen[LiveTL].get());
    tassert!(!tl.node_visible(LiveTL));

    run.cfg.focus_history(ds.seat.id(), Timeline::Older)?;
    client.sync().await;
    tassert!(ds.output.node_state[LiveTL].overlay.is_none());
    tassert_eq!(overlay.node_state[LiveTL].output.get().id, dummy.id);
    tassert!(!tl.node_visible(LiveTL));

    run.state.move_ws_to_output(&overlay, &ds.output);
    client.sync().await;
    tassert_eq!(
        ds.output.node_state[LiveTL].overlay.get().map(|w| w.id),
        Some(overlay.id),
    );
    tassert_eq!(overlay.node_state[LiveTL].output.get().id, ds.output.id);
    tassert!(tl.node_visible(LiveTL));
    tassert_eq!(
        tl.node_absolute_position(LiveTL),
        ds.output.node_absolute_position(LiveTL),
    );

    Ok(())
}
