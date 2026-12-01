use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

/// Test adding a child to a mono container on a hidden workspace and
/// rendering titles without a render context.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat_id = ds.seat.id();

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    client.sync().await;

    let root = w1.tl.container_parent()?;
    root.set_mono(Some(&*w1.tl.server));
    client.sync().await;
    tassert!(root.is_mono());

    let ws1 = ds.output.workspace2()?;
    run.cfg.show_workspace(seat_id, "2")?;
    client.sync().await;
    tassert!(!root.node_visible(LiveTL));

    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;
    tassert_ne!(w3.workspace_id(), Some(ws1.id));

    w3.set_workspace(&ws1);
    client.sync().await;
    tassert_eq!(w3.tl.container_parent()?.node_id(), root.node_id());
    let mono_child = root.node_state[LiveTL]
        .mono_child
        .get()
        .map(|c| c.node.node_id());
    tassert_eq!(mono_child, Some(w3.tl.server.node_id()));
    tassert!(!root.child_is_visible(&*w3.tl.server)?);
    tassert!(!root.child_is_visible(&*w1.tl.server)?);

    run.cfg.show_workspace(seat_id, "")?;
    client.sync().await;
    tassert!(root.node_visible(LiveTL));
    tassert!(root.child_is_visible(&*w3.tl.server)?);

    let ctx = run.state.render_ctx.get();
    tassert!(ctx.is_some());
    run.state.set_render_ctx(None);
    client.sync().await;
    for child in root.children.iter_valid(LiveTL) {
        tassert!(child.rd.is_empty());
    }
    run.state.set_render_ctx(ctx);
    client.sync().await;

    Ok(())
}
