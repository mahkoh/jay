use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainerSplit;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::Axis;
use std::rc::Rc;

testcase!();

/// Test that moving a window across the workspace root wraps the root in a new
/// root that splits along the move.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;

    let win1 = client.create_window().await?;
    win1.map2().await?;
    let win2 = client.create_window().await?;
    win2.map2().await?;
    client.sync().await;

    run.cfg.create_split(ds.seat.id(), Axis::Vertical)?;
    client.sync().await;
    let win3 = client.create_window().await?;
    win3.map2().await?;
    client.sync().await;

    // current state: `H[ win1, V[ win2, win3 ] ]`
    let root = win1.tl.container_parent()?;
    let inner = win2.tl.container_parent()?;
    tassert_eq!(
        root.child_ids(),
        vec![win1.tl.server.node_id(), inner.node_id()]
    );
    tassert_eq!(
        inner.child_ids(),
        vec![win2.tl.server.node_id(), win3.tl.server.node_id()],
    );

    // No ancestor of win3 runs vertically, so moving it down out of the inner
    // container creates a vertical root below which it is placed.
    inner
        .clone()
        .move_child(win3.tl.server.clone(), Direction::Down);
    client.sync().await;
    let new_root = win3.tl.container_parent()?;
    tassert_ne!(new_root.node_id(), root.node_id());
    tassert_eq!(
        new_root.node_state[LiveTL].split.get(),
        ContainerSplit::Vertical,
    );
    tassert_eq!(
        new_root.child_ids(),
        vec![root.node_id(), win3.tl.server.node_id()],
    );
    tassert_eq!(
        root.child_ids(),
        vec![win1.tl.server.node_id(), inner.node_id()]
    );
    tassert_eq!(inner.child_ids(), vec![win2.tl.server.node_id()]);
    tassert_eq!(
        ds.output
            .workspace()
            .and_then(|ws| ws.node_state[LiveTL].container.get())
            .map(|c| c.node_id()),
        Some(new_root.node_id()),
    );

    // The root's children run vertically, so moving win3 further down leaves
    // the tree unchanged: there is no output below.
    new_root
        .clone()
        .move_child(win3.tl.server.clone(), Direction::Down);
    client.sync().await;
    tassert_eq!(win3.tl.container_parent()?.node_id(), new_root.node_id());
    tassert_eq!(
        new_root.child_ids(),
        vec![root.node_id(), win3.tl.server.node_id()],
    );

    // Moving win3 right out of the vertical root wraps it in a horizontal one.
    new_root
        .clone()
        .move_child(win3.tl.server.clone(), Direction::Right);
    client.sync().await;
    let newer_root = win3.tl.container_parent()?;
    tassert_ne!(newer_root.node_id(), new_root.node_id());
    tassert_eq!(
        newer_root.node_state[LiveTL].split.get(),
        ContainerSplit::Horizontal,
    );
    tassert_eq!(
        newer_root.child_ids(),
        vec![new_root.node_id(), win3.tl.server.node_id()],
    );
    tassert_eq!(new_root.child_ids(), vec![root.node_id()]);

    Ok(())
}
