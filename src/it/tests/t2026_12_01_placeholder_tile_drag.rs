use crate::ifs::wl_seat::BTN_LEFT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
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
    tassert_eq!(
        container.child_ids(),
        vec![win1.tl.server.node_id(), placeholder.node_id()],
    );

    let pos = container.tl_data().content_size.get();
    let title = container
        .child_title_rect(&*win1.tl.server)?
        .move_(pos.x1(), pos.y1());
    let (x, y) = title.center();
    ds.move_to(x, y);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    let (x, y) = placeholder.node_absolute_position(LiveTL).center();
    ds.move_to(x, y);
    client.sync().await;
    drop(click);
    client.sync().await;

    tassert!(!placeholder.is_destroyed());
    tassert_eq!(
        container.child_ids(),
        vec![placeholder.node_id(), win1.tl.server.node_id()],
    );

    win2.tl.server.clone().tl_set_fullscreen(false, None);
    client.sync().await;
    tassert!(placeholder.is_destroyed());
    tassert_eq!(
        container.child_ids(),
        vec![win2.tl.server.node_id(), win1.tl.server.node_id()],
    );

    Ok(())
}
