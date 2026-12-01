use crate::ifs::xdg_session_manager_v1::REASON_LAUNCH;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_fifo::TestFifo;
use crate::it::test_utils::test_window::TestWindow;
use crate::it::testrun::DefaultSetup;
use crate::it::testrun::TestRun;
use crate::theme::Color;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::WlBufferId;
use std::rc::Rc;

testcase!();

const HOUR_NSEC: u64 = 3_600_000_000_000;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    test_destroy_with_queued_commit(&run).await?;
    test_ext_changed_before_unmap(&run, &ds).await?;
    test_max_depth(&run).await?;
    test_kill_with_queued_commits(&run).await?;
    test_wait_entry_in_buffer_queue(&run, &ds).await?;
    test_latch_and_vblank(&run, &ds).await?;
    test_frame_requests(&run, &ds).await?;
    test_fifo_while_invisible(&run, &ds).await?;
    test_delayed_apply_error(&run, &ds).await?;
    test_restore_without_commit(&run).await?;
    Ok(())
}

async fn window_with_fifo(client: &TestClient) -> TestResult<(Rc<TestWindow>, Rc<TestFifo>)> {
    let win = client.create_window().await?;
    win.map2().await?;
    let fifo = client.get_fifo(&win.surface);
    Ok((win, fifo))
}

async fn settle(client: &TestClient, win: &TestWindow) -> TestResult {
    for _ in 0..10 {
        win.map().await?;
        client.sync().await;
        if win.xdg.last_serial.get().is_none() {
            return Ok(());
        }
    }
    bail!("window did not settle");
}

async fn queue_commit(client: &TestClient, win: &TestWindow, fifo: &TestFifo, buffer: WlBufferId) {
    fifo.set_barrier();
    win.surface.commit();
    client.sync().await;
    fifo.wait_barrier();
    win.surface.attach(buffer);
    win.surface.commit();
    client.sync().await;
}

async fn test_destroy_with_queued_commit(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let (win, fifo) = window_with_fifo(&client).await?;
    let buffer = client.create_single_pixel_buffer(Color::from_srgb(255, 0, 0));
    buffer.released.set(false);
    queue_commit(&client, &win, &fifo, buffer.id).await;
    tassert!(!buffer.released.get());

    let server = win.surface.server.clone();
    client.send_wp_fifo_v1_destroy(fifo.id);
    win.tl.core.destroy();
    client.send_xdg_surface_destroy(win.xdg.id);
    client.send_wl_surface_destroy(win.surface.id);
    client.sync().await;
    tassert!(buffer.released.get());
    tassert!(server.buffer.is_none());
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_ext_changed_before_unmap(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    let client = run.create_client()?;
    let (win, fifo) = window_with_fifo(&client).await?;
    queue_commit(&client, &win, &fifo, WlBufferId::NONE).await;
    tassert!(win.surface.server.buffer.is_some());

    win.tl.core.destroy();
    client.send_xdg_surface_destroy(win.xdg.id);
    let xdg = client.create_xdg_surface(win.surface.id);
    let tl = xdg.create_toplevel().await?;
    client.sync().await;

    run.state.latch(ds.connector.id);
    client.sync().await;
    tassert!(win.surface.server.buffer.is_none());

    tassert!(tl.server.tl_data().workspace[LiveTL].get().is_none());
    let _ = xdg;
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_max_depth(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let (win, fifo) = window_with_fifo(&client).await?;
    queue_commit(&client, &win, &fifo, WlBufferId::NONE).await;
    for _ in 0..300 {
        win.surface.commit();
    }
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_err());
    Ok(())
}

async fn test_kill_with_queued_commits(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let timer = client.get_commit_timer(&win.surface);
    let buffer = client.create_single_pixel_buffer(Color::from_srgb(255, 0, 0));
    buffer.released.set(false);
    timer.set_timestamp(run.state.now_nsec() + HOUR_NSEC);
    win.surface.attach(buffer.id);
    win.surface.commit();
    win.surface.commit();

    let surface = client.create_surface().await?;
    client.get_subsurface(surface.id, win.surface.id);
    surface.commit();
    win.surface.commit();
    client.sync().await;
    tassert!(!buffer.released.get());

    win.tl.core.destroy();
    client.send_xdg_surface_destroy(win.xdg.id);
    client.send_wl_surface_destroy(win.surface.id);
    client.sync().await;
    tassert!(!buffer.released.get());

    client.client.kill();
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_err());
    Ok(())
}

