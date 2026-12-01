use crate::ifs::wl_seat::tablet::TabletToolType;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    client.sync().await;

    let root = w1.tl.container_parent()?;
    root.set_mono(Some(&*w2.tl.server));
    client.sync().await;
    let mono_child = || {
        root.node_state[LiveTL]
            .mono_child
            .get()
            .map(|c| c.node.node_id())
    };
    tassert_eq!(mono_child(), Some(w2.tl.server.node_id()));

    let tablet = run.backend.create_tablet("tablet");
    client.sync().await;
    let tool = tablet.add_tool(TabletToolType::Pen, vec![]);
    client.sync().await;
    let tool_move = |x: i32, y: i32| tool.move_to_abs(x as f64 + 0.5, y as f64 + 0.5);

    let pos = root.node_absolute_position(LiveTL);
    let t1 = root
        .child_title_rect(&*w1.tl.server)?
        .move_(pos.x1(), pos.y1());
    let (tx, ty) = t1.center();
    tool_move(tx, ty);
    client.sync().await;
    tool_move(tx + 1, ty);
    client.sync().await;
    tool.set_down(true);
    client.sync().await;
    tassert_eq!(mono_child(), Some(w1.tl.server.node_id()));
    tassert_eq!(
        ds.seat
            .get_keyboard_node()
            .node_toplevel()
            .map(|tl| tl.node_id()),
        Some(w1.tl.server.node_id())
    );
    tool_move(tx + 20, ty);
    client.sync().await;
    tassert_eq!(root.child_ids().len(), 2);
    tool.set_down(false);
    client.sync().await;

    let body = root.node_state[LiveTL]
        .mono_body
        .get()
        .move_(pos.x1(), pos.y1());
    tool_move(body.center().0, body.center().1);
    client.sync().await;
    tool_move(tx, ty);
    client.sync().await;
    tool.remove();
    client.sync().await;
    tassert_eq!(mono_child(), Some(w1.tl.server.node_id()));

    Ok(())
}
