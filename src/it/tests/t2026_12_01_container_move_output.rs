use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::Direction as JcDirection;
use std::rc::Rc;

testcase!();

/// Test moving children and the focus out of containers onto neighboring
/// outputs.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat_id = ds.seat.id();
    let (_vo, o2) = run.create_virtual_output("right", 0).await?;
    let o1pos = ds.output.node_state[LiveTL].pos.get();
    o2.set_position(o1pos.x2(), o1pos.y1());

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    client.sync().await;
    let ws1 = ds.output.workspace2()?;
    let c1 = w1.tl.container_parent()?;
    tassert_eq!(
        c1.child_ids(),
        vec![w1.tl.server.node_id(), w2.tl.server.node_id()],
    );
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        w2.surface.server.node_id(),
    );

    // Moving the last child to the right moves it onto the empty output to the
    // right.
    run.cfg.seat_move(seat_id, JcDirection::Right)?;
    client.sync().await;
    let ws2 = o2.workspace2()?;
    tassert_eq!(w2.workspace_id(), Some(ws2.id));
    tassert_eq!(c1.child_ids(), vec![w1.tl.server.node_id()]);

    // Moving the focus to the right from the last child focuses the output to
    // the right.
    w1.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    run.cfg.focus(seat_id, JcDirection::Right)?;
    client.sync().await;
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        w2.surface.server.node_id(),
    );

    // Moving the only child of a root container to the right prepends it to the
    // container on the output to the right.
    w1.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    run.cfg.seat_move(seat_id, JcDirection::Right)?;
    client.sync().await;
    let c2 = w2.tl.container_parent()?;
    tassert_eq!(
        c2.child_ids(),
        vec![w1.tl.server.node_id(), w2.tl.server.node_id()],
    );
    tassert_eq!(w1.workspace_id(), Some(ws2.id));
    tassert!(ws1.node_state[LiveTL].container.is_none());

    // Moving the first child to the left moves it onto the empty output to the
    // left.
    w1.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    run.cfg.seat_move(seat_id, JcDirection::Left)?;
    client.sync().await;
    tassert_eq!(w1.workspace_id(), Some(ws1.id));
    let c3 = w1.tl.container_parent()?;
    tassert_eq!(c3.child_ids(), vec![w1.tl.server.node_id()]);

    // Moving the only child of a root container to the left appends it to the
    // container on the output to the left.
    w2.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    run.cfg.seat_move(seat_id, JcDirection::Left)?;
    client.sync().await;
    tassert_eq!(w2.workspace_id(), Some(ws1.id));
    tassert_eq!(
        c3.child_ids(),
        vec![w1.tl.server.node_id(), w2.tl.server.node_id()],
    );

    // Moving a child onto an output whose container is hidden by a fullscreen
    // window focuses that workspace.
    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;
    w3.set_workspace(&ws2);
    client.sync().await;
    tassert_eq!(w3.workspace_id(), Some(ws2.id));
    w1.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    run.cfg.set_fullscreen(seat_id, true)?;
    client.sync().await;
    tassert!(w1.tl.server.tl_data().is_fullscreen[LiveTL].get());
    tassert!(!ws1.container_visible());
    w3.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        w3.surface.server.node_id(),
    );
    run.cfg.seat_move(seat_id, JcDirection::Left)?;
    client.sync().await;
    tassert_eq!(w3.workspace_id(), Some(ws1.id));
    tassert_eq!(c3.child_ids().last().copied(), Some(w3.tl.server.node_id()),);
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        w1.surface.server.node_id(),
    );

    Ok(())
}
