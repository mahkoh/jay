use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_window::TestWindow;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::Axis;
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
    run.cfg.create_split(seat, Axis::Vertical)?;
    client.sync().await;
    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;

    let root = w1.tl.container_parent()?;
    let nested = w2.tl.container_parent()?;
    tassert_ne!(root.node_id(), nested.node_id());
    tassert_eq!(w3.tl.container_parent()?.node_id(), nested.node_id());
    client.take_screenshot(false).await?;

    let ancestor_fs = |w: &TestWindow| w.tl.server.tl_data().self_or_ancestor_is_fullscreen.get();

    run.cfg.focus_parent(seat)?;
    client.sync().await;
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), nested.node_id());
    run.cfg.set_fullscreen(seat, true)?;
    client.sync().await;
    tassert!(nested.tl_data().is_fullscreen[LiveTL].get());
    tassert!(ancestor_fs(&w2));
    tassert!(ancestor_fs(&w3));
    tassert!(!ancestor_fs(&w1));
    tassert_eq!(
        nested.node_absolute_position(LiveTL),
        ds.output.node_absolute_position(LiveTL),
    );
    client.take_screenshot(false).await?;

    run.cfg.set_fullscreen(seat, false)?;
    client.sync().await;
    tassert!(!nested.tl_data().is_fullscreen[LiveTL].get());
    tassert!(!ancestor_fs(&w2));
    tassert!(!ancestor_fs(&w3));
    tassert_eq!(w2.tl.container_parent()?.node_id(), nested.node_id());

    Ok(())
}
