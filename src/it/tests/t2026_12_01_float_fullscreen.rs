use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let tiled = client.create_window().await?;
    tiled.map2().await?;
    let win = client.create_window().await?;
    win.map2().await?;
    win.set_floating(true);
    client.sync().await;

    let float = win.tl.float_parent()?;
    let child_id = || float.node_state[LiveTL].child.get().map(|c| c.node_id());
    tassert!(float.node_visible(LiveTL));

    run.cfg.set_fullscreen(ds.seat.id(), true)?;
    client.sync().await;
    tassert!(win.tl.server.node_visible(LiveTL));
    let placeholder = float.node_state[LiveTL].child.get().unwrap();
    tassert!(placeholder.node_is_placeholder());
    tassert!(!float.node_visible(LiveTL));

    run.cfg.set_fullscreen(ds.seat.id(), false)?;
    client.sync().await;
    tassert_eq!(child_id(), Some(win.tl.server.node_id()));
    tassert!(float.node_visible(LiveTL));
    tassert!(win.tl.float_parent().is_ok());

    tassert!(!run.state.float_above_fullscreen.get());
    tiled.tl.server.clone().tl_set_fullscreen(true, None);
    client.sync().await;
    tassert!(tiled.tl.server.tl_data().is_fullscreen[LiveTL].get());
    tassert!(!float.node_visible(LiveTL));

    run.state.set_float_above_fullscreen(true);
    client.sync().await;
    tassert!(float.node_visible(LiveTL));

    run.state.set_float_above_fullscreen(false);
    client.sync().await;
    tassert!(!float.node_visible(LiveTL));

    Ok(())
}
