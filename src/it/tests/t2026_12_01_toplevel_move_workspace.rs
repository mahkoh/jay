use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::test_utils::test_workspace_node_ext::TestWorkspaceNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainerSplit;
use crate::tree::ContainerTarget;
use crate::tree::ContainingNode;
use crate::tree::NodeBase;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::toplevel_create_split;
use crate::tree::toplevel_set_target_mono;
use crate::utils::rc_eq::rc_eq;
use std::rc::Rc;

testcase!();

/// Test moving fullscreen and floating toplevels between workspaces and the
/// operations that are ignored for fullscreen toplevels.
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

    // Moving a toplevel to its own workspace does nothing.
    let parent = win1.tl.container_parent()?;
    win1.set_workspace(&ws1);
    tassert_eq!(win1.workspace_id(), Some(ws1.id));
    tassert!(rc_eq(&win1.tl.container_parent()?, &parent));

    // A toplevel on an invisible workspace that requested attention stops
    // requesting attention when it becomes visible.
    win2.set_workspace(&ws2);
    tassert!(!tl2.node_visible(LiveTL));
    tl2.tl_data().request_attention(&*tl2);
    tassert!(tl2.tl_data().wants_attention.get());
    run.state.show_workspace2(None, &ds.output, &ws2);
    tassert!(tl2.node_visible(LiveTL));
    tassert!(!tl2.tl_data().wants_attention.get());
    run.state.show_workspace2(None, &ds.output, &ws1);
    tassert!(!tl2.node_visible(LiveTL));

    // Moving a fullscreen toplevel to a workspace that has a fullscreen
    // toplevel replaces that toplevel.
    tl2.clone().tl_set_fullscreen(true, None);
    tassert!(tl2.tl_data().is_fullscreen[LiveTL].get());
    tl1.clone().tl_set_fullscreen(true, None);
    tassert!(tl1.tl_data().is_fullscreen[LiveTL].get());
    win1.set_workspace(&ws2);
    tassert_eq!(win1.workspace_id(), Some(ws2.id));
    tassert!(tl1.tl_data().is_fullscreen[LiveTL].get());
    tassert!(!tl2.tl_data().is_fullscreen[LiveTL].get());
    tassert_eq!(
        ws2.node_state[LiveTL].fullscreen.get().map(|f| f.node_id()),
        Some(tl1.node_id()),
    );
    tassert!(ws1.node_state[LiveTL].fullscreen.is_none());

    // Moving a fullscreen toplevel to a workspace without a fullscreen
    // toplevel.
    win1.set_workspace(&ws1);
    tassert_eq!(win1.workspace_id(), Some(ws1.id));
    tassert!(tl1.tl_data().is_fullscreen[LiveTL].get());
    tassert_eq!(
        ws1.node_state[LiveTL].fullscreen.get().map(|f| f.node_id()),
        Some(tl1.node_id()),
    );
    tassert!(ws2.node_state[LiveTL].fullscreen.is_none());

    // Fullscreen toplevels can be neither floated nor split.
    win1.set_floating(true);
    tassert!(!tl1.tl_data().parent_is_float.get());
    toplevel_create_split(&run.state, dyn_tl1.clone(), ContainerSplit::Vertical);
    tassert!(
        tl1.tl_data()
            .parent
            .get()
            .is_some_and(|p| p.node_is_workspace())
    );
    tassert!(tl1.tl_data().is_fullscreen[LiveTL].get());
    tl1.clone().tl_set_fullscreen(false, None);
    tassert!(!tl1.tl_data().is_fullscreen[LiveTL].get());

    // Floating a floating toplevel does nothing.
    win2.set_floating(true);
    let float = win2.tl.float_parent()?;
    win2.set_floating(true);
    tassert!(rc_eq(&win2.tl.float_parent()?, &float));

    // Pinning a toplevel pins its float.
    tassert!(!tl2.tl_pinned());
    tl2.tl_set_pinned(true, true);
    tassert!(tl2.tl_data().pinned.get());
    tassert!(float.cnode_pinned());
    tassert!(tl2.tl_pinned());
    tl2.tl_set_pinned(true, false);
    tassert!(!tl2.tl_data().pinned.get());
    tassert!(!float.cnode_pinned());
    tassert!(!tl2.tl_pinned());

    // Moving a floating toplevel to another workspace keeps it floating.
    tassert_eq!(win2.workspace_id(), Some(ws2.id));
    win2.set_workspace(&ws1);
    tassert_eq!(win2.workspace_id(), Some(ws1.id));
    tassert!(tl2.tl_data().parent_is_float.get());
    tassert!(!rc_eq(&win2.tl.float_parent()?, &float));

    // If the split reuses the container, creating a split in a container with
    // a single child only changes the split of the container.
    let root = ws1.container()?;
    tassert_eq!(root.child_ids(), [tl1.node_id()]);
    tassert_eq!(
        root.node_state[LiveTL].split.get(),
        ContainerSplit::Horizontal
    );
    run.state.split_reuses_container.set(true);
    toplevel_create_split(&run.state, dyn_tl1.clone(), ContainerSplit::Vertical);
    tassert_eq!(
        root.node_state[LiveTL].split.get(),
        ContainerSplit::Vertical
    );
    tassert!(rc_eq(&win1.tl.container_parent()?, &root));
    run.state.split_reuses_container.set(false);

    // A container can be made mono by targeting itself.
    let dyn_root: Rc<dyn ToplevelNode> = root.clone();
    tassert!(!root.is_mono());
    toplevel_set_target_mono(&dyn_root, ContainerTarget::Itself, true);
    tassert!(root.is_mono());
    toplevel_set_target_mono(&dyn_root, ContainerTarget::Itself, false);
    tassert!(!root.is_mono());

    Ok(())
}
