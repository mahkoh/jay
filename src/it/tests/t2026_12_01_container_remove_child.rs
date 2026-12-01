use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainingNode;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::Axis;
use jay_config::JcFlattenContainer;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = ds.seat.id();

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;

    let root = w1.tl.container_parent()?;
    let t1 = &*w1.tl.server;
    let t3 = &*w3.tl.server;

    root.clone().cnode_remove_child(&*ds.output);
    client.sync().await;
    tassert_eq!(root.child_ids().len(), 3);

    let b1 = root.child_abs_body(t1)?;
    let b3 = root.child_abs_body(t3)?;
    root.clone()
        .cnode_resize_child(&*w2.tl.server, Some(b1.x1()), None, Some(b3.x2()), None);
    client.sync().await;
    tassert_eq!(root.child_abs_body(t1)?.width(), 0);
    tassert_eq!(root.child_abs_body(t3)?.width(), 0);

    w2.tl.core.destroy();
    client.sync().await;
    tassert_eq!(
        root.child_ids(),
        vec![w1.tl.server.node_id(), w3.tl.server.node_id()],
    );
    let n1 = root.child_abs_body(t1)?;
    let n3 = root.child_abs_body(t3)?;
    tassert!(n1.width() > 0);
    tassert!((n1.width() - n3.width()).abs() <= 1);

    w1.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    run.cfg.create_split(seat, Axis::Horizontal)?;
    client.sync().await;
    let nested = w1.tl.container_parent()?;
    tassert_eq!(
        root.child_ids(),
        vec![nested.node_id(), w3.tl.server.node_id()],
    );
    nested.set_mono(Some(t1));
    w3.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    let w4 = client.create_window().await?;
    w4.map2().await?;
    client.sync().await;
    tassert_eq!(w4.tl.container_parent()?.node_id(), root.node_id());
    w4.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    root.clone()
        .move_child(w3.tl.server.clone(), Direction::Left);
    client.sync().await;
    tassert_eq!(
        nested.child_ids(),
        vec![w1.tl.server.node_id(), w3.tl.server.node_id()],
    );
    let mono_child = || {
        nested.node_state[LiveTL]
            .mono_child
            .get()
            .map(|c| c.node.node_id())
    };
    tassert_eq!(mono_child(), Some(w3.tl.server.node_id()));
    nested.set_mono(None);
    nested.set_mono(Some(t1));
    client.sync().await;
    tassert_eq!(mono_child(), Some(w1.tl.server.node_id()));
    w1.tl.core.destroy();
    client.sync().await;
    tassert_eq!(nested.child_ids(), vec![w3.tl.server.node_id()]);
    tassert_eq!(mono_child(), Some(w3.tl.server.node_id()));

    run.cfg
        .set_flatten_container(JcFlattenContainer::OnRemove)?;
    w3.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    let w5 = client.create_window().await?;
    w5.map2().await?;
    client.sync().await;
    tassert_eq!(w5.tl.container_parent()?.node_id(), nested.node_id());
    w5.tl.core.destroy();
    client.sync().await;
    tassert_eq!(w3.tl.container_parent()?.node_id(), root.node_id());
    tassert_eq!(
        root.child_ids(),
        vec![w3.tl.server.node_id(), w4.tl.server.node_id()],
    );
    tassert!(nested.tl_data().parent.get().is_none());

    nested
        .clone()
        .cnode_set_child_position(&*w3.tl.server, 0, 0);
    client.sync().await;
    tassert_eq!(w3.tl.container_parent()?.node_id(), root.node_id());

    Ok(())
}
