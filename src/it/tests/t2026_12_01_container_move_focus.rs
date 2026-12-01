use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainerMonoStyle;
use crate::tree::ContainerNode;
use crate::tree::ContainerSplit;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::NodeId;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::Axis;
use jay_config::Direction as JcDirection;
use std::rc::Rc;

testcase!();

fn mono_child(c: &ContainerNode) -> Option<NodeId> {
    c.node_state[LiveTL]
        .mono_child
        .get()
        .map(|c| c.node.node_id())
}

/// Test moving the focus between the children of split and mono containers
/// and out of containers.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat_id = ds.seat.id();
    let focused = || ds.seat.get_keyboard_node().node_id();

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    client.sync().await;
    run.cfg.create_split(seat_id, Axis::Vertical)?;
    client.sync().await;
    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;
    let root = w1.tl.container_parent()?;
    let a = w2.tl.container_parent()?;
    tassert_eq!(root.child_ids(), vec![w1.tl.server.node_id(), a.node_id()]);
    tassert_eq!(
        a.child_ids(),
        vec![w2.tl.server.node_id(), w3.tl.server.node_id()],
    );
    tassert_eq!(a.node_state[LiveTL].split.get(), ContainerSplit::Vertical);
    tassert_eq!(focused(), w3.surface.server.node_id());

    run.cfg.focus(seat_id, JcDirection::Up)?;
    client.sync().await;
    tassert_eq!(focused(), w2.surface.server.node_id());

    run.cfg.focus(seat_id, JcDirection::Down)?;
    client.sync().await;
    tassert_eq!(focused(), w3.surface.server.node_id());

    run.cfg.focus(seat_id, JcDirection::Down)?;
    client.sync().await;
    tassert_eq!(focused(), w3.surface.server.node_id());

    run.cfg.focus(seat_id, JcDirection::Left)?;
    client.sync().await;
    tassert_eq!(focused(), w1.surface.server.node_id());

    w3.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    run.cfg.create_split(seat_id, Axis::Horizontal)?;
    client.sync().await;
    let w4 = client.create_window().await?;
    w4.map2().await?;
    client.sync().await;
    let b = w3.tl.container_parent()?;
    tassert_eq!(
        b.child_ids(),
        vec![w3.tl.server.node_id(), w4.tl.server.node_id()],
    );
    run.cfg.set_mono(seat_id, true)?;
    client.sync().await;
    tassert_eq!(mono_child(&b), Some(w4.tl.server.node_id()));
    tassert_eq!(focused(), w4.surface.server.node_id());

    run.cfg.focus(seat_id, JcDirection::Left)?;
    client.sync().await;
    tassert_eq!(mono_child(&b), Some(w3.tl.server.node_id()));
    tassert_eq!(focused(), w3.surface.server.node_id());

    run.cfg.focus(seat_id, JcDirection::Right)?;
    client.sync().await;
    tassert_eq!(mono_child(&b), Some(w4.tl.server.node_id()));
    tassert_eq!(focused(), w4.surface.server.node_id());

    b.set_mono_style(ContainerMonoStyle::Stacked);
    client.sync().await;
    run.cfg.focus(seat_id, JcDirection::Up)?;
    client.sync().await;
    tassert_eq!(mono_child(&b), Some(w3.tl.server.node_id()));
    tassert_eq!(focused(), w3.surface.server.node_id());

    run.cfg.focus(seat_id, JcDirection::Left)?;
    client.sync().await;
    tassert_eq!(focused(), w1.surface.server.node_id());
    tassert_eq!(mono_child(&b), Some(w3.tl.server.node_id()));

    Ok(())
}
