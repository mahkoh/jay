use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainerNode;
use crate::tree::ContainerSplit;
use crate::tree::ContainingNode;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::PlaceholderNode;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use std::rc::Rc;

testcase!();

/// Test moving children and the focus in a container that has no parent.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    client.sync().await;
    let ws = ds.output.workspace2()?;

    let p1 = Rc::new_cyclic(|weak| PlaceholderNode::new_empty(&run.state, weak));
    let p2 = Rc::new_cyclic(|weak| PlaceholderNode::new_empty(&run.state, weak));
    let c = ContainerNode::new(&run.state, &ws, p1.clone(), ContainerSplit::Horizontal);
    client.sync().await;
    tassert!(c.tl_data().parent.is_none());

    c.clone().move_child(p1.clone(), Direction::Left);
    client.sync().await;
    tassert_eq!(c.child_ids(), vec![p1.node_id()]);
    tassert_eq!(
        p1.tl_data().parent.get().map(|p| p.node_id()),
        Some(c.node_id())
    );

    c.clone()
        .move_focus_from_child(&ds.seat, &*p1, Direction::Up);
    client.sync().await;
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        w1.surface.server.node_id(),
    );

    c.append_child(p2.clone());
    client.sync().await;
    tassert_eq!(c.child_ids(), vec![p1.node_id(), p2.node_id()]);

    c.clone().move_child(p2.clone(), Direction::Right);
    client.sync().await;
    tassert_eq!(c.child_ids(), vec![p1.node_id(), p2.node_id()]);

    c.clone().cnode_remove_child(&*p1);
    c.clone().cnode_remove_child(&*p2);
    client.sync().await;
    tassert!(c.child_ids().is_empty());
    p1.tl_destroy();
    p2.tl_destroy();
    client.sync().await;

    Ok(())
}
