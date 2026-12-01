use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainerChildType;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use std::rc::Rc;

testcase!();

/// Test that attention requests of children are tracked when children move
/// between containers.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat_id = ds.seat.id();

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;
    let root = w1.tl.container_parent()?;
    run.cfg.set_mono(seat_id, true)?;
    client.sync().await;
    tassert!(root.is_mono());
    tassert!(!root.child_is_visible(&*w1.tl.server)?);
    tassert!(!root.child_is_visible(&*w2.tl.server)?);

    for w in [&w1, &w2] {
        let token = client.get_activation_token().await?;
        client.activate(&w.surface, &token);
    }
    client.sync().await;
    tassert!(w1.tl.server.tl_data().wants_attention.get());
    tassert!(w2.tl.server.tl_data().wants_attention.get());
    tassert!(root.tl_data().wants_attention.get());
    tassert_eq!(
        root.child_ty(&*w1.tl.server)?,
        ContainerChildType::AttentionRequested,
    );

    let ws2 = ds.output.create_normal_workspace("2");
    w1.set_workspace(&ws2);
    client.sync().await;
    tassert_eq!(w1.workspace_id(), Some(ws2.id));
    tassert_eq!(
        root.child_ids(),
        vec![w2.tl.server.node_id(), w3.tl.server.node_id()],
    );
    tassert!(root.tl_data().wants_attention.get());
    let c2 = w1.tl.container_parent()?;
    tassert_ne!(c2.node_id(), root.node_id());
    tassert!(w1.tl.server.tl_data().wants_attention.get());
    tassert!(c2.tl_data().wants_attention.get());
    tassert_eq!(
        c2.child_ty(&*w1.tl.server)?,
        ContainerChildType::AttentionRequested,
    );

    Ok(())
}
