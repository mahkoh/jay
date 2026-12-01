use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeId;
use crate::tree::PlaceholderNode;
use crate::tree::ToplevelData;
use crate::tree::ToplevelType;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;
use std::rc::Weak;

testcase!();

/// Test detaching toplevel data whose node no longer exists.
async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let node = Rc::new_cyclic(|weak| PlaceholderNode::new_empty(&run.state, weak));
    let node_id: NodeId = run.state.node_ids.next();
    let data = ToplevelData::new(
        &run.state,
        "orphan".to_string(),
        None,
        ToplevelType::Container,
        node_id,
        &Weak::<PlaceholderNode>::new(),
    );
    tassert!(data.slf.upgrade().is_none());
    let identifier = data.identifier.get();
    tassert!(run.state.toplevels.get(&identifier).is_some());

    data.is_root_container[LiveTL].set(true);
    data.is_overlay_root_container[LiveTL].set(true);
    data.detach_node(&*node);
    tassert!(!data.is_root_container[LiveTL].get());
    tassert!(!data.is_overlay_root_container[LiveTL].get());
    tassert!(data.workspace[LiveTL].is_none());

    drop(data);
    tassert!(run.state.toplevels.get(&identifier).is_none());

    Ok(())
}
