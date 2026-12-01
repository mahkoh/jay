use crate::ifs::wl_surface::WlSurface;
use crate::ifs::zwlr_layer_shell_v1::BACKGROUND;
use crate::ifs::zwlr_layer_shell_v1::BOTTOM;
use crate::ifs::zwlr_layer_shell_v1::TOP;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_layer_surface::ANCHOR_LEFT;
use crate::it::test_ifs::test_layer_surface::ANCHOR_TOP;
use crate::it::test_ifs::test_layer_surface::TestLayerShellExt;
use crate::it::test_utils::test_surface_ext::TestSurfaceExt;
use crate::it::testrun::TestRun;
use crate::tree::Node;
use crate::tree::NodeBase;
use crate::tree::OutputNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

const KI_NONE: u32 = 0;
const KI_ON_DEMAND: u32 = 2;

async fn layer_surface(
    client: &TestClient,
    output: &OutputNode,
    layer: u32,
    interactivity: u32,
) -> TestResult<(TestSurfaceExt, Rc<WlSurface>)> {
    let surface = client.create_surface_ext().await?;
    let ls = client.create_layer_surface(surface.id, layer, "test");
    ls.set_anchor(ANCHOR_TOP | ANCHOR_LEFT);
    ls.set_size(50, 20);
    ls.set_keyboard_interactivity(interactivity);
    surface.commit();
    client.sync().await;
    let Some(configure) = ls.configure.get() else {
        bail!("layer surface was not configured");
    };
    ls.ack_configure(configure.serial);
    surface.map(50, 20).await?;
    let Some(server) = output.layers[layer as usize]
        .iter_valid(LiveTL)
        .map(|l| l.surface.clone())
        .find(|s| s.id == surface.id)
    else {
        bail!("layer surface was not mapped");
    };
    Ok((surface, server))
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;
    seat.set_focus_follows_mouse(false);
    let focus = || seat.get_keyboard_node().node_id();

    seat.focus_node(run.state.root.clone());
    seat.focus_layer_above();
    seat.focus_layer_below();
    seat.focus_tiles();

    let client = run.create_client()?;
    let tiled = client.create_window().await?;
    tiled.map2().await?;
    let float = client.create_window().await?;
    float.map2().await?;
    float.set_floating(true);
    client.sync().await;

    let (_t1, top1) = layer_surface(&client, &ds.output, TOP, KI_ON_DEMAND).await?;
    let (_t2, top2) = layer_surface(&client, &ds.output, TOP, KI_ON_DEMAND).await?;
    let (_b1, bottom1) = layer_surface(&client, &ds.output, BOTTOM, KI_ON_DEMAND).await?;
    let (_bg, _bg_server) = layer_surface(&client, &ds.output, BACKGROUND, KI_NONE).await?;

    seat.focus_node(top1.clone() as Rc<dyn Node>);
    client.sync().await;
    tassert_eq!(focus(), top1.node_id());
    seat.focus_layer_above();
    client.sync().await;
    tassert_eq!(focus(), top2.node_id());
    seat.focus_layer_below();
    client.sync().await;
    tassert_eq!(focus(), top1.node_id());
    seat.focus_layer_below();
    client.sync().await;
    tassert_eq!(focus(), float.surface.server.node_id());
    seat.focus_layer_above();
    client.sync().await;
    tassert_eq!(focus(), top1.node_id());

    seat.focus_node(bottom1.clone() as Rc<dyn Node>);
    client.sync().await;
    seat.focus_layer_below();
    client.sync().await;
    tassert_eq!(focus(), top2.node_id());
    seat.focus_node(bottom1.clone() as Rc<dyn Node>);
    client.sync().await;
    seat.focus_layer_above();
    client.sync().await;
    tassert_eq!(
        focus(),
        ds.output
            .workspace()
            .map(|w| w.node_id())
            .unwrap_or(focus())
    );

    seat.focus_node(top1.clone() as Rc<dyn Node>);
    client.sync().await;
    seat.focus_tiles();
    client.sync().await;
    tassert_eq!(focus(), tiled.surface.server.node_id());

    seat.focus_toplevel(tiled.tl.server.clone());
    seat.set_fullscreen(true);
    client.sync().await;
    tassert!(seat.get_fullscreen());
    seat.focus_layer_above();
    client.sync().await;
    tassert_eq!(focus(), top1.node_id());
    seat.focus_layer_below();
    client.sync().await;
    tassert_eq!(focus(), tiled.surface.server.node_id());
    seat.focus_layer_below();
    client.sync().await;
    tassert_eq!(focus(), bottom1.node_id());
    seat.focus_node(top2.clone() as Rc<dyn Node>);
    client.sync().await;
    seat.focus_tiles();
    client.sync().await;
    tassert_eq!(focus(), tiled.surface.server.node_id());
    seat.set_fullscreen(false);
    client.sync().await;

    let second = run.create_second_output().await?;
    let float2 = client.create_window().await?;
    float2.map2().await?;
    float2.set_floating(true);
    float2.set_workspace(&second.ensure_workspace());
    client.sync().await;
    tassert_eq!(float2.surface.server.get_output().id, second.id);
    seat.focus_toplevel(float.tl.server.clone());
    client.sync().await;
    seat.focus_layer_above();
    client.sync().await;
    tassert_eq!(focus(), top1.node_id());
    seat.focus_layer_below();
    client.sync().await;
    tassert_eq!(focus(), float.surface.server.node_id());
    seat.focus_layer_below();
    client.sync().await;
    tassert_ne!(focus(), float2.surface.server.node_id());

    let overlay = run.state.create_overlay_workspace("seat-overlay");
    run.state.show_workspace2(None, &ds.output, &overlay);
    let ow = client.create_window().await?;
    ow.map2().await?;
    client.sync().await;
    tassert_eq!(
        ow.tl.server.tl_data().workspace[LiveTL].get().map(|w| w.id),
        Some(overlay.id)
    );
    seat.focus_toplevel(ow.tl.server.clone());
    client.sync().await;
    seat.focus_layer_above();
    client.sync().await;
    tassert_ne!(focus(), ow.surface.server.node_id());
    seat.focus_toplevel(ow.tl.server.clone());
    client.sync().await;
    seat.focus_layer_below();
    client.sync().await;
    tassert_ne!(focus(), ow.surface.server.node_id());
    seat.focus_node(top1.clone() as Rc<dyn Node>);
    client.sync().await;
    seat.focus_tiles();
    client.sync().await;
    tassert_eq!(focus(), tiled.surface.server.node_id());
    seat.focus_tiles();
    seat.focus_toplevel(ow.tl.server.clone());
    seat.set_fullscreen(true);
    client.sync().await;
    seat.focus_layer_above();
    client.sync().await;
    seat.focus_node(top1.clone() as Rc<dyn Node>);
    client.sync().await;
    seat.focus_tiles();
    client.sync().await;
    tassert_eq!(focus(), ow.surface.server.node_id());
    seat.set_fullscreen(false);
    client.sync().await;
    seat.focus_node(overlay.clone());
    client.sync().await;
    seat.focus_layer_above();
    seat.focus_node(overlay.clone());
    seat.focus_layer_below();
    client.sync().await;

    Ok(())
}
