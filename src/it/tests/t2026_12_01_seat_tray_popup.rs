use crate::globals::Global;
use crate::ifs::wl_seat::BTN_LEFT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_tray::TestJayTrayExt;
use crate::it::test_utils::test_dfs::dfs_read;
use crate::it::testrun::TestRun;
use crate::theme::Color;
use crate::tree::Node;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::XdgSurfaceId;
use std::rc::Rc;

testcase!();

const FOCUS_IMMEDIATE: u32 = 2;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;
    seat.set_focus_follows_mouse(false);
    let dir = seat.clone().debugfs(&run.state);

    let client = run.create_client()?;
    let tseat = client.get_default_seat().await?;
    let registry = client.new_registry();
    client.sync().await;
    let tray = client.bind_jay_tray(&registry)?;
    let icon = client.create_surface().await?;
    let item = tray.get_tray_item(icon.id);
    client.sync().await;
    let buffer = client.create_single_pixel_buffer(Color::from_srgb(255, 0, 0));
    icon.attach(buffer.id);
    icon.commit();
    client.sync().await;

    let win = client.create_window().await?;
    win.map2().await?;
    client.sync().await;
    let (wx, wy) = win.tl.server.node_absolute_position(LiveTL).center();
    ds.move_to(wx, wy);
    client.sync().await;
    let buttons = tseat.pointer.button.expect()?;
    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    let serial = buttons.next().with_context(|| "button")?.serial;

    let positioner = client.create_xdg_positioner();
    positioner.set_size(40, 40);
    positioner.set_anchor_rect(0, 0, 1, 1);
    let psurface = client.create_surface_ext().await?;
    let pxdg = client.create_xdg_surface(psurface.id);
    let popup = pxdg.create_popup2(XdgSurfaceId::NONE, &positioner).await?;
    client.send_jay_tray_item_v1_get_popup(
        item.id,
        popup.core.id,
        tseat.seat.id,
        serial,
        FOCUS_IMMEDIATE,
    );
    client.sync().await;
    tassert_eq!(dfs_read(&dir, &["num_tray_popups"])?, "1\n");
    psurface.commit();
    client.sync().await;
    let Some(cfg) = pxdg.last_serial.take() else {
        bail!("tray popup was not configured");
    };
    pxdg.ack_configure(cfg);
    psurface.map(40, 40).await?;
    client.sync().await;
    tassert_eq!(
        seat.get_keyboard_node().node_id(),
        psurface.server.node_id()
    );

    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    tassert!(popup.core.done.get());
    tassert_eq!(dfs_read(&dir, &["num_tray_popups"])?, "0\n");

    let psurface2 = client.create_surface_ext().await?;
    let pxdg2 = client.create_xdg_surface(psurface2.id);
    let popup2 = pxdg2.create_popup2(XdgSurfaceId::NONE, &positioner).await?;
    client.send_jay_tray_item_v1_get_popup(item.id, popup2.core.id, tseat.seat.id, serial, 0);
    psurface2.commit();
    client.sync().await;
    let Some(cfg) = pxdg2.last_serial.take() else {
        bail!("second tray popup was not configured");
    };
    pxdg2.ack_configure(cfg);
    psurface2.map(40, 40).await?;
    client.sync().await;
    tassert_eq!(dfs_read(&dir, &["num_tray_popups"])?, "1\n");
    let (ix, iy) = icon.server.buffer_abs_pos[LiveTL].get().center();
    ds.move_to(ix, iy);
    client.sync().await;
    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    tassert!(!popup2.core.done.get());
    ds.move_to(wx, wy);
    client.sync().await;
    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    tassert!(popup2.core.done.get());

    seat.focus_node(icon.server.clone() as Rc<dyn Node>);
    client.sync().await;
    seat.focus_layer_above();
    client.sync().await;
    tassert_ne!(seat.get_keyboard_node().node_id(), icon.server.node_id());

    let other = run.create_client()?;
    seat.handle_focus_request(&other, psurface.server.clone(), u64::MAX);
    seat.handle_focus_request(&client, win.surface.server.clone(), 0);
    client.sync().await;

    Ok(())
}
