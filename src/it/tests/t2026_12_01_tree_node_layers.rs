use crate::gfx_api::ScalingFilter;
use crate::gfx_api::create_render_pass;
use crate::ifs::zwlr_layer_shell_v1::BACKGROUND;
use crate::ifs::zwlr_layer_shell_v1::BOTTOM;
use crate::ifs::zwlr_layer_shell_v1::OVERLAY;
use crate::ifs::zwlr_layer_shell_v1::TOP;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_layer_surface::ANCHOR_LEFT;
use crate::it::test_ifs::test_layer_surface::ANCHOR_TOP;
use crate::it::test_ifs::test_layer_surface::TestLayerShellExt;
use crate::it::test_ifs::test_layer_surface::TestLayerSurface;
use crate::it::test_ifs::test_surface::TestSurface;
use crate::it::test_utils::test_dfs::dfs_read;
use crate::it::test_utils::test_dfs::dfs_readlink;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::test_utils::test_surface_ext::TestSurfaceExt;
use crate::it::testrun::TestRun;
use crate::object::ObjectDebugfs;
use crate::scale::Scale;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::Transform;
use crate::tree::TreeTimeline::LiveTL;
use crate::utils::fuse::fuse_inode::FuseInodeWithKey;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use crate::wire::XdgSurfaceId;
use isnt::std_1::vec::IsntVecExt;
use std::rc::Rc;

testcase!();

const KI_ON_DEMAND: u32 = 2;

fn surface_layer(client: &TestClient, surface: &TestSurface) -> TestResult<String> {
    let dir = surface.server.clone().object_debugfs(&client.client);
    dfs_read(&dir, &["node_layer"])
}

struct LayerSurface {
    surface: TestSurfaceExt,
    ls: Rc<TestLayerSurface>,
}

