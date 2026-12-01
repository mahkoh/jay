use crate::ifs::wl_seat::BTN_LEFT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_pointer_constraints::LIFETIME_PERSISTENT;
use crate::it::test_utils::test_expected_event::TestExpectedEvent;
use crate::it::testrun::DefaultSetup;
use crate::it::testrun::TestRun;
use crate::theme::Color;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::WlBufferId;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    test_cursor(&run, &ds).await?;
    test_dnd_icon(&run, &ds).await?;
    test_inhibitors_and_constraints(&run, &ds).await?;
    test_activation(&run).await?;
    Ok(())
}

fn take_last<T>(e: &TestExpectedEvent<T>) -> Option<T> {
    let mut last = None;
    while let Ok(v) = e.next() {
        last = Some(v);
    }
    last
}

async fn test_cursor(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let enter = seat.pointer.enter.expect()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let (x, y) = win.surface.server.buffer_abs_pos[LiveTL].get().center();
    ds.move_to(x, y);
    client.sync().await;
    let Some(enter) = take_last(&enter) else {
        bail!("pointer did not enter the window");
    };

    let cursor = client.create_surface().await?;
    let viewport = client.get_viewport(&cursor);
    let buffer1 = client.create_single_pixel_buffer(Color::from_srgb(255, 0, 0));
    cursor.attach(buffer1.id);
    viewport.set_destination(10, 10);
    cursor.commit();
    seat.pointer.set_cursor(enter.serial, Some(&cursor), 2, 2);
    seat.pointer.set_cursor(enter.serial, Some(&cursor), 3, 3);
    client.sync().await;
    tassert!(cursor.server.is_cursor());
    tassert!(cursor.server.node_visible(LiveTL));

    let buffer2 = client.create_single_pixel_buffer(Color::from_srgb(0, 255, 0));
    cursor.attach(buffer2.id);
    viewport.set_destination(12, 12);
    cursor.commit();
    client.sync().await;
    tassert_eq!(cursor.server.buffer_abs_pos[LiveTL].get().size(), (12, 12));

    cursor.damage(0, 0, 1, 1);
    cursor.damage_buffer(0, 0, 1, 1);
    cursor.commit();
    client.sync().await;

    for i in 0..40 {
        cursor.damage_buffer(i, i, 1, 1);
    }
    cursor.commit();
    client.sync().await;

    cursor.attach(WlBufferId::NONE);
    cursor.commit();
    client.sync().await;
    tassert!(cursor.server.buffer.is_none());
    tassert!(cursor.server.node_visible(LiveTL));
    cursor.damage_buffer(0, 0, 1, 1);
    cursor.commit();
    client.sync().await;

    cursor.attach(buffer1.id);
    cursor.commit();
    client.sync().await;
    tassert!(cursor.server.buffer.is_some());
    tassert!(run.state.clients.get(client.id).is_ok());
    seat.pointer.set_cursor(enter.serial, None, 0, 0);
    client.sync().await;
    Ok(())
}

async fn test_dnd_icon(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let button = seat.pointer.button.expect()?;
    let win1 = client.create_window().await?;
    win1.map2().await?;
    let win2 = client.create_window().await?;
    win2.map2().await?;
    let dev = client.get_data_device(&seat.seat);
    client.sync().await;

    let (x, y) = win1.tl.server.node_absolute_position(LiveTL).center();
    ds.move_to(x, y);
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    let Some(button) = take_last(&button) else {
        bail!("no button event");
    };

    let icon = client.create_surface().await?;
    let icon_vp = client.get_viewport(&icon);
    let buffer = client.create_single_pixel_buffer(Color::from_srgb(0, 0, 255));
    icon.attach(buffer.id);
    icon_vp.set_destination(8, 8);
    icon.commit();
    let src = client.create_data_source();
    src.offer("text/plain");
    src.set_actions(1);
    dev.start_drag(&src, &win1.surface, Some(&icon), button.serial);
    client.sync().await;
    tassert!(icon.server.node_visible(LiveTL));

    icon.damage_buffer(0, 0, 1, 1);
    icon.damage(0, 0, 1, 1);
    icon.commit();
    client.sync().await;

    let (x, y) = win2.tl.server.node_absolute_position(LiveTL).center();
    ds.move_to(x, y);
    client.sync().await;
    ds.move_to(x + 5, y + 5);
    client.sync().await;
    ds.move_to(x + 10, y + 10);
    client.sync().await;

    client.send_wl_surface_destroy(icon.id);
    client.sync().await;
    tassert!(!icon.server.node_visible(LiveTL));

    drop(click);
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_inhibitors_and_constraints(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let win = client.create_window().await?;
    win.map2().await?;
    let surface = &win.surface;
    let (x, y) = surface.server.buffer_abs_pos[LiveTL].get().center();
    ds.move_to(x, y);
    client.sync().await;

    let _inhibitor = client.create_idle_inhibitor(surface);
    let lp = client.lock_pointer(surface, &seat.pointer, None, LIFETIME_PERSISTENT);
    let locked = lp.locked.expect()?;
    client.sync().await;
    locked.next()?;
    tassert!(run.state.idle.inhibitors.is_not_empty());

    run.cfg.show_workspace(ds.seat.id(), "other")?;
    client.sync().await;
    tassert!(!surface.server.node_visible(LiveTL));
    tassert!(run.state.idle.inhibitors.is_empty());

    run.cfg.show_workspace(ds.seat.id(), "")?;
    client.sync().await;
    tassert!(surface.server.node_visible(LiveTL));
    tassert!(run.state.idle.inhibitors.is_not_empty());

    win.tl.core.destroy();
    client.send_xdg_surface_destroy(win.xdg.id);
    client.send_wl_surface_destroy(surface.id);
    client.sync().await;
    tassert!(run.state.idle.inhibitors.is_empty());
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_activation(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let surface = client.create_surface().await?;
    let token = client.get_activation_token().await?;
    client.activate(&surface, &token);
    client.sync().await;
    tassert!(surface.server.get_toplevel().is_none());

    let win = client.create_window().await?;
    win.map2().await?;
    let token = client.get_activation_token().await?;
    client.activate(&win.surface, &token);
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}
