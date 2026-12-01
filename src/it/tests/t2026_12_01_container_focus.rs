use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::test_utils::test_window::TestWindow;
use crate::it::testrun::TestRun;
use crate::tree::ContainerSplit;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::NodeId;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::Axis;
use jay_config::Direction as JcDirection;
use jay_config::input::LayerDirection;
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
    let w4 = client.create_window().await?;
    w4.map2().await?;
    client.sync().await;
    w2.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    run.cfg.create_split(seat, Axis::Horizontal)?;
    client.sync().await;
    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;

    let root = w1.tl.container_parent()?;
    let nested = w2.tl.container_parent()?;
    tassert_eq!(w3.tl.container_parent()?.node_id(), nested.node_id());
    tassert_eq!(
        root.child_ids(),
        vec![
            w1.tl.server.node_id(),
            nested.node_id(),
            w4.tl.server.node_id(),
        ],
    );

    let kb_tl = || -> Option<NodeId> {
        ds.seat
            .get_keyboard_node()
            .node_toplevel()
            .map(|tl| tl.node_id())
    };
    let focus = |w: &TestWindow| {
        w.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    };

    focus(&w1);
    run.cfg.focus(seat, JcDirection::Right)?;
    client.sync().await;
    tassert_eq!(kb_tl(), Some(w2.tl.server.node_id()));
    focus(&w4);
    run.cfg.focus(seat, JcDirection::Left)?;
    client.sync().await;
    tassert_eq!(kb_tl(), Some(w3.tl.server.node_id()));

    root.set_split(ContainerSplit::Vertical);
    nested.set_split(ContainerSplit::Vertical);
    client.sync().await;
    focus(&w1);
    run.cfg.focus(seat, JcDirection::Down)?;
    client.sync().await;
    tassert_eq!(kb_tl(), Some(w2.tl.server.node_id()));
    focus(&w4);
    run.cfg.focus(seat, JcDirection::Up)?;
    client.sync().await;
    tassert_eq!(kb_tl(), Some(w3.tl.server.node_id()));

    run.cfg.focus_parent(seat)?;
    client.sync().await;
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), nested.node_id());
    tassert_eq!(
        ds.seat.get_keyboard_workspace().map(|ws| ws.id),
        w1.workspace_id(),
    );
    tassert_eq!(
        ds.seat.get_keyboard_output().map(|o| o.id),
        Some(ds.output.id),
    );
    run.cfg.seat_focus_tiles(seat)?;
    client.sync().await;
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), nested.node_id());

    run.cfg.seat_close(seat)?;
    client.sync().await;
    tassert!(w2.tl.core.close_requested.get());
    tassert!(w3.tl.core.close_requested.get());
    tassert!(!w1.tl.core.close_requested.get());
    tassert!(!w4.tl.core.close_requested.get());

    run.cfg.seat_focus_layer_rel(seat, LayerDirection::Above)?;
    client.sync().await;
    tassert_eq!(
        Some(ds.seat.get_keyboard_node().node_id()),
        ds.output.node_state[LiveTL]
            .workspace
            .get()
            .map(|ws| ws.node_id()),
    );

    focus(&w1);
    client.sync().await;
    tassert_eq!(kb_tl(), Some(w1.tl.server.node_id()));

    Ok(())
}
