use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_layer_surface::TestLayerShellExt;
use crate::it::test_ifs::test_subsurface::TestSubsurface;
use crate::it::test_ifs::test_surface::TestSurface;
use crate::it::test_utils::test_expected_event::TestExpectedEvent;
use crate::it::test_utils::test_window::TestWindow;
use crate::it::testrun::DefaultSetup;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::theme::Color;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::TreeTimeline::RenderTL;
use crate::wire::WlRegionId;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    test_merge(&run).await?;
    test_consume_on_destroy(&run).await?;
    test_parent_destroy(&run).await?;
    test_extents_after_destroy(&run).await?;
    test_visibility(&run, &ds).await?;
    test_set_toplevel(&run).await?;
    test_input_regions(&run, &ds).await?;
    test_layer_surface_child(&run).await?;
    Ok(())
}

async fn test_merge(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let parent = &win.surface;

    let child = client.create_surface().await?;
    let child_vp = client.get_viewport(&child);
    let _child_ss = client.get_subsurface(child.id, parent.id);
    let gc1 = client.create_surface().await?;
    let gc1_vp = client.get_viewport(&gc1);
    let _gc1_ss = client.get_subsurface(gc1.id, child.id);
    let gc2 = client.create_surface().await?;
    let gc2_vp = client.get_viewport(&gc2);
    let _gc2_ss = client.get_subsurface(gc2.id, child.id);

    let b1 = client.create_single_pixel_buffer(Color::from_srgb(255, 0, 0));
    let b2 = client.create_single_pixel_buffer(Color::from_srgb(0, 255, 0));
    let b3 = client.create_single_pixel_buffer(Color::from_srgb(0, 0, 255));
    let b4 = client.create_single_pixel_buffer(Color::from_srgb(0, 0, 255));
    let b5 = client.create_single_pixel_buffer(Color::from_srgb(0, 0, 255));

    gc1.attach(b3.id);
    gc1_vp.set_destination(5, 5);
    gc1.commit();

    child.attach(b1.id);
    child_vp.set_destination(10, 10);
    child.offset(1, 1);
    for i in 0..20 {
        child.damage_buffer(i, 0, 1, 1);
        child.damage(i, 0, 1, 1);
    }
    let _frame1 = child.frame();
    child.commit();
    client.sync().await;
    b1.released.set(false);

    gc1_vp.set_destination(6, 6);
    gc1.commit();
    gc2.attach(b4.id);
    gc2_vp.set_destination(7, 7);
    gc2.commit();

    child.attach(b2.id);
    child_vp.set_destination(20, 20);
    child.offset(1, 1);
    for i in 0..20 {
        child.damage_buffer(i, 1, 1, 1);
    }
    let _frame2 = child.frame();
    child.commit();
    client.sync().await;
    tassert!(b1.released.get());
    tassert!(child.server.buffer.is_none());
    tassert!(gc1.server.buffer.is_none());

    parent.commit();
    client.sync().await;
    tassert!(child.server.buffer.is_some());
    tassert_eq!(child.server.buffer_abs_pos[LiveTL].get().size(), (20, 20));
    tassert_eq!(gc1.server.buffer_abs_pos[LiveTL].get().size(), (6, 6));
    tassert_eq!(gc2.server.buffer_abs_pos[LiveTL].get().size(), (7, 7));

    for i in 0..20 {
        child.damage(i, 2, 1, 1);
    }
    child.commit();
    for i in 0..20 {
        child.damage(i, 3, 1, 1);
    }
    child.commit();
    child.attach(b5.id);
    child.damage_buffer(0, 0, 1, 1);
    child.commit();
    child.damage_buffer(0, 0, 1, 1);
    child.damage(0, 0, 1, 1);
    child_vp.set_destination(30, 30);
    child.commit();
    parent.commit();
    client.sync().await;
    tassert_eq!(child.server.buffer_abs_pos[LiveTL].get().size(), (30, 30));
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_consume_on_destroy(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let parent = &win.surface;

    let child = client.create_surface().await?;
    let child_vp = client.get_viewport(&child);
    let child_ss = client.get_subsurface(child.id, parent.id);
    let gc = client.create_surface().await?;
    let gc_vp = client.get_viewport(&gc);
    let gc_ss = client.get_subsurface(gc.id, child.id);
    let buffer = client.create_single_pixel_buffer(Color::SOLID_BLACK);

    gc.attach(buffer.id);
    gc_vp.set_destination(4, 4);
    gc.commit();
    child.attach(buffer.id);
    child_vp.set_destination(8, 8);
    child.commit();
    client.sync().await;
    tassert!(gc.server.buffer.is_none());

    gc_ss.destroy();
    client.sync().await;
    tassert!(gc.server.buffer.is_some());
    tassert_eq!(gc.server.buffer_abs_pos[LiveTL].get().size(), (4, 4));
    tassert!(child.server.buffer.is_none());

    child_ss.destroy();
    client.sync().await;
    tassert!(child.server.buffer.is_some());
    tassert_eq!(child.server.buffer_abs_pos[LiveTL].get().size(), (8, 8));
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_parent_destroy(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let parent = client.create_surface().await?;
    let child = client.create_surface().await?;
    let _ss = client.get_subsurface(child.id, parent.id);
    let buffer = client.create_single_pixel_buffer(Color::SOLID_BLACK);
    parent.attach(buffer.id);
    parent.commit();
    child.attach(buffer.id);
    child.commit();
    client.sync().await;
    tassert!(parent.server.children.borrow().is_some());
    client.send_wl_surface_destroy(parent.id);
    client.sync().await;
    child.commit();
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_extents_after_destroy(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let parent = &win.surface;
    let parent_extents = parent.server.extents.get();
    let buffer = client.create_single_pixel_buffer(Color::SOLID_BLACK);

    let child = client.create_surface().await?;
    let child_vp = client.get_viewport(&child);
    let child_ss = client.get_subsurface(child.id, parent.id);
    child_ss.set_desync();
    child_ss.set_position(10, 10);
    child.attach(buffer.id);
    child_vp.set_destination(20, 20);
    child.commit();
    parent.commit();
    client.sync().await;

    let gc = client.create_surface().await?;
    let gc_vp = client.get_viewport(&gc);
    let gc_ss = client.get_subsurface(gc.id, child.id);
    gc_ss.set_desync();
    gc_ss.set_position(-5, -5);
    child.commit();
    gc.attach(buffer.id);
    gc_vp.set_destination(5, 5);
    gc.commit();
    client.sync().await;
    tassert_eq!(child.server.extents.get().size(), (20, 20));

    child.commit();
    parent.commit();
    client.sync().await;
    tassert_eq!(
        child.server.extents.get(),
        Rect::new_sized_saturating(-5, -5, 25, 25)
    );
    tassert_eq!(parent.server.extents.get(), parent_extents);

    gc_vp.set_destination(8, 8);
    gc.commit();
    client.sync().await;

    gc_ss.destroy();
    client.sync().await;
    tassert_eq!(
        child.server.extents.get(),
        Rect::new_sized_saturating(0, 0, 20, 20)
    );
    tassert_eq!(parent.server.extents.get(), parent_extents);
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn create_child(
    client: &TestClient,
    parent: &TestSurface,
    size: i32,
) -> TestResult<(Rc<TestSurface>, Rc<TestSubsurface>)> {
    let child = client.create_surface().await?;
    let vp = client.get_viewport(&child);
    let ss = client.get_subsurface(child.id, parent.id);
    let buffer = client.create_single_pixel_buffer(Color::SOLID_BLACK);
    child.attach(buffer.id);
    vp.set_destination(size, size);
    child.commit();
    Ok((child, ss))
}

async fn test_visibility(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let parent = &win.surface;
    let (child, _child_ss) = create_child(&client, parent, 10).await?;
    let empty = client.create_surface().await?;
    client.get_subsurface(empty.id, parent.id);
    parent.commit();
    client.sync().await;
    tassert!(child.server.node_visible(LiveTL));
    tassert!(child.server.node_visible(RenderTL));
    tassert!(!empty.server.node_visible(LiveTL));

    run.cfg.show_workspace(ds.seat.id(), "other")?;
    client.sync().await;
    tassert!(!parent.server.node_visible(LiveTL));
    tassert!(!child.server.node_visible(LiveTL));
    tassert!(!child.server.node_visible(RenderTL));

    run.cfg.show_workspace(ds.seat.id(), "")?;
    client.sync().await;
    tassert!(parent.server.node_visible(LiveTL));
    tassert!(child.server.node_visible(LiveTL));
    tassert!(child.server.node_visible(RenderTL));
    tassert!(!empty.server.node_visible(LiveTL));
    Ok(())
}

async fn test_set_toplevel(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let parent = client.create_surface_ext().await?;
    let (child, _child_ss) = create_child(&client, &parent, 10).await?;
    let (gc, _gc_ss) = create_child(&client, &child, 5).await?;
    child.commit();
    tassert!(child.server.get_toplevel().is_none());
    tassert!(gc.server.get_toplevel().is_none());
    let xdg = client.create_xdg_surface(parent.id);
    let tl = xdg.create_toplevel().await?;
    parent.commit();
    client.sync().await;
    tassert!(child.server.get_toplevel().is_some());
    tassert!(gc.server.get_toplevel().is_some());
    let win = TestWindow {
        surface: parent,
        xdg,
        tl,
    };
    win.map2().await?;
    tassert!(child.server.node_visible(LiveTL));
    tassert!(gc.server.node_visible(LiveTL));
    Ok(())
}

async fn test_input_regions(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let enter = seat.pointer.enter.expect()?;
    let leave = seat.pointer.leave.expect()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let parent = &win.surface;
    let pos = parent.server.buffer_abs_pos[LiveTL].get();

    let (above, above_ss) = create_child(&client, parent, 20).await?;
    above_ss.set_position(100, 100);
    let (below, below_ss) = create_child(&client, parent, 20).await?;
    below_ss.set_position(10, 10);
    below_ss.place_below(parent.id);

    let empty = client.create_region().await?;
    client.send_wl_surface_set_input_region(above.id, empty.id);
    above.commit();

    let parent_region = client.create_region().await?;
    parent_region.add(Rect::new_sized_saturating(0, 0, pos.width(), pos.height()));
    parent_region.subtract(Rect::new_sized_saturating(0, 0, 50, 50));
    client.send_wl_surface_set_input_region(parent.id, parent_region.id);
    parent.commit();
    client.sync().await;

    ds.move_to(pos.x1() + 110, pos.y1() + 110);
    client.sync().await;
    tassert_eq!(take_last(&enter).map(|e| e.surface), Some(parent.id));

    ds.move_to(pos.x1() + 15, pos.y1() + 15);
    client.sync().await;
    tassert_eq!(take_last(&enter).map(|e| e.surface), Some(below.id));

    ds.move_to(pos.x1() + 40, pos.y1() + 40);
    client.sync().await;
    tassert_eq!(take_last(&leave).map(|e| e.surface), Some(below.id));
    tassert!(take_last(&enter).is_none());

    ds.move_to(pos.x1() + 200, pos.y1() + 200);
    client.sync().await;
    tassert_eq!(take_last(&enter).map(|e| e.surface), Some(parent.id));

    client.send_wl_surface_set_input_region(parent.id, WlRegionId::NONE);
    parent.commit();
    client.sync().await;
    ds.move_to(pos.x1() + 40, pos.y1() + 40);
    client.sync().await;
    tassert!(take_last(&leave).is_none());
    tassert!(take_last(&enter).is_none());
    ds.move_to(pos.x1() + 15, pos.y1() + 15);
    client.sync().await;
    tassert_eq!(take_last(&leave).map(|e| e.surface), None);
    tassert!(take_last(&enter).is_none());
    Ok(())
}

fn take_last<T>(e: &TestExpectedEvent<T>) -> Option<T> {
    let mut last = None;
    while let Ok(v) = e.next() {
        last = Some(v);
    }
    last
}

async fn test_layer_surface_child(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let surface = client.create_surface().await?;
    let ls = client.create_layer_surface(surface.id, 2, "test");
    ls.set_size(100, 100);
    surface.commit();
    client.sync().await;
    let Some(configure) = ls.configure.get() else {
        bail!("layer surface was not configured");
    };
    ls.ack_configure(configure.serial);
    let buffer = client.create_single_pixel_buffer(Color::SOLID_BLACK);
    let vp = client.get_viewport(&surface);
    vp.set_destination(100, 100);
    surface.attach(buffer.id);
    surface.commit();
    client.sync().await;
    tassert!(surface.server.node_visible(LiveTL));

    let (child, child_ss) = create_child(&client, &surface, 10).await?;
    surface.commit();
    client.sync().await;
    tassert!(child.server.node_visible(LiveTL));
    tassert!(child.server.get_toplevel().is_none());

    child_ss.destroy();
    client.sync().await;
    tassert!(!child.server.node_visible(LiveTL));
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}
