use crate::ifs::jay_tree_query::TREE_TY_CONTAINER;
use crate::ifs::jay_tree_query::TREE_TY_DISPLAY;
use crate::ifs::jay_tree_query::TREE_TY_FLOAT;
use crate::ifs::jay_tree_query::TREE_TY_LAYER_SURFACE;
use crate::ifs::jay_tree_query::TREE_TY_LOCK_SURFACE;
use crate::ifs::jay_tree_query::TREE_TY_OUTPUT;
use crate::ifs::jay_tree_query::TREE_TY_PLACEHOLDER;
use crate::ifs::jay_tree_query::TREE_TY_WORKSPACE;
use crate::ifs::jay_tree_query::TREE_TY_XDG_POPUP;
use crate::ifs::jay_tree_query::TREE_TY_XDG_TOPLEVEL;
use crate::ifs::wl_seat::collect_kb_foci;
use crate::ifs::zwlr_layer_shell_v1::TOP;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_tray::TestJayTrayExt;
use crate::it::test_ifs::test_layer_surface::TestLayerShellExt;
use crate::it::test_ifs::test_xdg_positioner::TestXdgPositioner;
use crate::it::test_ifs::test_xdg_surface::TestXdgSurface;
use crate::it::test_utils::test_surface_ext::TestSurfaceExt;
use crate::it::testrun::TestRun;
use crate::theme::Color;
use crate::tree::Node;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use crate::wire::XdgSurfaceId;
use std::rc::Rc;

testcase!();

async fn map_popup(
    client: &TestClient,
    surface: &TestSurfaceExt,
    xdg: &TestXdgSurface,
) -> TestResult {
    surface.commit();
    client.sync().await;
    let Some(serial) = xdg.last_serial.take() else {
        bail!("The popup was not configured");
    };
    xdg.ack_configure(serial);
    surface.map(20, 20).await
}

fn positioner(client: &TestClient) -> Rc<TestXdgPositioner> {
    let positioner = client.create_xdg_positioner();
    positioner.set_size(20, 20);
    positioner.set_anchor_rect(0, 0, 1, 1);
    positioner
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat_id = ds.seat.id();

    let client = run.create_client()?;

    run.cfg.show_workspace(seat_id, "fs")?;
    let fullscreen = client.create_window().await?;
    fullscreen.map2().await?;
    run.cfg.set_fullscreen(seat_id, true)?;
    client.sync().await;
    tassert!(fullscreen.tl.server.tl_data().is_fullscreen[LiveTL].get());
    run.cfg.show_workspace(seat_id, "")?;
    client.sync().await;

    let tiled = client.create_window().await?;
    tiled.map2().await?;
    let tiled_popup_surface = client.create_surface_ext().await?;
    let tiled_popup_xdg = client.create_xdg_surface(tiled_popup_surface.id);
    let tiled_popup = tiled_popup_xdg
        .create_popup(&tiled.xdg, &positioner(&client))
        .await?;
    map_popup(&client, &tiled_popup_surface, &tiled_popup_xdg).await?;
    tassert!(tiled_popup.server.node_visible(LiveTL));

    let floating = client.create_window().await?;
    floating.map2().await?;
    floating.set_floating(true);
    client.sync().await;
    tassert!(floating.tl.server.tl_data().parent_is_float.get());

    let layer_surface = client.create_surface_ext().await?;
    let layer = client.create_layer_surface(layer_surface.id, TOP, "walker");
    layer.set_size(50, 50);
    layer_surface.commit();
    client.sync().await;
    let Some(configure) = layer.configure.get() else {
        bail!("The layer surface was not configured");
    };
    layer.ack_configure(configure.serial);
    layer_surface.map(50, 50).await?;
    tassert!(ds.output.layers[TOP as usize].is_not_empty());

    let layer_popup_surface = client.create_surface_ext().await?;
    let layer_popup_xdg = client.create_xdg_surface(layer_popup_surface.id);
    let layer_popup = client.send_xdg_surface_get_popup(
        layer_popup_xdg.id,
        XdgSurfaceId::NONE,
        positioner(&client).id,
    );
    client.send_zwlr_layer_surface_v1_get_popup(layer.id, layer_popup);
    map_popup(&client, &layer_popup_surface, &layer_popup_xdg).await?;
    tassert!(run.state.root.stacked_above_layers.stacked.is_not_empty());

    let registry = client.new_registry();
    client.sync().await;
    let tray = client.bind_jay_tray(&registry)?;
    let tray_surface = client.create_surface().await?;
    let _tray_item = tray.get_tray_item(tray_surface.id);
    client.sync().await;
    tray_surface.commit();
    client.sync().await;
    let tray_buffer = client.create_single_pixel_buffer(Color::from_srgb(255, 0, 0));
    tray_surface.attach(tray_buffer.id);
    tray_surface.commit();
    client.sync().await;
    tassert!(ds.output.tray_items.is_not_empty());

    let locker = run.create_client()?;
    let output: WlOutputId = locker.bind_global(ds.output.global.name, WlOutput, 4);
    let lock = locker.lock_session();
    locker.sync().await;
    tassert!(lock.locked.get());
    let lock_surface = locker.create_surface_ext().await?;
    let lock_surface_role = lock.get_lock_surface(&lock_surface, output);
    let configures = lock_surface_role.configure.expect()?;
    locker.sync().await;
    let configure = configures
        .last()
        .with_context(|| "lock surface configure")?;
    lock_surface_role.ack_configure(configure.serial);
    lock_surface
        .map(configure.width as i32, configure.height as i32)
        .await?;
    tassert!(ds.output.node_state[LiveTL].lock_surface.is_some());

    let list = client.new_foreign_toplevel_list();
    client.sync().await;
    tassert_eq!(list.toplevels.borrow().len(), 3);

    let manager = client.new_zwlr_foreign_toplevel_manager();
    client.sync().await;
    tassert_eq!(manager.toplevels.borrow().len(), 3);

    let query = client.create_tree_query();
    query.set_root_display();
    query.set_recursive(true);
    query.execute();
    client.sync().await;
    tassert!(query.done.get());
    tassert_eq!(query.count(TREE_TY_DISPLAY), 1);
    tassert_eq!(query.count(TREE_TY_OUTPUT), 1);
    tassert_eq!(query.count(TREE_TY_WORKSPACE), 2);
    tassert_eq!(query.count(TREE_TY_FLOAT), 1);
    tassert_eq!(query.count(TREE_TY_CONTAINER), 2);
    tassert_eq!(query.count(TREE_TY_PLACEHOLDER), 1);
    tassert_eq!(query.count(TREE_TY_XDG_TOPLEVEL), 3);
    tassert_eq!(query.count(TREE_TY_LAYER_SURFACE), 1);
    tassert_eq!(query.count(TREE_TY_LOCK_SURFACE), 1);
    tassert_eq!(query.count(TREE_TY_XDG_POPUP), 1);

    query.set_root_workspace_name("");
    query.set_recursive(false);
    query.execute();
    client.sync().await;
    tassert!(query.done.get());
    tassert_eq!(query.count(TREE_TY_WORKSPACE), 1);
    tassert_eq!(query.count(TREE_TY_FLOAT), 1);
    tassert_eq!(query.count(TREE_TY_XDG_POPUP), 0);

    let root: Rc<dyn Node> = run.state.root.clone();
    let foci = collect_kb_foci(root);
    tassert_eq!(foci.len(), 1);
    tassert_eq!(foci[0].id(), seat_id);

    lock.unlock_and_destroy();
    locker.sync().await;
    tassert!(!run.state.lock.locked[LiveTL].get());

    Ok(())
}
