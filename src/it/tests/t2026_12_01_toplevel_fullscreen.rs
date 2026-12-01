use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::test_utils::test_workspace_node_ext::TestWorkspaceNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainerNode;
use crate::tree::ContainerSplit;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::NodeLayer;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::toplevel_create_split;
use std::rc::Rc;

testcase!();

fn first_valid_child(container: &ContainerNode) -> TestResult<Rc<dyn ToplevelNode>> {
    match container.children.iter_valid(LiveTL).next() {
        Some(child) => Ok(child.node.clone()),
        None => bail!("container does not have children"),
    }
}

/// Test the edge cases of fullscreening and un-fullscreening toplevels.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let ws1 = ds.output.workspace2()?;
    let ws2 = ds.output.create_normal_workspace("2");
    tassert!(ws1.node_state[LiveTL].visible.get());
    tassert!(!ws2.node_state[LiveTL].visible.get());

    let client = run.create_client()?;
    let win1 = client.create_window().await?;
    win1.map2().await?;
    let win2 = client.create_window().await?;
    win2.map2().await?;
    let tl1 = win1.tl.server.clone();
    let tl2 = win2.tl.server.clone();
    let root = ws1.container()?;
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        win2.surface.server.node_id(),
    );

    // Fullscreening a toplevel moves the focus of seats in the workspace to it.
    tl1.clone().tl_set_fullscreen(true, None);
    tassert!(tl1.tl_data().is_fullscreen[LiveTL].get());
    tassert_eq!(
        ws1.node_state[LiveTL].fullscreen.get().map(|f| f.node_id()),
        Some(tl1.node_id()),
    );
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        win1.surface.server.node_id(),
    );
    tassert_eq!(tl1.tl_data().node_layer().layer(), NodeLayer::Fullscreen);

    let placeholder = first_valid_child(&root)?;
    tassert!(placeholder.node_is_placeholder());

    // The placeholder follows the title of the fullscreened toplevel.
    win1.tl.core.set_title("fullscreen title");
    client.sync().await;
    tassert_eq!(&*placeholder.tl_data().title.borrow(), "fullscreen title");

    // A workspace can only have one fullscreen toplevel.
    tl2.clone().tl_set_fullscreen(true, None);
    tassert!(!tl2.tl_data().is_fullscreen[LiveTL].get());

    // Placeholders cannot be fullscreened.
    placeholder
        .clone()
        .tl_set_fullscreen(true, Some(ws2.clone()));
    tassert!(ws2.node_state[LiveTL].fullscreen.is_none());
    tassert!(!placeholder.tl_data().is_fullscreen[LiveTL].get());

    // A fullscreened toplevel cannot be fullscreened again.
    tl1.clone().tl_set_fullscreen(true, Some(ws2.clone()));
    tassert!(ws2.node_state[LiveTL].fullscreen.is_none());

    tl1.clone().tl_set_fullscreen(false, None);
    tassert!(!tl1.tl_data().is_fullscreen[LiveTL].get());
    tassert!(ws1.node_state[LiveTL].fullscreen.is_none());
    tassert_eq!(root.child_ids(), [tl1.node_id(), tl2.node_id()]);
    tassert_eq!(tl1.tl_data().node_layer().layer(), NodeLayer::Tiled);

    // Unfullscreening a toplevel that is not fullscreen does nothing.
    tl1.clone().tl_set_fullscreen(false, None);
    tassert_eq!(root.child_ids(), [tl1.node_id(), tl2.node_id()]);

    // The root container of a workspace cannot be fullscreened.
    root.clone().tl_set_fullscreen(true, None);
    tassert!(!root.tl_data().is_fullscreen[LiveTL].get());
    tassert!(ws1.node_state[LiveTL].fullscreen.is_none());

    // Nested containers can be fullscreened.
    toplevel_create_split(&run.state, tl1.clone(), ContainerSplit::Vertical);
    let nested = win1.tl.container_parent()?;
    tassert!(nested.node_id() != root.node_id());
    nested.clone().tl_set_fullscreen(true, None);
    tassert!(nested.tl_data().is_fullscreen[LiveTL].get());
    tassert!(tl1.tl_data().self_or_ancestor_is_fullscreen.get());
    tassert!(!tl1.tl_data().is_fullscreen[LiveTL].get());
    tassert_eq!(tl1.tl_data().node_layer().layer(), NodeLayer::Fullscreen);
    tassert_eq!(
        ws1.node_state[LiveTL].fullscreen.get().map(|f| f.node_id()),
        Some(nested.node_id()),
    );
    nested.clone().tl_set_fullscreen(false, None);
    tassert!(!nested.tl_data().is_fullscreen[LiveTL].get());
    tassert!(!tl1.tl_data().self_or_ancestor_is_fullscreen.get());
    tassert_eq!(root.child_ids(), [nested.node_id(), tl2.node_id()]);

    // Fullscreening on an invisible workspace.
    win2.set_workspace(&ws2);
    tassert_eq!(win2.workspace_id(), Some(ws2.id));
    tl2.clone().tl_set_fullscreen(true, None);
    tassert!(tl2.tl_data().is_fullscreen[LiveTL].get());
    tassert_eq!(
        ws2.node_state[LiveTL].fullscreen.get().map(|f| f.node_id()),
        Some(tl2.node_id()),
    );
    tassert!(!tl2.node_visible(LiveTL));

    // If the placeholder is destroyed while the toplevel is fullscreen, the
    // toplevel is mapped tiled when it is unfullscreened.
    let ws2_container = ws2.container()?;
    let placeholder = first_valid_child(&ws2_container)?;
    tassert!(placeholder.node_is_placeholder());
    placeholder.clone().tl_close();
    client.sync().await;
    tassert!(placeholder.tl_data().parent.is_none());
    tl2.clone().tl_set_fullscreen(false, None);
    tassert!(!tl2.tl_data().is_fullscreen[LiveTL].get());
    tassert!(ws2.node_state[LiveTL].fullscreen.is_none());
    tassert_eq!(win2.workspace_id(), Some(ws1.id));
    tassert_eq!(nested.child_ids(), [tl1.node_id(), tl2.node_id()]);

    // Fullscreen the toplevel on a different workspace and focus the placeholder
    // that it left behind. Unfullscreening moves the focus back to the
    // toplevel.
    tassert!(ws2.node_state[LiveTL].fullscreen.is_none());
    tl1.clone().tl_set_fullscreen(true, Some(ws2.clone()));
    tassert!(tl1.tl_data().is_fullscreen[LiveTL].get());
    tassert_eq!(win1.workspace_id(), Some(ws2.id));
    let placeholder = first_valid_child(&nested)?;
    tassert!(placeholder.node_is_placeholder());
    tassert!(placeholder.node_visible(LiveTL));
    tassert!(!placeholder.tl_data().active());
    placeholder
        .clone()
        .node_do_focus_dyn(&ds.seat, Direction::Unspecified);
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), placeholder.node_id(),);
    tassert!(placeholder.tl_data().active());
    tl1.clone().tl_set_fullscreen(false, None);
    tassert!(!tl1.tl_data().is_fullscreen[LiveTL].get());
    tassert_eq!(win1.workspace_id(), Some(ws1.id));
    tassert_eq!(nested.child_ids(), [tl1.node_id(), tl2.node_id()]);
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        win1.surface.server.node_id(),
    );

    // Unfullscreening a toplevel whose fullscreen data is missing does
    // nothing.
    tl1.tl_data().is_fullscreen[LiveTL].set(true);
    tl1.clone().tl_set_fullscreen(false, None);
    tassert!(tl1.tl_data().is_fullscreen[LiveTL].get());
    tl1.tl_data().is_fullscreen[LiveTL].set(false);
    tassert_eq!(nested.child_ids(), [tl1.node_id(), tl2.node_id()]);

    Ok(())
}
