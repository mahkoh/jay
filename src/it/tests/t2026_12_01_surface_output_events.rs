use crate::gfx_api::AlphaMode;
use crate::globals::Singleton;
use crate::ifs::wl_surface::wp_color_representation_surface_v1::AM_PREMULTIPLIED_ELECTRICAL;
use crate::ifs::wl_surface::wp_color_representation_surface_v1::AM_STRAIGHT;
use crate::it::test_backend::TestrunSetupOptions;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_surface::TestSurface;
use crate::it::test_utils::test_dfs::dfs_read;
use crate::it::test_utils::test_dfs::dfs_readlink;
use crate::it::test_utils::test_surface_ext::TestSurfaceExt;
use crate::it::test_utils::test_window::TestWindow;
use crate::it::testrun::DefaultSetup;
use crate::it::testrun::TestRun;
use crate::object::ObjectDebugfs;
use crate::theme::Color;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::WlCompositor;
use crate::wire::WlCompositorId;
use crate::wire::WlSurfaceId;
use crate::wire::wl_compositor::CreateSurface;
use jay_config::video::Transform;
use std::cell::Cell;
use std::rc::Rc;

testcase!();

const KEY_LEFTSHIFT: u32 = 42;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run
        .create_default_setup2(TestrunSetupOptions {
            supports_alpha_modes: true,
            ..Default::default()
        })
        .await?;
    test_legacy_version(&run, &ds).await?;
    test_wire_scale(&run, &ds).await?;
    test_fullscreen_subsurface(&run, &ds).await?;
    test_debugfs(&run).await?;
    test_latch_after_show(&run, &ds).await?;
    test_modifiers(&run, &ds).await?;
    test_many_damage_rects(&run).await?;
    test_alpha_mode(&run).await?;
    Ok(())
}

async fn create_surface_with_version(
    client: &TestClient,
    version: u32,
) -> TestResult<Rc<TestSurface>> {
    let name = client.state.globals.singletons[Singleton::WlCompositor].name;
    let compositor: WlCompositorId = client.bind_global(name, WlCompositor, version);
    let id: WlSurfaceId = client.new_synthetic_id();
    client.request(CreateSurface {
        self_id: compositor,
        id,
    });
    client.sync().await;
    let surface = Rc::new(TestSurface {
        id,
        client: client.client.clone(),
        server: client.lookup(id)?,
        preferred_buffer_scale: Default::default(),
        preferred_buffer_transform: Default::default(),
    });
    client.set_synthetic_event_handler(id, &surface);
    Ok(surface)
}

async fn create_window_with_surface(
    client: &TestClient,
    surface: Rc<TestSurface>,
) -> TestResult<TestWindow> {
    let viewport = client.get_viewport(&surface);
    let xdg = client.create_xdg_surface(surface.id);
    let tl = xdg.create_toplevel().await?;
    surface.commit();
    client.sync().await;
    let win = TestWindow {
        surface: TestSurfaceExt {
            client: client.client.clone(),
            surface,
            viewport,
            color: Cell::new(Color::SOLID_BLACK),
        },
        tl,
        xdg,
    };
    win.map2().await?;
    Ok(win)
}

async fn test_legacy_version(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    let client = run.create_client()?;
    let legacy = create_surface_with_version(&client, 4).await?;
    let legacy_scale = legacy.preferred_buffer_scale.expect()?;
    let legacy_transform = legacy.preferred_buffer_transform.expect()?;
    let legacy_win = create_window_with_surface(&client, legacy.clone()).await?;
    let win = client.create_window().await?;
    let scale = win.surface.preferred_buffer_scale.expect()?;
    let transform = win.surface.preferred_buffer_transform.expect()?;
    win.map2().await?;
    tassert!(legacy.server.node_visible(LiveTL));
    tassert!(win.surface.server.node_visible(LiveTL));

    run.cfg.set_scale(&ds.output, 2.0)?;
    client.sync().await;
    tassert_eq!(scale.last()?, 2);
    tassert!(legacy_scale.next().is_err());

    run.cfg
        .set_output_transform(&ds.output, Transform::Rotate90)?;
    client.sync().await;
    tassert_eq!(transform.last()?, 1);
    tassert!(legacy_transform.next().is_err());

    run.cfg.set_output_transform(&ds.output, Transform::None)?;
    run.cfg.set_scale(&ds.output, 1.0)?;
    client.sync().await;
    tassert_eq!(transform.last()?, 0);
    tassert_eq!(scale.last()?, 1);

    let buffer = client.create_single_pixel_buffer(Color::from_srgb(255, 0, 0));
    client.send_wl_surface_attach(legacy.id, buffer.id, 2, 3);
    legacy.commit();
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_ok());
    let _ = legacy_win;
    Ok(())
}

