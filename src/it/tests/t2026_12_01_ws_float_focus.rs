use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

/// Test that a seat that has never focused a window on a workspace with only floating
/// windows focuses the floating window when the workspace is shown.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    win.set_floating(true);
    client.sync().await;

    let ws = ds.output.workspace2()?;
    tassert!(ws.node_state[LiveTL].container.is_none());
    tassert_eq!(ws.stacked.iter().count(), 1);

    run.cfg.get_seat("second")?;
    let seat2 = run.get_seat("second")?;
    tassert!(seat2.get_last_focus_on_workspace(&ws).is_none());
    tassert_eq!(
        seat2.get_keyboard_node().node_id(),
        run.state.root.node_id()
    );

    run.state.show_workspace2(Some(&seat2), &ds.output, &ws);
    tassert_eq!(
        seat2.get_keyboard_node().node_id(),
        win.surface.server.node_id(),
    );

    Ok(())
}
