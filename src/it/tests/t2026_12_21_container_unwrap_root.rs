use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainerMonoStyle;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

/// Test that a workspace root left with a single container is replaced by that
/// container.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;

    let win1 = client.create_window().await?;
    win1.map2().await?;
    let win2 = client.create_window().await?;
    win2.map2().await?;
    client.sync().await;

    let stack = win1.tl.container_parent()?;
    stack.set_mono_style(ContainerMonoStyle::Stacked);
    stack.set_mono(Some(&*win2.tl.server));
    client.sync().await;

    // Moving win2 down out of the stack wraps the stack in a vertical root.
    stack
        .clone()
        .move_child(win2.tl.server.clone(), Direction::Down);
    client.sync().await;
    let root = win2.tl.container_parent()?;
    tassert_ne!(root.node_id(), stack.node_id());
    tassert_eq!(
        root.child_ids(),
        vec![stack.node_id(), win2.tl.server.node_id()],
    );

    // Moving win2 back up into the stack leaves the root with only the stack,
    // which then becomes the root again.
    root.clone()
        .move_child(win2.tl.server.clone(), Direction::Up);
    client.sync().await;
    tassert_eq!(win2.tl.container_parent()?.node_id(), stack.node_id());
    tassert_eq!(
        stack.child_ids(),
        vec![win1.tl.server.node_id(), win2.tl.server.node_id()],
    );
    tassert!(stack.is_mono());
    tassert_eq!(
        ds.output
            .workspace()
            .and_then(|ws| ws.node_state[LiveTL].container.get())
            .map(|c| c.node_id()),
        Some(stack.node_id()),
    );

    Ok(())
}
