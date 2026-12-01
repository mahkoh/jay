use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::input::Timeline;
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

    run.cfg.show_workspace(ds.seat.id(), "2")?;
    client.sync().await;
    tassert_eq!(ds.output.workspace2()?.id, ws2.id);
    tassert!(!placeholder.node_visible(LiveTL));
    tassert!(win2.tl.server.tl_data().active());

    run.cfg.focus_history(ds.seat.id(), Timeline::Older)?;
    client.sync().await;
    tassert_eq!(ds.output.workspace2()?.id, ws1.id);
    tassert!(placeholder.node_visible(LiveTL));
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), placeholder.node_id());

    run.cfg.show_workspace(ds.seat.id(), "2")?;
    client.sync().await;
    tassert_eq!(ds.output.workspace2()?.id, ws2.id);
    tassert!(!placeholder.node_visible(LiveTL));
    tassert!(win2.tl.server.tl_data().active());

    run.cfg.set_fullscreen(ds.seat.id(), false)?;
    client.sync().await;
    tassert!(placeholder.is_destroyed());
    tassert_eq!(ds.output.workspace2()?.id, ws1.id);
    tassert_eq!(
        container.child_ids(),
        vec![win1.tl.server.node_id(), win2.tl.server.node_id()],
    );
    tassert!(win2.tl.server.node_visible(LiveTL));
    tassert!(win2.tl.server.tl_data().active());

    Ok(())
}
