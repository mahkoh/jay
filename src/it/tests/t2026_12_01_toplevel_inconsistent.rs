use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainerSplit;
use crate::tree::NodeBase;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::toplevel_create_split;
use std::rc::Rc;

testcase!();

/// Test that toplevel operations do not modify the tree if the toplevel or its
/// workspace are in an inconsistent state.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let ws1 = ds.output.workspace2()?;
    let ws2 = ds.output.create_normal_workspace("2");

    let client = run.create_client()?;
    let win1 = client.create_window().await?;
    win1.map2().await?;
    let win2 = client.create_window().await?;
    win2.map2().await?;
    let tl1 = win1.tl.server.clone();
    let tl2 = win2.tl.server.clone();
    let dyn_tl1: Rc<dyn ToplevelNode> = tl1.clone();

    // A toplevel that has a workspace but no parent is neither split nor moved.
    let parent = tl1.tl_data().parent.take();
    tassert!(parent.is_some());
    toplevel_create_split(&run.state, dyn_tl1.clone(), ContainerSplit::Vertical);
    tassert!(tl1.tl_data().parent.is_none());
    win1.set_workspace(&ws2);
    tassert_eq!(win1.workspace_id(), Some(ws1.id));
    tl1.tl_data().parent.set(parent);

    // A toplevel that has a parent but no workspace is not floated.
    let ws = tl1.tl_data().workspace[LiveTL].take();
    tassert!(ws.is_some());
    win1.set_floating(true);
    tassert!(!tl1.tl_data().parent_is_float.get());
    tassert!(win1.tl.container_parent().is_ok());
    tl1.tl_data().workspace[LiveTL].set(ws);

    // The workspace has a different fullscreen node attached.
    tl2.clone().tl_set_fullscreen(true, None);
    tassert!(tl2.tl_data().is_fullscreen[LiveTL].get());
    ws1.set_fullscreen_node(&dyn_tl1);
    tl2.clone().tl_set_fullscreen(false, None);
    tassert!(!tl2.tl_data().is_fullscreen[LiveTL].get());
    tassert_eq!(
        ws1.node_state[LiveTL].fullscreen.get().map(|f| f.node_id()),
        Some(tl1.node_id()),
    );
    ws1.remove_fullscreen_node();

    // A fullscreen toplevel is not moved to a workspace whose fullscreen node
    // cannot be unfullscreened.
    let dyn_tl2: Rc<dyn ToplevelNode> = tl2.clone();
    tl1.clone().tl_set_fullscreen(true, None);
    tassert!(tl1.tl_data().is_fullscreen[LiveTL].get());
    ws2.set_fullscreen_node(&dyn_tl2);
    win1.set_workspace(&ws2);
    tassert_eq!(win1.workspace_id(), Some(ws1.id));
    tassert!(tl1.tl_data().is_fullscreen[LiveTL].get());
    ws2.remove_fullscreen_node();
    tl1.clone().tl_set_fullscreen(false, None);
    tassert!(!tl1.tl_data().is_fullscreen[LiveTL].get());

    // A fullscreen toplevel is not moved to another workspace if it cannot be
    // unfullscreened.
    tl1.tl_data().is_fullscreen[LiveTL].set(true);
    win1.set_workspace(&ws2);
    tassert_eq!(win1.workspace_id(), Some(ws1.id));
    tl1.tl_data().is_fullscreen[LiveTL].set(false);

    // The workspace has no fullscreen node attached.
    tl1.clone().tl_set_fullscreen(true, Some(ws2.clone()));
    tassert!(tl1.tl_data().is_fullscreen[LiveTL].get());
    ws2.remove_fullscreen_node();
    tl1.clone().tl_set_fullscreen(false, None);
    tassert!(!tl1.tl_data().is_fullscreen[LiveTL].get());
    tassert!(ws2.node_state[LiveTL].fullscreen.is_none());
    tassert_eq!(win1.workspace_id(), Some(ws2.id));

    Ok(())
}