async fn test_wire_scale(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    run.state.set_xwayland_use_wire_scale(true);
    let client = run.create_xwayland_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let fs = client.get_fractional_scale(&win.surface);
    let plain = client.create_surface().await?;
    let plain_scale = plain.preferred_buffer_scale.expect()?;
    client.sync().await;
    let scale = win.surface.preferred_buffer_scale.expect()?;

    run.cfg.set_scale(&ds.output, 2.0)?;
    client.sync().await;
    tassert_eq!(client.wire_scale.get(), Some(2));
    tassert_eq!(scale.last()?, 1);
    tassert_eq!(plain_scale.last()?, 1);

    win.map().await?;
    win.surface.damage(0, 0, 11, 11);
    win.surface.commit();
    client.sync().await;

    run.cfg.set_scale(&ds.output, 1.0)?;
    client.sync().await;
    run.state.set_xwayland_use_wire_scale(false);
    client.sync().await;
    tassert_eq!(client.wire_scale.get(), None);
    tassert!(run.state.clients.get(client.id).is_ok());
    let _ = fs;
    Ok(())
}

async fn test_fullscreen_subsurface(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let child = client.create_surface().await?;
    let viewport = client.get_viewport(&child);
    client.get_subsurface(child.id, win.surface.id);
    let buffer = client.create_single_pixel_buffer(Color::from_srgb(255, 0, 0));
    child.attach(buffer.id);
    viewport.set_destination(10, 10);
    child.commit();
    win.surface.commit();
    client.sync().await;
    tassert!(child.server.fullscreen.get().is_none());

    run.cfg.set_fullscreen(ds.seat.id(), true)?;
    client.sync().await;
    win.map().await?;
    tassert!(win.surface.server.fullscreen.get().is_some());
    tassert!(child.server.fullscreen.get().is_some());

    run.cfg.set_fullscreen(ds.seat.id(), false)?;
    client.sync().await;
    win.map().await?;
    tassert!(win.surface.server.fullscreen.get().is_none());
    tassert!(child.server.fullscreen.get().is_none());
    Ok(())
}

async fn test_debugfs(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let surface = client.create_surface().await?;
    let dir = surface.server.clone().object_debugfs(&client.client);
    tassert_eq!(dfs_read(&dir, &["node_layer"])?, "Display\n");
    tassert!(dfs_readlink(&dir, &["node_workspace"]).is_err());
    tassert!(dfs_readlink(&dir, &["role_obj"]).is_err());
    let _ = surface.server.clone().node_debugfs();

    let win = client.create_window().await?;
    win.map2().await?;
    let dir = win.surface.server.clone().object_debugfs(&client.client);
    tassert!(dfs_readlink(&dir, &["role_obj"]).is_ok());
    Ok(())
}

async fn test_latch_after_show(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    run.state.latch(ds.connector.id);
    client.sync().await;
    run.cfg.show_workspace(ds.seat.id(), "other")?;
    client.sync().await;
    run.cfg.show_workspace(ds.seat.id(), "")?;
    client.sync().await;
    tassert!(win.surface.server.node_visible(LiveTL));
    run.state.latch(ds.connector.id);
    client.sync().await;
    run.state.latch_tearing(ds.connector.id);
    client.sync().await;
    Ok(())
}

async fn test_modifiers(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let win = client.create_window().await?;
    win.map2().await?;
    client.sync().await;
    tassert!(
        ds.seat
            .get_keyboard_node()
            .node_into_surface()
            .is_some_and(|s| s.id == win.surface.id)
    );
    let shift = ds.kb.press(KEY_LEFTSHIFT);
    client.sync().await;
    drop(shift);
    client.sync().await;
    let _ = seat;
    Ok(())
}

async fn test_many_damage_rects(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    for i in 0..40 {
        win.surface.damage(i, i, 1, 1);
    }
    client.sync().await;
    let (_, _, full) = win.surface.server.get_pending_damage();
    tassert!(full);
    win.surface.commit();
    client.sync().await;
    for i in 0..40 {
        win.surface.damage_buffer(i, i, 1, 1);
    }
    win.surface.commit();
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_alpha_mode(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let manager = client.new_color_representation_manager();
    let surface = client.create_surface().await?;
    let cr = manager.get_surface(&surface);
    cr.set_alpha_mode(AM_STRAIGHT);
    surface.commit();
    client.sync().await;
    tassert_eq!(surface.server.alpha_mode(), AlphaMode::Straight);
    cr.set_alpha_mode(AM_STRAIGHT);
    surface.commit();
    client.sync().await;
    tassert_eq!(surface.server.alpha_mode(), AlphaMode::Straight);
    cr.set_alpha_mode(AM_PREMULTIPLIED_ELECTRICAL);
    surface.commit();
    client.sync().await;
    tassert_eq!(
        surface.server.alpha_mode(),
        AlphaMode::PremultipliedElectrical
    );
    Ok(())
}
