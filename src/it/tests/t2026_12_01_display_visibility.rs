use crate::ifs::wl_surface::xdg_surface::xdg_popup::XdgPopup;
use crate::ifs::zwlr_layer_shell_v1::TOP;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_layer_surface::TestLayerShellExt;
use crate::it::test_ifs::test_xdg_surface::TestXdgSurface;
use crate::it::test_utils::test_surface_ext::TestSurfaceExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::NodeId;
use crate::tree::NodesStack;
use crate::tree::StackedNode;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::XdgSurfaceId;
use jay_config::input::Timeline;
use std::rc::Rc;

testcase!();

fn contains(stack: &NodesStack, id: NodeId) -> bool {
    stack.stacked.iter().any(|n| n.node_id() == id)
}

async fn map_popup(surface: &TestSurfaceExt, xdg: &TestXdgSurface) -> TestResult {
    surface.commit();
    xdg.client.sync().await;
    let Some(serial) = xdg.last_serial.take() else {
        bail!("The popup was not configured");
    };
    xdg.ack_configure(serial);
    surface.map(20, 20).await
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat_id = ds.seat.id();

    let client = run.create_client()?;
    let floating = client.create_window().await?;
    floating.map2().await?;
    floating.set_floating(true);
    client.sync().await;
    let float = floating.tl.float_parent()?;
    tassert!(float.stacked_has_workspace_link());
    tassert!(contains(&run.state.root.stacked, float.node_id()));
    let win = client.create_window().await?;
    win.map2().await?;

    let layer_surface = client.create_surface_ext().await?;
    let layer = client.create_layer_surface(layer_surface.id, TOP, "display");
    layer.set_size(50, 50);
    layer_surface.commit();
    client.sync().await;
    let Some(configure) = layer.configure.get() else {
        bail!("The layer surface was not configured");
    };
    layer.ack_configure(configure.serial);
    layer_surface.map(50, 50).await?;

    let positioner = client.create_xdg_positioner();
    positioner.set_size(20, 20);
    positioner.set_anchor_rect(0, 0, 1, 1);
    let layer_popup_surface = client.create_surface_ext().await?;
    let layer_popup_xdg = client.create_xdg_surface(layer_popup_surface.id);
    let layer_popup_id =
        client.send_xdg_surface_get_popup(layer_popup_xdg.id, XdgSurfaceId::NONE, positioner.id);
    client.send_zwlr_layer_surface_v1_get_popup(layer.id, layer_popup_id);
    map_popup(&layer_popup_surface, &layer_popup_xdg).await?;
    let layer_popup: Rc<XdgPopup> = client.lookup(layer_popup_id)?;
    tassert!(!layer_popup.stacked_has_workspace_link());
    tassert!(layer_popup.node_visible(LiveTL));
    let above_layers = &run.state.root.stacked_above_layers;
    tassert!(contains(above_layers, layer_popup.node_id()));

    let unmapped = client.create_window().await?;
    let popup_surface = client.create_surface_ext().await?;
    let popup_xdg = client.create_xdg_surface(popup_surface.id);
    let popup = popup_xdg.create_popup(&unmapped.xdg, &positioner).await?;
    map_popup(&popup_surface, &popup_xdg).await?;
    let popup = popup.server.clone();
    tassert!(contains(&run.state.root.stacked, popup.node_id()));
    tassert!(!popup.stacked_has_workspace_link());
    tassert!(!popup.node_visible(LiveTL));

    tassert!(win.tl.server.node_visible(LiveTL));
    tassert!(!ds.seat.get_keyboard_node().node_is_display());

    run.state.set_backend_idle(true);
    client.sync().await;
    tassert!(!run.state.root_visible());
    tassert!(!contains(above_layers, layer_popup.node_id()));
    tassert!(contains(&run.state.root.stacked, popup.node_id()));
    tassert!(!popup.node_visible(LiveTL));
    tassert!(!win.tl.server.node_visible(LiveTL));
    tassert!(!float.node_visible(LiveTL));
    tassert!(ds.seat.get_keyboard_node().node_is_display());

    run.state.set_backend_idle(false);
    client.sync().await;
    tassert!(run.state.root_visible());
    tassert!(!popup.node_visible(LiveTL));
    tassert!(win.tl.server.node_visible(LiveTL));
    tassert!(float.node_visible(LiveTL));
    tassert!(ds.seat.get_keyboard_node().node_is_display());

    let pointer = ds.seat.pointer_cursor().position_int();
    let center = win.tl.server.node_absolute_position(LiveTL).center();
    tassert_ne!(pointer, center);
    run.cfg.warp_mouse_to_focus(seat_id)?;
    client.sync().await;
    tassert_eq!(ds.seat.pointer_cursor().position_int(), pointer);

    run.cfg.focus_tiles(seat_id)?;
    client.sync().await;
    tassert!(ds.seat.get_keyboard_node().node_is_display());

    run.cfg.focus_history(seat_id, Timeline::Older)?;
    client.sync().await;
    let Some(tl) = ds.seat.get_keyboard_node().node_toplevel() else {
        bail!("The keyboard focus did not return to the window");
    };
    tassert_eq!(tl.node_id(), win.tl.server.node_id());

    run.cfg.warp_mouse_to_focus(seat_id)?;
    client.sync().await;
    tassert_eq!(ds.seat.pointer_cursor().position_int(), center);

    Ok(())
}
