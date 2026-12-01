use crate::fixed::Fixed;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_callback::TestCallback;
use crate::it::test_ifs::test_jay_icon_surface::TestIconSurfaceFactoryExt;
use crate::it::test_ifs::test_jay_tray::TestJayTrayExt;
use crate::it::test_ifs::test_layer_surface::TestLayerShellExt;
use crate::it::testrun::DefaultSetup;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::WlBufferId;
use crate::wire::WlRegionId;
use crate::wire::WlSurfaceId;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    test_buffer_scale(&run).await?;
    test_opaque_region(&run).await?;
    test_release_callbacks(&run).await?;
    test_protocol_errors(&run).await?;
    test_role_errors(&run, &ds).await?;
    Ok(())
}

async fn test_buffer_scale(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let surface = client.create_surface().await?;
    let buffer = client.create_shm_buffer(5, 5)?;
    client.send_wl_surface_set_buffer_scale(surface.id, 2);
    surface.attach(buffer.buffer.id);
    surface.commit();
    client.sync().await;
    tassert_eq!(surface.server.buffer_abs_pos[LiveTL].get().size(), (3, 3));

    let viewport = client.get_viewport(&surface);
    viewport.set_source(0, 0, 2, 2);
    surface.commit();
    client.sync().await;
    tassert_eq!(surface.server.buffer_abs_pos[LiveTL].get().size(), (2, 2));
    tassert_eq!(surface.server.buffer_points_norm.borrow().x2, 0.8);
    tassert_eq!(surface.server.buffer_points_norm.borrow().y2, 0.8);

    client.send_wl_surface_set_buffer_scale(surface.id, 1);
    surface.commit();
    client.sync().await;
    tassert_eq!(surface.server.buffer_abs_pos[LiveTL].get().size(), (2, 2));
    tassert_eq!(surface.server.buffer_points_norm.borrow().x2, 0.4);
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_opaque_region(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let surface = client.create_surface().await?;
    let buffer = client.create_shm_buffer(5, 5)?;

    let full = client.create_region().await?;
    full.add(Rect::new_sized_saturating(0, 0, 5, 5));
    let partial = client.create_region().await?;
    partial.add(Rect::new_sized_saturating(0, 0, 4, 5));

    client.send_wl_surface_set_opaque_region(surface.id, full.id);
    surface.attach(buffer.buffer.id);
    surface.commit();
    client.sync().await;
    tassert!(surface.server.opaque());
    tassert_eq!(surface.server.opaque_region(), Some(full.server.region()));

    client.send_wl_surface_set_opaque_region(surface.id, partial.id);
    surface.commit();
    client.sync().await;
    tassert!(!surface.server.opaque());
    tassert_eq!(
        surface.server.opaque_region(),
        Some(partial.server.region())
    );

    client.send_wl_surface_set_opaque_region(surface.id, full.id);
    surface.commit();
    client.sync().await;
    tassert!(surface.server.opaque());

    client.send_wl_surface_set_opaque_region(surface.id, WlRegionId::NONE);
    surface.commit();
    client.sync().await;
    tassert!(!surface.server.opaque());
    tassert!(surface.server.opaque_region().is_none());
    Ok(())
}

fn get_release(client: &TestClient, surface: WlSurfaceId) -> Rc<TestCallback> {
    let id = client.send_wl_surface_get_release(surface);
    let cb = Rc::new(TestCallback::default());
    client.set_synthetic_event_handler(id, &cb);
    cb
}

async fn test_release_callbacks(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let surface = client.create_surface().await?;
    let buffer1 = client.create_shm_buffer(1, 1)?;
    let buffer2 = client.create_shm_buffer(1, 1)?;

    let release1 = get_release(&client, surface.id);
    let release2 = get_release(&client, surface.id);
    surface.attach(buffer1.buffer.id);
    surface.commit();
    client.sync().await;
    tassert!(!release1.done.get());
    tassert!(!release2.done.get());

    let release3 = get_release(&client, surface.id);
    surface.attach(buffer2.buffer.id);
    surface.commit();
    client.sync().await;
    tassert!(release1.done.get());
    tassert!(release2.done.get());
    tassert!(!release3.done.get());

    surface.attach(WlBufferId::NONE);
    surface.commit();
    client.sync().await;
    tassert!(release3.done.get());
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn expect_disconnected(run: &TestRun, client: &TestClient) -> TestResult {
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_err());
    Ok(())
}

async fn test_protocol_errors(run: &Rc<TestRun>) -> TestResult {
    {
        let client = run.create_client()?;
        let surface = client.create_surface().await?;
        client.send_wl_surface_set_buffer_scale(surface.id, 0);
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let surface = client.create_surface().await?;
        surface.set_buffer_transform(100);
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let surface = client.create_surface().await?;
        surface.damage(0, 0, -1, 1);
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let surface = client.create_surface().await?;
        surface.damage_buffer(0, 0, 1, -1);
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let surface = client.create_surface().await?;
        let buffer = client.create_shm_buffer(1, 1)?;
        client.send_wl_surface_attach(surface.id, buffer.buffer.id, 1, 1);
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let surface = client.create_surface().await?;
        get_release(&client, surface.id);
        surface.commit();
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let surface = client.create_surface().await?;
        let buffer = client.create_shm_buffer(1, 1)?;
        surface.attach(buffer.buffer.id);
        surface.commit();
        client.sync().await;
        get_release(&client, surface.id);
        surface.attach(WlBufferId::NONE);
        surface.commit();
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let surface = client.create_surface().await?;
        let buffer = client.create_shm_buffer(5, 5)?;
        let viewport = client.get_viewport(&surface);
        client.send_wl_surface_set_buffer_scale(surface.id, 2);
        viewport.set_source(0, 0, 3, 3);
        surface.attach(buffer.buffer.id);
        surface.commit();
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let surface = client.create_surface().await?;
        let buffer = client.create_shm_buffer(5, 5)?;
        let viewport = client.get_viewport(&surface);
        client.send_wp_viewport_set_source(
            viewport.id,
            Fixed::from_int(0),
            Fixed::from_int(0),
            Fixed::from_f64(1.5),
            Fixed::from_f64(1.5),
        );
        surface.attach(buffer.buffer.id);
        surface.commit();
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let surface = client.create_surface().await?;
        let _xdg = client.create_xdg_surface(surface.id);
        client.send_wl_surface_destroy(surface.id);
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let surface = client.create_surface().await?;
        let _xdg1 = client.create_xdg_surface(surface.id);
        let _xdg2 = client.create_xdg_surface(surface.id);
        expect_disconnected(run, &client).await?;
    }
    Ok(())
}

async fn test_role_errors(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    {
        let client = run.create_client()?;
        let parent = client.create_surface().await?;
        let surface = client.create_surface().await?;
        client.get_subsurface(surface.id, parent.id);
        let _xdg = client.create_xdg_surface(surface.id);
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let parent = client.create_surface().await?;
        let surface = client.create_surface().await?;
        client.get_subsurface(surface.id, parent.id);
        client.create_layer_surface(surface.id, 2, "test");
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let seat = client.get_default_seat().await?;
        let parent = client.create_surface().await?;
        let surface = client.create_surface().await?;
        client.get_subsurface(surface.id, parent.id);
        client.get_input_method(&seat.seat).get_popup(&surface);
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let registry = client.new_registry();
        client.sync().await;
        let tray = client.bind_jay_tray(&registry)?;
        let parent = client.create_surface().await?;
        let surface = client.create_surface().await?;
        client.get_subsurface(surface.id, parent.id);
        tray.get_tray_item(surface.id);
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let win = client.create_window().await?;
        win.map2().await?;
        let factory = client.create_icon_surface_factory(win.tl.core.id);
        client.sync().await;
        tassert_eq!(factory.surfaces.borrow().len(), 1);
        let icon = factory.surfaces.borrow()[0].clone();
        let parent = client.create_surface().await?;
        client.get_subsurface(icon.wl_surface, parent.id);
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let seat = client.get_default_seat().await?;
        let enter = seat.pointer.enter.expect()?;
        let win = client.create_window().await?;
        win.map2().await?;
        let (x, y) = win.surface.server.buffer_abs_pos[LiveTL].get().center();
        ds.move_to(x, y);
        client.sync().await;
        let serial = enter.next()?.serial;
        let parent = client.create_surface().await?;
        let surface = client.create_surface().await?;
        client.get_subsurface(surface.id, parent.id);
        seat.pointer.set_cursor(serial, Some(&surface), 0, 0);
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let seat = client.get_default_seat().await?;
        let enter = seat.pointer.enter.expect()?;
        let win = client.create_window().await?;
        win.map2().await?;
        let (x, y) = win.surface.server.buffer_abs_pos[LiveTL].get().center();
        ds.move_to(x, y);
        client.sync().await;
        let serial = enter.next()?.serial;
        let parent = client.create_surface().await?;
        let surface = client.create_surface().await?;
        client.get_subsurface(surface.id, parent.id);
        let dev = client.get_data_device(&seat.seat);
        let src = client.create_data_source();
        dev.start_drag(&src, &win.surface, Some(&surface), serial);
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let lock = client.lock_session();
        let parent = client.create_surface().await?;
        let surface = client.create_surface().await?;
        client.get_subsurface(surface.id, parent.id);
        let output = client.bind_output(&ds.output, 4);
        lock.get_lock_surface(&surface, output.id);
        expect_disconnected(run, &client).await?;
    }
    Ok(())
}
