use crate::globals::Singleton;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::ExtWorkspaceManagerV1Id;
use std::rc::Rc;

testcase!();

/// Test that attention requests of tiled and fullscreen windows on a hidden workspace
/// mark the workspace as urgent.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "2")?;

    let client = run.create_client()?;
    let win_a = client.create_window().await?;
    win_a.map2().await?;
    let win_b = client.create_window().await?;
    win_b.map2().await?;
    let ws2 = ds.output.workspace2()?;
    tassert_eq!(ws2.name.as_str(), "2");

    run.cfg.show_workspace(ds.seat.id(), "1")?;
    client.sync().await;
    tassert!(!ws2.node_state[LiveTL].visible.get());

    let ext_client = run.create_client()?;
    let _manager: ExtWorkspaceManagerV1Id = ext_client.bind(Singleton::ExtWorkspaceManagerV1);
    ext_client.sync().await;
    tassert_eq!(ws2.ext_workspaces.len(), 1);
    tassert!(!ws2.attention_requests.active());

    let token = client.get_activation_token().await?;
    client.activate(&win_b.surface, &token);
    client.sync().await;
    tassert!(win_b.tl.server.tl_data().wants_attention.get());
    tassert!(ws2.attention_requests.active());

    win_b.tl.server.clone().tl_set_fullscreen(true, None);
    client.sync().await;
    tassert!(win_b.tl.server.tl_data().is_fullscreen[LiveTL].get());
    tassert_eq!(
        ws2.node_state[LiveTL].fullscreen.get().map(|n| n.node_id()),
        Some(win_b.tl.server.node_id()),
    );
    tassert!(!win_b.tl.server.node_visible(LiveTL));
    tassert!(ws2.attention_requests.active());

    let token = client.get_activation_token().await?;
    client.activate(&win_a.surface, &token);
    client.sync().await;
    tassert!(win_a.tl.server.tl_data().wants_attention.get());
    tassert!(ws2.attention_requests.active());

    win_b.tl.server.clone().tl_set_fullscreen(false, None);
    client.sync().await;
    tassert!(!win_b.tl.server.tl_data().is_fullscreen[LiveTL].get());
    tassert!(ws2.node_state[LiveTL].fullscreen.is_none());
    tassert_eq!(ds.output.workspace2()?.id, ws2.id);
    tassert!(win_a.tl.server.node_visible(LiveTL));
    tassert!(win_b.tl.server.node_visible(LiveTL));
    tassert!(!win_a.tl.server.tl_data().wants_attention.get());
    tassert!(!win_b.tl.server.tl_data().wants_attention.get());
    tassert!(!ws2.attention_requests.active());

    Ok(())
}
