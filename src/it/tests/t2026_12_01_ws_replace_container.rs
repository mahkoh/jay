use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::test_utils::test_workspace_node_ext::TestWorkspaceNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainingNode;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::Axis;
use jay_config::Direction;
use std::rc::Rc;

testcase!();

/// Test replacing and removing the root container of a workspace.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let tl = win.tl.server.clone();
    let ws = ds.output.workspace2()?;
    let root = ws.container()?;
    tassert_eq!(root.child_ids(), vec![tl.node_id()]);

    run.cfg.move_(ds.seat.id(), Direction::Left)?;
    client.sync().await;
    tassert_eq!(ws.container()?.node_id(), root.node_id());
    tassert_eq!(win.tl.container_parent()?.node_id(), root.node_id());
    tassert_eq!(root.child_ids(), vec![tl.node_id()]);

    run.cfg.focus_parent(ds.seat.id())?;
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), root.node_id());
    run.cfg.create_split(ds.seat.id(), Axis::Vertical)?;
    client.sync().await;
    let new_root = ws.container()?;
    tassert_ne!(new_root.node_id(), root.node_id());
    tassert_eq!(new_root.child_ids(), vec![root.node_id()]);
    tassert_eq!(root.child_ids(), vec![tl.node_id()]);
    let parent = root.tl_data().parent.get().map(|p| p.node_id());
    tassert_eq!(parent, Some(new_root.node_id()));
    tassert!(new_root.node_visible(LiveTL));
    tassert!(root.node_visible(LiveTL));
    tassert!(tl.node_visible(LiveTL));
    tassert_eq!(
        new_root.node_absolute_position(LiveTL),
        ws.node_state[LiveTL].position.get(),
    );

    ws.clone().cnode_replace_child(&*root, tl.clone());
    tassert_eq!(ws.container()?.node_id(), new_root.node_id());

    ws.clone().cnode_replace_child(&*new_root, tl.clone());
    tassert_eq!(ws.container()?.node_id(), new_root.node_id());

    ws.clone().cnode_remove_child2(&*tl, false);
    tassert_eq!(ws.container()?.node_id(), new_root.node_id());
    tassert_eq!(root.child_ids(), vec![tl.node_id()]);

    Ok(())
}
