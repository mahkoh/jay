use crate::format::ARGB8888;
use crate::gfx_api::ReleaseSync;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_buffer::TestBuffer;
use crate::it::test_mem::TestMem;
use crate::it::testrun::DefaultSetup;
use crate::it::testrun::TestRun;
use crate::theme::Color;
use crate::tree::TreeTimeline::LiveTL;
use crate::video::LINEAR_MODIFIER;
use std::cell::Cell;
use std::rc::Rc;

testcase!();

const HOUR_NSEC: u64 = 3_600_000_000_000;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    test_implicit_sync(&run).await?;
    test_subsurface_polls(&run).await?;
    test_fifo(&run, &ds).await?;
    test_commit_time(&run, &ds).await?;
    test_gfx_ctx_change(&run).await?;
    test_no_render_ctx(&run).await?;
    test_upload_error_after_poll(&run).await?;
    test_apply_error_after_poll(&run).await?;
    Ok(())
}

async fn ring_iteration(run: &TestRun) {
    let debouncer = run.state.ring.debouncer(0);
    debouncer.debounce().await;
    debouncer.debounce().await;
    run.state.idle().await;
}

async fn wait_until(run: &TestRun, what: &str, mut f: impl FnMut() -> bool) -> TestResult {
    for _ in 0..100 {
        if f() {
            return Ok(());
        }
        ring_iteration(run).await;
    }
    bail!("{what}");
}

struct DmabufBuffer {
    _mem: Rc<TestMem>,
    buffer: Rc<TestBuffer>,
}

fn create_dmabuf_buffer(client: &TestClient, width: i32, height: i32) -> TestResult<DmabufBuffer> {
    let mem = TestMem::new((width * height * 4) as usize)?;
    let params = client.send_zwp_linux_dmabuf_v1_create_params();
    client.send_zwp_linux_buffer_params_v1_add(
        params,
        &mem.fd,
        0,
        0,
        (width * 4) as u32,
        LINEAR_MODIFIER,
    );
    let id =
        client.send_zwp_linux_buffer_params_v1_create_immed(params, width, height, ARGB8888.drm, 0);
    let buffer = Rc::new(TestBuffer {
        id,
        released: Cell::new(true),
    });
    client.set_synthetic_event_handler(id, &buffer);
    Ok(DmabufBuffer { _mem: mem, buffer })
}

