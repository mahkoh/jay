use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::NodeLocation;
use crate::tree::ToplevelNode;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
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

    let window = run.cfg.get_keyboard_window(ds.seat.id())?;
    run.cfg.set_window_workspace(window, "3")?;
    client.sync().await;
    let Some(ws3) = run.state.workspaces.get("3") else {
        bail!("workspace 3 was not created");
    };
    tassert_eq!(ws3.node_state[LiveTL].output.get().id, ds.output.id);
    tassert_eq!(container.child_ids(), vec![win1.tl.server.node_id()]);
    tassert_eq!(placeholder.node_workspace().map(|w| w.id), Some(ws3.id));
    tassert!(placeholder.node_location() == Some(NodeLocation::Workspace(ds.output.id, ws3.id)));
    tassert!(!placeholder.node_visible(LiveTL));
    tassert!(!placeholder.is_destroyed());

    let (_vo, output2) = run.create_virtual_output("o2", 0).await?;
    run.state.move_ws_to_output(&ws3, &output2);
    client.sync().await;
    tassert_eq!(ws3.node_state[LiveTL].output.get().id, output2.id);
    tassert_eq!(placeholder.node_output().map(|o| o.id), Some(output2.id));

    win2.tl.server.clone().tl_set_fullscreen(false, None);
    client.sync().await;
    tassert!(placeholder.is_destroyed());
    tassert_eq!(win2.workspace_id(), Some(ws3.id));
    tassert_eq!(container.child_ids(), vec![win1.tl.server.node_id()]);

    Ok(())
}