async fn create_layer_surface(
    client: &TestClient,
    layer: u32,
    keyboard_interactivity: u32,
) -> TestResult<LayerSurface> {
    let surface = client.create_surface_ext().await?;
    let ls = client.create_layer_surface(surface.id, layer, "test");
    ls.set_anchor(ANCHOR_TOP | ANCHOR_LEFT);
    ls.set_size(50, 50);
    client.send_zwlr_layer_surface_v1_set_keyboard_interactivity(ls.id, keyboard_interactivity);
    surface.commit();
    client.sync().await;
    let Some(configure) = ls.configure.get() else {
        bail!("layer surface was not configured");
    };
    ls.ack_configure(configure.serial);
    surface
        .map(configure.width as i32, configure.height as i32)
        .await?;
    Ok(LayerSurface { surface, ls })
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;
    run.sync().await;
    let ws = ds.output.workspace2()?;
    let focus = || ds.seat.get_keyboard_node().node_id();
    tassert_eq!(focus(), ws.node_id());

    let root = FuseInodeWithKey {
        inode: run.state.debugfs(),
        key: 0,
    };
    tassert_eq!(dfs_read(&root, &["root", "node_layer"])?, "Display\n");
    tassert_eq!(
        dfs_read(&ds.output.clone().node_debugfs(), &["node_layer"])?,
        "Output\n",
    );
    tassert_eq!(
        dfs_read(&ws.clone().node_debugfs(), &["node_layer"])?,
        "Workspace\n",
    );

    let client = run.create_client()?;
    let background = create_layer_surface(&client, BACKGROUND, KI_ON_DEMAND).await?;
    let bottom = create_layer_surface(&client, BOTTOM, 0).await?;
    let top = create_layer_surface(&client, TOP, 0).await?;
    let overlay_layer = create_layer_surface(&client, OVERLAY, 0).await?;
    tassert_eq!(surface_layer(&client, &background.surface)?, "Layer0\n");
    tassert_eq!(surface_layer(&client, &bottom.surface)?, "Layer1\n");
    tassert_eq!(surface_layer(&client, &top.surface)?, "Layer2\n");
    tassert_eq!(surface_layer(&client, &overlay_layer.surface)?, "Layer3\n");
    tassert_eq!(focus(), ws.node_id());

    ds.seat.focus_layer_below();
    client.sync().await;
    tassert_eq!(focus(), background.surface.server.node_id());

    ds.seat.focus_layer_below();
    client.sync().await;
    tassert_eq!(focus(), ws.node_id());

    ds.seat.focus_layer_above();
    client.sync().await;
    tassert_eq!(focus(), background.surface.server.node_id());

    ds.seat.focus_layer_above();
    client.sync().await;
    tassert_eq!(focus(), ws.node_id());

    let popup_surface = client.create_surface_ext().await?;
    let popup_xdg = client.create_xdg_surface(popup_surface.surface.id);
    let positioner = client.create_xdg_positioner();
    positioner.set_size(20, 20);
    positioner.set_anchor_rect(0, 0, 10, 10);
    let popup = client.send_xdg_surface_get_popup(popup_xdg.id, XdgSurfaceId::NONE, positioner.id);
    client.send_zwlr_layer_surface_v1_get_popup(top.ls.id, popup);
    positioner.destroy();
    popup_surface.commit();
    client.sync().await;
    let Some(serial) = popup_xdg.last_serial.take() else {
        bail!("layer popup was not configured");
    };
    popup_xdg.ack_configure(serial);
    popup_surface.map(20, 20).await?;
    tassert_eq!(
        surface_layer(&client, &popup_surface)?,
        "StackedAboveLayers\n"
    );

    let tiled = client.create_window().await?;
    tiled.map2().await?;
    let floating = client.create_window().await?;
    floating.map2().await?;
    floating.set_floating(true);
    client.sync().await;
    tassert_eq!(surface_layer(&client, &tiled.surface)?, "Tiled\n");
    tassert_eq!(surface_layer(&client, &floating.surface)?, "Stacked\n");
    tassert_eq!(
        dfs_read(&floating.tl.float_parent()?.node_debugfs(), &["node_layer"])?,
        "Stacked\n",
    );

    let object_link = |id: u64| format!("clients/{}/objects/{}", client.id.raw(), id);
    let container = tiled.tl.container_parent()?;
    let tiled_id = tiled.tl.server.node_id().raw().to_string();
    tassert_eq!(
        dfs_readlink(&container.clone().node_debugfs(), &["children", &tiled_id])?,
        object_link(tiled.tl.core.id.raw()),
    );
    tassert_eq!(
        tiled.tl.server.clone().node_debugfs().key,
        tiled.tl.core.id.raw(),
    );

    ds.seat.focus_node(tiled.tl.server.clone());
    run.cfg.set_fullscreen(ds.seat.id(), true)?;
    client.sync().await;
    tassert!(tiled.tl.server.tl_data().is_fullscreen[LiveTL].get());
    tassert_eq!(surface_layer(&client, &tiled.surface)?, "Fullscreen\n");
    tassert_eq!(
        dfs_readlink(&ws.clone().node_debugfs(), &["fullscreen"])?,
        object_link(tiled.tl.core.id.raw()),
    );
    run.cfg.set_fullscreen(ds.seat.id(), false)?;
    client.sync().await;

    let seat = client.get_default_seat().await?;
    let im = client.get_input_method(&seat.seat);
    let im_surface = client.create_surface_ext().await?;
    let _im_popup = im.get_popup(&im_surface);
    client.sync().await;
    tassert_eq!(surface_layer(&client, &im_surface)?, "InputMethod\n");

    let overlay = run.state.create_overlay_workspace("o");
    run.state
        .show_workspace2(Some(&ds.seat), &ds.output, &overlay);
    client.sync().await;
    tassert_eq!(
        dfs_read(&overlay.clone().node_debugfs(), &["node_layer"])?,
        "Overlay\n",
    );
    let win = client.create_window().await?;
    win.map2().await?;
    client.sync().await;
    tassert!(win.tl.float_parent().is_ok());
    tassert_eq!(surface_layer(&client, &win.surface)?, "OverlayStacked\n");
    win.set_floating(false);
    client.sync().await;
    tassert!(win.tl.container_parent().is_ok());
    tassert_eq!(surface_layer(&client, &win.surface)?, "OverlayTiled\n");
    ds.seat.focus_node(win.tl.server.clone());
    run.cfg.set_fullscreen(ds.seat.id(), true)?;
    client.sync().await;
    tassert_eq!(surface_layer(&client, &win.surface)?, "OverlayFullscreen\n");
    ds.output.hide_overlay();
    client.sync().await;

    let locker = run.create_client()?;
    let output: WlOutputId = locker.bind_global(ds.output.global.name, WlOutput, 4);
    let lock = locker.lock_session();
    locker.sync().await;
    tassert!(lock.locked.get());
    let lock_surface = locker.create_surface_ext().await?;
    let lock_ls = lock.get_lock_surface(&lock_surface, output);
    let configures = lock_ls.configure.expect()?;
    locker.sync().await;
    let configure = configures.last()?;
    lock_ls.ack_configure(configure.serial);
    lock_surface
        .map(configure.width as i32, configure.height as i32)
        .await?;
    tassert_eq!(surface_layer(&locker, &lock_surface)?, "Lock\n");
    let Some(lock_node) = ds.output.node_state[LiveTL].lock_surface.get() else {
        bail!("output has no lock surface");
    };
    tassert_eq!(
        dfs_readlink(&lock_node.clone().node_debugfs(), &[])?,
        format!("clients/{}/objects/{}", locker.id.raw(), lock_ls.id.raw()),
    );
    let pass = create_render_pass(
        (800, 600),
        &*lock_node,
        &run.state,
        None,
        Scale::from_int(1),
        ScalingFilter::default(),
        false,
        false,
        false,
        false,
        Transform::None,
        None,
        false,
    );
    tassert!(pass.ops.is_empty());
    tassert!(
        create_render_pass(
            (800, 600),
            &*ds.output,
            &run.state,
            None,
            Scale::from_int(1),
            ScalingFilter::default(),
            false,
            false,
            false,
            false,
            Transform::None,
            None,
            false,
        )
        .ops
        .is_not_empty()
    );
    lock.unlock_and_destroy();
    locker.sync().await;

    Ok(())
}
