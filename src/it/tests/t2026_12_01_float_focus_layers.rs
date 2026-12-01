use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::ContainingNode;
use crate::tree::NodeBase;
use crate::tree::NodeLayerLink;
use crate::tree::NodeLocation;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let tiled = client.create_window().await?;
    tiled.map2().await?;
    let win1 = client.create_window().await?;
    win1.map2().await?;
    win1.set_floating(true);
    let win2 = client.create_window().await?;
    win2.map2().await?;
    win2.set_floating(true);
    client.sync().await;

    let float1 = win1.tl.float_parent()?;
    let float2 = win2.tl.float_parent()?;
    let focus = || ds.seat.get_keyboard_node().node_id();
    let ws = win1.tl.server.tl_data().workspace[LiveTL].get().unwrap();

    tassert!(float1.node_accepts_focus());
    tassert!(matches!(float1.node_layer(), NodeLayerLink::Stacked(_)));
    tassert_eq!(focus(), win2.surface.server.node_id());

    ds.seat.focus_layer_above();
    client.sync().await;
    tassert_eq!(focus(), ws.node_id());

    ds.seat.focus_layer_above();
    client.sync().await;
    tassert_eq!(focus(), tiled.surface.server.node_id());

    ds.seat.focus_layer_above();
    client.sync().await;
    tassert_eq!(focus(), win1.surface.server.node_id());

    ds.seat.focus_layer_above();
    client.sync().await;
    tassert_eq!(focus(), win2.surface.server.node_id());

    ds.seat.focus_layer_below();
    client.sync().await;
    tassert_eq!(focus(), win1.surface.server.node_id());

    ds.seat.focus_layer_below();
    client.sync().await;
    tassert_eq!(focus(), tiled.surface.server.node_id());

    tassert_eq!(float1.node_output().map(|o| o.id), Some(ds.output.id));
    tassert_eq!(float1.node_workspace().map(|w| w.id), Some(ws.id));
    tassert!(float1.node_location() == Some(NodeLocation::Workspace(ds.output.id, ws.id)));
    tassert!(format!("{float1:?}").starts_with("FloatNode"));
    drop(float1.clone().node_debugfs());

    let pos = float1.node_state[LiveTL].position.get();
    let de = win1.tl.server.tl_data().desired_extents.get();
    float1
        .clone()
        .cnode_set_child_position(&*win1.tl.server, de.x1(), de.y1());
    float1
        .clone()
        .cnode_resize_child(&*win1.tl.server, None, None, None, None);
    float1.clone().cnode_set_pinned(false);
    float1.clone().cnode_make_visible(&*win1.tl.server);
    client.sync().await;
    tassert_eq!(float1.node_state[LiveTL].position.get(), pos);
    tassert!(!float1.cnode_pinned());
    tassert!(float1.node_visible(LiveTL));
    tassert!(float2.node_visible(LiveTL));

    Ok(())
}
