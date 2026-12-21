use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainerMonoStyle;
use crate::tree::ContainerSplit;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

/// Test that moving the last window of a stacked workspace root down moves it
/// out of the stack, below it.
async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let client = run.create_client()?;

    let win1 = client.create_window().await?;
    win1.map2().await?;
    let win2 = client.create_window().await?;
    win2.map2().await?;
    client.sync().await;

    let root = win1.tl.container_parent()?;
    root.set_mono_style(ContainerMonoStyle::Stacked);
    root.set_mono(Some(&*win2.tl.server));
    client.sync().await;
    tassert!(root.is_mono());
    tassert_eq!(
        root.child_ids(),
        vec![win1.tl.server.node_id(), win2.tl.server.node_id()],
    );

    root.clone()
        .move_child(win2.tl.server.clone(), Direction::Down);
    client.sync().await;
    let new_root = win2.tl.container_parent()?;
    tassert_ne!(new_root.node_id(), root.node_id());
    tassert!(!new_root.is_mono());
    tassert_eq!(
        new_root.node_state[LiveTL].split.get(),
        ContainerSplit::Vertical,
    );
    tassert_eq!(
        new_root.child_ids(),
        vec![root.node_id(), win2.tl.server.node_id()],
    );
    tassert!(root.is_mono());
    tassert_eq!(root.child_ids(), vec![win1.tl.server.node_id()]);

    Ok(())
}