async fn test_wait_entry_in_buffer_queue(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    let client = run.create_client()?;
    let (win, fifo) = window_with_fifo(&client).await?;
    let parent = &win.surface;

    let child = client.create_surface().await?;
    let child_vp = client.get_viewport(&child);
    let ss = client.get_subsurface(child.id, parent.id);
    ss.set_desync();
    let child_fifo = client.get_fifo(&child);
    let child_buffer1 = client.create_single_pixel_buffer(Color::from_srgb(0, 255, 0));
    child.attach(child_buffer1.id);
    child_vp.set_destination(10, 10);
    child_fifo.set_barrier();
    child.commit();
    parent.commit();
    client.sync().await;
    tassert!(child.server.node_visible(LiveTL));

    let child_buffer2 = client.create_single_pixel_buffer(Color::from_srgb(0, 0, 255));
    child_vp.set_destination(20, 20);
    child.attach(child_buffer2.id);
    child_fifo.wait_barrier();
    child.commit();
    client.sync().await;
    tassert_eq!(child.server.buffer_abs_pos[LiveTL].get().size(), (10, 10));

    let parent_buffer = client.create_single_pixel_buffer(Color::from_srgb(255, 0, 0));
    queue_commit(&client, &win, &fifo, parent_buffer.id).await;

    ss.set_sync();
    child_vp.set_destination(30, 30);
    child.commit();
    parent.commit();
    client.sync().await;
    tassert_eq!(child.server.buffer_abs_pos[LiveTL].get().size(), (10, 10));

    run.state.latch(ds.connector.id);
    client.sync().await;
    tassert_eq!(child.server.buffer_abs_pos[LiveTL].get().size(), (30, 30));
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_latch_and_vblank(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    let client = run.create_client()?;
    let (win, fifo) = window_with_fifo(&client).await?;
    let connector = ds.connector.id;

    settle(&client, &win).await?;
    let frame = win.surface.frame();
    win.surface.commit();
    client.sync().await;
    run.cfg.show_workspace(ds.seat.id(), "other")?;
    client.sync().await;
    tassert!(!win.surface.server.node_visible(LiveTL));
    run.state.vblank(connector);
    client.sync().await;
    let _ = frame;
    run.cfg.show_workspace(ds.seat.id(), "")?;
    client.sync().await;

    fifo.set_barrier();
    win.surface.commit();
    client.sync().await;
    run.state.latch(connector);
    client.sync().await;
    run.state.latch(connector);
    client.sync().await;

    fifo.set_barrier();
    win.surface.commit();
    client.sync().await;
    run.state.latch(connector);
    client.sync().await;
    let presentation = client.bind_presentation(2);
    let _feedback = presentation.feedback(&win.surface);
    win.surface.commit();
    client.sync().await;
    run.state.latch_tearing(connector);
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_frame_requests(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let connector = &ds.connector;

    settle(&client, &win).await?;
    let frame1 = win.surface.frame();
    win.surface.damage(0, 0, 1, 1);
    win.surface.commit();
    client.sync().await;
    tassert!(!frame1.done.get());
    run.state.vblank(connector.id);
    client.sync().await;
    tassert!(frame1.done.get());

    ds.output.schedule.set_vrr_enabled(true);
    let frame2 = win.surface.frame();
    win.surface.commit();
    client.sync().await;
    run.state.vblank(connector.id);
    client.sync().await;
    tassert!(frame2.done.get());
    ds.output.schedule.set_vrr_enabled(false);
    Ok(())
}

async fn test_fifo_while_invisible(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    let client = run.create_client()?;
    let surface = client.create_surface().await?;
    let fifo = client.get_fifo(&surface);
    let buffer1 = client.create_single_pixel_buffer(Color::from_srgb(255, 0, 0));
    let buffer2 = client.create_single_pixel_buffer(Color::from_srgb(0, 255, 0));
    surface.attach(buffer1.id);
    fifo.set_barrier();
    surface.commit();
    client.sync().await;
    tassert!(!surface.server.node_visible(LiveTL));
    buffer1.released.set(false);
    fifo.wait_barrier();
    surface.attach(buffer2.id);
    surface.commit();
    client.sync().await;
    tassert!(!buffer1.released.get());
    run.state.latch(ds.connector.id);
    client.sync().await;
    tassert!(!buffer1.released.get());
    Ok(())
}

async fn test_delayed_apply_error(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    let client = run.create_client()?;
    let (win, fifo) = window_with_fifo(&client).await?;
    fifo.set_barrier();
    win.surface.commit();
    client.sync().await;
    fifo.wait_barrier();
    win.surface.viewport.set_source(0, 0, 2, 2);
    win.surface.commit();
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_ok());
    run.state.latch(ds.connector.id);
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_err());
    Ok(())
}

async fn test_restore_without_commit(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let session = client.get_session(REASON_LAUNCH, None);
    session.add_toplevel(&win, "win");
    let session_id = session.result_created().await?;

    let session = client.get_session(REASON_LAUNCH, Some(&session_id));
    let win = client.create_window_no_commit().await?;
    let toplevel_session = session.restore_toplevel(&win, "win");
    toplevel_session.destroy();
    win.surface.commit();
    client.sync().await;
    win.map2().await?;
    tassert!(win.surface.server.node_visible(LiveTL));
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}
