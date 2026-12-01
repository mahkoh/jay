use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::ContainingNode;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::NodeId;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::Axis;
use jay_config::input::Timeline;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = ds.seat.id();

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    client.sync().await;
    run.cfg.create_split(seat, Axis::Horizontal)?;
    client.sync().await;
    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;

    let root = w1.tl.container_parent()?;
    let nested = w2.tl.container_parent()?;
    tassert_eq!(w3.tl.container_parent()?.node_id(), nested.node_id());
    let mono_child = || -> Option<NodeId> {
        root.node_state[LiveTL]
            .mono_child
            .get()
            .map(|c| c.node.node_id())
    };

    run.cfg.focus_parent(seat)?;
    client.sync().await;
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), nested.node_id());
    w1.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;

    root.set_mono(Some(&*w1.tl.server));
    client.sync().await;
    tassert!(!nested.node_visible(LiveTL));

    run.cfg.seat_focus_history(seat, Timeline::Older)?;
    client.sync().await;
    tassert_eq!(mono_child(), Some(nested.node_id()));
    tassert!(nested.node_visible(LiveTL));
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), nested.node_id());

    let ws1 = w1.workspace_id();
    run.cfg.show_workspace(seat, "2")?;
    client.sync().await;
    tassert!(!nested.node_visible(LiveTL));
    nested.node_make_visible();
    client.sync().await;
    tassert!(nested.node_visible(LiveTL));
    tassert_eq!(mono_child(), Some(nested.node_id()));
    tassert_eq!(
        ds.output.node_state[LiveTL].workspace.get().map(|ws| ws.id),
        ws1
    );

    root.clone().cnode_make_visible(&*ds.output);
    client.sync().await;
    tassert_eq!(mono_child(), Some(nested.node_id()));

    w1.tl.server.node_make_visible();
    client.sync().await;
    tassert_eq!(mono_child(), Some(w1.tl.server.node_id()));

    w1.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    tassert_eq!(mono_child(), Some(w1.tl.server.node_id()));
    let w4 = client.create_window().await?;
    w4.map2().await?;
    client.sync().await;
    run.cfg.set_fullscreen(seat, true)?;
    client.sync().await;
    tassert!(!root.node_visible(LiveTL));
    let mc = mono_child();
    tassert_ne!(mc, Some(nested.node_id()));
    nested.node_make_visible();
    client.sync().await;
    tassert!(!root.node_visible(LiveTL));
    tassert_eq!(mono_child(), mc);

    Ok(())
}
