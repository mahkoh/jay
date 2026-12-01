use crate::ifs::zwlr_layer_shell_v1::TOP;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_layer_surface::ANCHOR_LEFT;
use crate::it::test_ifs::test_layer_surface::ANCHOR_TOP;
use crate::it::test_ifs::test_layer_surface::TestLayerShellExt;
use crate::it::testrun::TestRun;
use crate::tree::Node;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

const KI_ON_DEMAND: u32 = 2;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;
    let focus = || seat.get_keyboard_node().node_id();
    seat.set_focus_follows_mouse(false);

    seat.focus_prev();
    seat.focus_next();

    let client = run.create_client()?;
    run.cfg.show_workspace(seat.id(), "1")?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    run.cfg.show_workspace(seat.id(), "2")?;
    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;
    let s1 = w1.surface.server.node_id();
    let s2 = w2.surface.server.node_id();
    let s3 = w3.surface.server.node_id();
    tassert_eq!(focus(), s3);
    tassert!(!w2.surface.server.node_visible(LiveTL));

    seat.focus_prev();
    client.sync().await;
    tassert_eq!(focus(), s2);
    tassert!(w2.surface.server.node_visible(LiveTL));
    tassert!(!w3.surface.server.node_visible(LiveTL));
    seat.focus_prev();
    client.sync().await;
    tassert_eq!(focus(), s1);
    seat.focus_prev();
    client.sync().await;
    tassert_eq!(focus(), s3);
    seat.focus_next();
    client.sync().await;
    tassert_eq!(focus(), s1);
    seat.focus_next();
    client.sync().await;
    tassert_eq!(focus(), s2);

    seat.focus_history_set_visible(true);
    for _ in 0..3 {
        seat.focus_prev();
        client.sync().await;
        tassert_ne!(focus(), s3);
        tassert!(!w3.surface.server.node_visible(LiveTL));
    }
    seat.focus_history_set_visible(false);
    seat.focus_toplevel(w2.tl.server.clone());
    client.sync().await;
    tassert_eq!(focus(), s2);

    seat.focus_history_set_same_workspace(true);
    seat.focus_prev();
    client.sync().await;
    tassert_eq!(focus(), s1);
    seat.focus_prev();
    client.sync().await;
    tassert_eq!(focus(), s2);
    run.cfg.show_workspace(seat.id(), "2")?;
    client.sync().await;
    tassert_eq!(focus(), s3);
    seat.focus_prev();
    seat.focus_next();
    client.sync().await;
    tassert_eq!(focus(), s3);

    let surface = client.create_surface_ext().await?;
    let ls = client.create_layer_surface(surface.id, TOP, "panel");
    ls.set_anchor(ANCHOR_TOP | ANCHOR_LEFT);
    ls.set_size(100, 30);
    ls.set_keyboard_interactivity(KI_ON_DEMAND);
    surface.commit();
    client.sync().await;
    let Some(configure) = ls.configure.get() else {
        bail!("layer surface was not configured");
    };
    ls.ack_configure(configure.serial);
    surface.map(100, 30).await?;
    let Some(layer) = ds.output.layers[TOP as usize].iter_valid(LiveTL).next() else {
        bail!("layer surface was not mapped");
    };
    let layer_surface = layer.surface.clone();
    seat.focus_node(layer_surface.clone() as Rc<dyn Node>);
    client.sync().await;
    tassert_eq!(focus(), layer_surface.node_id());

    seat.focus_prev();
    client.sync().await;
    tassert_eq!(focus(), s3);
    seat.focus_next();
    client.sync().await;
    tassert_eq!(focus(), layer_surface.node_id());
    seat.focus_history_set_same_workspace(false);
    seat.focus_prev();
    client.sync().await;
    tassert_ne!(focus(), layer_surface.node_id());

    seat.focus_node(run.state.root.clone());
    client.sync().await;
    seat.focus_history_set_same_workspace(true);
    seat.focus_prev();
    client.sync().await;
    tassert_ne!(focus(), run.state.root.node_id());
    seat.focus_history_set_same_workspace(false);

    w1.tl.core.destroy();
    client.sync().await;
    seat.focus_toplevel(w3.tl.server.clone());
    client.sync().await;
    seat.focus_history_set_visible(true);
    seat.focus_prev();
    client.sync().await;
    tassert_ne!(focus(), s1);

    Ok(())
}