async fn test_implicit_sync(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let surface = client.create_surface().await?;
    let buffer1 = create_dmabuf_buffer(&client, 4, 4)?;
    let buffer2 = create_dmabuf_buffer(&client, 6, 6)?;

    surface.attach(buffer1.buffer.id);
    surface.commit();
    client.sync().await;
    wait_until(run, "condition 1", || surface.server.buffer.is_some()).await?;
    let Some(buffer) = surface.server.buffer.get() else {
        bail!("dmabuf buffer was not applied");
    };
    tassert_eq!(buffer.release_sync.get(), ReleaseSync::Implicit);
    tassert!(buffer.buffer.buf.client_dmabuf.is_some());
    tassert!(surface.server.prime.buffer().is_none());

    surface.attach(buffer2.buffer.id);
    surface.commit();
    client.sync().await;
    wait_until(run, "condition 2", || {
        surface.server.buffer_abs_pos[LiveTL].get().size() == (6, 6)
    })
    .await?;
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_subsurface_polls(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let parent = client.create_surface().await?;
    let child = client.create_surface().await?;
    client.get_subsurface(child.id, parent.id);
    let spb_child = client.create_surface().await?;
    client.get_subsurface(spb_child.id, parent.id);
    let moved_child = client.create_surface().await?;
    let moved_child_ss = client.get_subsurface(moved_child.id, parent.id);
    let buffer1 = create_dmabuf_buffer(&client, 4, 4)?;
    let buffer2 = create_dmabuf_buffer(&client, 4, 4)?;
    let spb = client.create_single_pixel_buffer(Color::SOLID_BLACK);
    child.attach(buffer1.buffer.id);
    child.commit();
    spb_child.attach(spb.id);
    spb_child.commit();
    moved_child_ss.set_position(1, 1);
    parent.attach(buffer2.buffer.id);
    parent.damage(0, 0, 1, 1);
    parent.commit();
    client.sync().await;
    tassert!(parent.server.buffer.is_none());
    wait_until(run, "condition 3", || parent.server.buffer.is_some()).await?;
    tassert!(child.server.buffer.is_some());
    tassert!(spb_child.server.buffer.is_some());
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_fifo(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let fifo = client.get_fifo(&win.surface);
    fifo.set_barrier();
    win.surface.commit();
    client.sync().await;

    let buffer = create_dmabuf_buffer(&client, 4, 4)?;
    fifo.wait_barrier();
    win.surface.attach(buffer.buffer.id);
    win.surface.commit();
    client.sync().await;
    for _ in 0..3 {
        ring_iteration(run).await;
    }
    tassert!(
        win.surface
            .server
            .buffer
            .get()
            .is_some_and(|b| b.buffer.buf.client_dmabuf.is_none())
    );

    run.state.latch(ds.connector.id);
    client.sync().await;
    wait_until(run, "condition 4", || {
        win.surface
            .server
            .buffer
            .get()
            .is_some_and(|b| b.buffer.buf.client_dmabuf.is_some())
    })
    .await?;
    tassert!(
        win.surface
            .server
            .buffer
            .get()
            .is_some_and(|b| b.buffer.buf.client_dmabuf.is_some())
    );
    Ok(())
}

async fn test_commit_time(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult {
    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let timer = client.get_commit_timer(&win.surface);
    let buffer = create_dmabuf_buffer(&client, 4, 4)?;
    let present = run.state.now_nsec() + HOUR_NSEC;
    timer.set_timestamp(present);
    win.surface.attach(buffer.buffer.id);
    win.surface.commit();
    client.sync().await;
    for _ in 0..3 {
        ring_iteration(run).await;
    }
    tassert!(
        win.surface
            .server
            .buffer
            .get()
            .is_some_and(|b| b.buffer.buf.client_dmabuf.is_none())
    );

    ds.output.before_latch(present).await;
    client.sync().await;
    tassert!(
        win.surface
            .server
            .buffer
            .get()
            .is_some_and(|b| b.buffer.buf.client_dmabuf.is_some())
    );
    Ok(())
}

async fn test_gfx_ctx_change(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let surface = client.create_surface().await?;
    let buffer = create_dmabuf_buffer(&client, 4, 4)?;
    surface.attach(buffer.buffer.id);
    surface.commit();
    client.sync().await;
    wait_until(run, "condition 5", || surface.server.buffer.is_some()).await?;

    run.backend.reinstall_render_context(Default::default())?;
    client.sync().await;
    let Some(buffer) = surface.server.buffer.get() else {
        bail!("buffer was lost");
    };
    tassert!(buffer.buffer.buf.had_buffer_texture.get());
    tassert_eq!(buffer.release_sync.get(), ReleaseSync::Implicit);
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_no_render_ctx(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let surface = client.create_surface().await?;
    let buffer = create_dmabuf_buffer(&client, 4, 4)?;
    surface.attach(buffer.buffer.id);
    surface.commit();
    client.sync().await;
    run.state.set_render_ctx(None);
    wait_until(run, "commit was not applied", || {
        surface.server.buffer.is_some()
    })
    .await?;
    run.backend.reinstall_render_context(Default::default())?;
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_upload_error_after_poll(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let parent = client.create_surface().await?;
    let child = client.create_surface().await?;
    client.get_subsurface(child.id, parent.id);
    let shm = client.create_shm_buffer(4, 4)?;
    let buffer = create_dmabuf_buffer(&client, 4, 4)?;
    child.attach(shm.buffer.id);
    child.commit();
    parent.attach(buffer.buffer.id);
    parent.commit();
    client.sync().await;
    run.state.set_render_ctx(None);
    wait_until(run, "client was not disconnected", || {
        run.state.clients.get(client.id).is_err()
    })
    .await?;
    run.backend.reinstall_render_context(Default::default())?;
    client.sync().await;
    Ok(())
}

async fn test_apply_error_after_poll(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let surface = client.create_surface().await?;
    let viewport = client.get_viewport(&surface);
    let buffer = create_dmabuf_buffer(&client, 4, 4)?;
    viewport.set_source(0, 0, 8, 8);
    surface.attach(buffer.buffer.id);
    surface.commit();
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_ok());
    wait_until(run, "client was not disconnected", || {
        run.state.clients.get(client.id).is_err()
    })
    .await?;
    Ok(())
}
