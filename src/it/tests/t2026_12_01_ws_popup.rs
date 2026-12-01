use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

/// Test popups in the stacking list of a workspace when the workspace moves and changes
/// visibility.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let popup = client.create_popup(&win).await?;
    popup.map().await?;

    let ws = ds.output.workspace2()?;
    tassert_eq!(ws.stacked.iter().count(), 1);
    tassert!(popup.server.node_visible(LiveTL));

    let old = ws.node_state[LiveTL].position.get();
    ds.output.set_position(100, 50);
    client.sync().await;
    let new = ws.node_state[LiveTL].position.get();
    tassert_eq!((new.x1(), new.y1()), (old.x1() + 100, old.y1() + 50));
    tassert_eq!(ws.stacked.iter().count(), 1);
    tassert!(popup.server.node_visible(LiveTL));

    run.cfg.show_workspace(ds.seat.id(), "2")?;
    client.sync().await;
    tassert!(!win.tl.server.node_visible(LiveTL));
    tassert!(!popup.server.node_visible(LiveTL));

    run.cfg.show_workspace(ds.seat.id(), "1")?;
    client.sync().await;
    tassert!(win.tl.server.node_visible(LiveTL));
    tassert!(popup.server.node_visible(LiveTL));

    Ok(())
}
