use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::toplevel_set_floating;
use jay_config::Axis;
use jay_config::Direction as JcDirection;
use std::rc::Rc;

testcase!();

/// Test moving children out of nested, fullscreen, and floating containers.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat_id = ds.seat.id();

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
    run.cfg.create_split(seat_id, Axis::Vertical)?;
    client.sync().await;
    let w4 = client.create_window().await?;
    w4.map2().await?;
    client.sync().await;

    let root = w1.tl.container_parent()?;
    let a = w2.tl.container_parent()?;
    let b = w3.tl.container_parent()?;
    tassert_eq!(root.child_ids(), vec![w1.tl.server.node_id(), a.node_id()]);
    tassert_eq!(a.child_ids(), vec![w2.tl.server.node_id(), b.node_id()]);
    tassert_eq!(
        b.child_ids(),
        vec![w3.tl.server.node_id(), w4.tl.server.node_id()],
    );

    // Moving a child to the left skips the vertical ancestors.
    b.clone().move_child(w3.tl.server.clone(), Direction::Left);
    client.sync().await;
    tassert_eq!(
        root.child_ids(),
        vec![w1.tl.server.node_id(), w3.tl.server.node_id(), a.node_id(),],
    );
    tassert_eq!(a.child_ids(), vec![w2.tl.server.node_id(), b.node_id()]);
    tassert_eq!(b.child_ids(), vec![w4.tl.server.node_id()]);

    // The sole child of a fullscreen container is not moved out of it.
    b.clone().tl_set_fullscreen(true, None);
    client.sync().await;
    tassert!(b.tl_data().is_fullscreen[LiveTL].get());
    b.clone().move_child(w4.tl.server.clone(), Direction::Left);
    client.sync().await;
    tassert_eq!(b.child_ids(), vec![w4.tl.server.node_id()]);
    tassert!(b.tl_data().is_fullscreen[LiveTL].get());
    b.clone().tl_set_fullscreen(false, None);
    client.sync().await;
    tassert!(!b.tl_data().is_fullscreen[LiveTL].get());
    tassert_eq!(a.child_ids(), vec![w2.tl.server.node_id(), b.node_id()]);

    // Children of floating containers are not moved out of the container and
    // the focus does not leave the container.
    toplevel_set_floating(&run.state, a.clone(), true);
    client.sync().await;
    tassert!(a.tl_data().parent_is_float.get());
    a.clone().move_child(w2.tl.server.clone(), Direction::Left);
    client.sync().await;
    tassert_eq!(a.child_ids(), vec![w2.tl.server.node_id(), b.node_id()]);

    w2.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    run.cfg.focus(seat_id, JcDirection::Left)?;
    client.sync().await;
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        w2.surface.server.node_id(),
    );

    Ok(())
}
