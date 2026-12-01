use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::theme::ContainerBorders;
use crate::tree::NodeBase;
use crate::tree::NodeId;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::theme::JcContainerBorders;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;

    let root = w1.tl.container_parent()?;
    let pos = root.node_absolute_position(LiveTL);
    let mono_child = || -> Option<NodeId> {
        root.node_state[LiveTL]
            .mono_child
            .get()
            .map(|c| c.node.node_id())
    };

    let t1 = root
        .child_title_rect(&*w1.tl.server)?
        .move_(pos.x1(), pos.y1());
    ds.move_to(t1.center().0, t1.center().1);
    client.sync().await;
    ds.mouse.scroll(1);
    client.sync().await;
    tassert!(!root.is_mono());

    root.set_mono(Some(&*w1.tl.server));
    client.sync().await;
    let t1 = root
        .child_title_rect(&*w1.tl.server)?
        .move_(pos.x1(), pos.y1());
    ds.move_to(t1.center().0, t1.center().1);
    client.sync().await;
    ds.mouse.scroll(5);
    client.sync().await;
    tassert_eq!(mono_child(), Some(w3.tl.server.node_id()));

    run.cfg.set_container_borders(JcContainerBorders::Full)?;
    client.sync().await;
    tassert_eq!(root.container_borders(LiveTL), ContainerBorders::Full);
    let pos = root.node_absolute_position(LiveTL);
    ds.move_to(pos.x1(), pos.center().1);
    client.sync().await;
    tassert_eq!(
        ds.seat.pointer_node().map(|n| n.node_id()),
        Some(root.node_id())
    );
    ds.mouse.scroll(-1);
    client.sync().await;
    tassert_eq!(mono_child(), Some(w3.tl.server.node_id()));

    Ok(())
}
