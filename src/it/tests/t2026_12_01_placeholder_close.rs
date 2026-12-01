use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let ws1 = ds.output.workspace2()?;
    let ws2 = ds.output.create_normal_workspace("2");

    let client = run.create_client()?;
    let win1 = client.create_window().await?;
    win1.map2().await?;
    let win2 = client.create_window().await?;
    win2.map2().await?;
    client.sync().await;
    let container = win1.tl.container_parent()?;

    win2.tl
        .server
        .clone()
        .tl_set_fullscreen(true, Some(ws2.clone()));
    client.sync().await;
    let placeholder = container.placeholder()?;

    let (x, y) = win1.tl.server.node_absolute_position(LiveTL).center();
    ds.move_to(x, y);
    client.sync().await;
    let (x, y) = placeholder.node_absolute_position(LiveTL).center();
    ds.move_to(x, y);
    client.sync().await;
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), placeholder.node_id());

    run.cfg.close(ds.seat.id())?;
    client.sync().await;
    tassert!(placeholder.is_destroyed());
    tassert!(placeholder.tl_data().parent.is_none());
    tassert_eq!(container.child_ids(), vec![win1.tl.server.node_id()]);
    tassert!(!win2.tl.core.close_requested.get());
    tassert!(win2.tl.server.tl_data().is_fullscreen[LiveTL].get());

    win2.tl.server.clone().tl_set_fullscreen(false, None);
    client.sync().await;
    tassert!(!win2.tl.server.tl_data().is_fullscreen[LiveTL].get());
    tassert!(ws2.node_state[LiveTL].fullscreen.is_none());
    tassert_eq!(win2.workspace_id(), Some(ws1.id));
    tassert_eq!(
        container.child_ids(),
        vec![win1.tl.server.node_id(), win2.tl.server.node_id()],
    );

    Ok(())
}
