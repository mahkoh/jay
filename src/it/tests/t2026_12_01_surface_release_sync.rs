use crate::format::ARGB8888;
use crate::it::test_backend::TestrunSetupOptions;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_buffer::TestBuffer;
use crate::it::test_ifs::test_surface::TestSurface;
use crate::it::test_mem::TestMem;
use crate::it::test_utils::test_window::TestWindow;
use crate::it::testrun::TestRun;
use crate::syncobj::SyncobjCtx;
use crate::syncobj::SyncobjError;
use crate::syncobj::wait_for_syncobj::SyncobjWaiter;
use crate::theme::Color;
use crate::utils::errorfmt::ErrorFmt;
use crate::video::LINEAR_MODIFIER;
use crate::video::drm::syncobj::Syncobj;
use crate::video::drm::syncobj::SyncobjPoint;
use crate::wire::JaySyncFileSurfaceId;
use crate::wire::jay_sync_file_release::*;
use std::cell::Cell;
use std::rc::Rc;

testcase!();

const OPTIONS: TestrunSetupOptions = TestrunSetupOptions {
    need_syncobj: true,
    render_node: None,
    supports_invalid_modifier: false,
    no_xrgb8888: false,
    xrgb8888_write_modifiers: None,
    supports_alpha_modes: false,
    slow_ram_access: false,
    defer_shm_uploads: false,
    render_sync_files: true,
};

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup2(OPTIONS).await?;
    let eng = run.state.render_ctx.get().unwrap();
    let Some(ctx) = eng.syncobj_ctx().cloned() else {
        log::warn!(
            "Cannot test explicit sync on this system: render context does not support sync objects"
        );
        return Ok(());
    };
    let syncobj = match ctx.create_syncobj() {
        Ok(s) => Rc::new(s),
        Err(e) => {
            log::warn!("Cannot test explicit sync on this system: {}", ErrorFmt(e));
            return Ok(());
        }
    };
    test_syncobj_release(&run, &ctx, &syncobj).await?;
    test_implicit_release(&run).await?;
    test_sync_file_release(&run, true).await?;
    test_sync_file_release(&run, false).await?;
    test_sync_file_release_without_buffer(&run).await?;
    test_sync_file_acquire(&run, &ctx).await?;
    Ok(())
}

async fn test_sync_file_acquire(run: &Rc<TestRun>, ctx: &Rc<SyncobjCtx>) -> TestResult {
    let client = run.create_client()?;
    let child = create_child(&client).await?;
    let sfs = get_sync_file_surface(&client, &child.surface);
    let file = ctx.create_signaled_sync_file()?;
    let buffer = client.create_shm_buffer(4, 4)?;
    client.send_jay_sync_file_surface_set_acquire_async(sfs, &file.0);
    child.surface.attach(buffer.buffer.id);
    child.commit(&client).await;
    wait_until(run, "commit was not applied", || {
        child.surface.server.buffer.is_some()
    })
    .await?;
    let buffer2 = client.create_shm_buffer(4, 4)?;
    client.send_jay_sync_file_surface_set_acquire_immediate(sfs);
    child.surface.attach(buffer2.buffer.id);
    child.commit(&client).await;
    tassert!(
        child
            .surface
            .server
            .buffer
            .get()
            .is_some_and(|b| b.buffer.buf.id == buffer2.buffer.id)
    );
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

#[derive(Default)]
struct Waiter(Cell<bool>);

impl SyncobjWaiter for Waiter {
    fn done(self: Rc<Self>, result: Result<(), SyncobjError>) {
        if result.is_ok() {
            self.0.set(true);
        }
    }
}

#[derive(Default)]
struct Release {
    immediate: Cell<bool>,
    sync_file: Cell<bool>,
}

synthetic_event_handler!(Release);

impl JaySyncFileReleaseEventHandler for Release {
    type Error = TestErrorError;

    fn release_immediate(&self, _ev: ReleaseImmediate, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.immediate.set(true);
        Ok(())
    }

    fn release_async(&self, _ev: ReleaseAsync, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.sync_file.set(true);
        Ok(())
    }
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

struct Child {
    win: Rc<TestWindow>,
    surface: Rc<TestSurface>,
}

async fn create_child(client: &TestClient) -> TestResult<Child> {
    let win = client.create_window().await?;
    win.map2().await?;
    let surface = client.create_surface().await?;
    client.get_subsurface(surface.id, win.surface.id);
    Ok(Child { win, surface })
}

impl Child {
    async fn commit(&self, client: &TestClient) {
        self.surface.commit();
        self.win.surface.commit();
        client.sync().await;
    }
}

async fn test_syncobj_release(
    run: &Rc<TestRun>,
    ctx: &Rc<SyncobjCtx>,
    syncobj: &Rc<Syncobj>,
) -> TestResult {
    let client = run.create_client()?;
    let timeline = client.import_syncobj_timeline(syncobj);
    let child = create_child(&client).await?;
    let sync = client.get_syncobj_surface(&child.surface);
    let buffer1 = client.create_shm_buffer(4, 4)?;
    buffer1.fill(Color::from_srgb(255, 0, 0));
    child.surface.attach(buffer1.buffer.id);
    sync.set_acquire_point(&timeline, 1);
    sync.set_release_point(&timeline, 2);
    child.commit(&client).await;
    ctx.signal(syncobj, SyncobjPoint(1))?;
    wait_until(run, "commit was not applied", || {
        child.surface.server.buffer.is_some()
    })
    .await?;

    client.take_screenshot(false).await?;

    let waiter = Rc::new(Waiter::default());
    let _handle =
        run.state
            .wait_for_syncobj
            .wait(syncobj, SyncobjPoint(2), true, waiter.clone())?;
    sync.destroy();
    let buffer2 = client.create_shm_buffer(4, 4)?;
    child.surface.attach(buffer2.buffer.id);
    child.commit(&client).await;
    wait_until(run, "release point was not signaled", || waiter.0.get()).await?;
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

fn create_dmabuf_buffer(client: &TestClient) -> TestResult<(Rc<TestMem>, Rc<TestBuffer>)> {
    let mem = TestMem::new(4 * 4 * 4)?;
    let params = client.send_zwp_linux_dmabuf_v1_create_params();
    client.send_zwp_linux_buffer_params_v1_add(params, &mem.fd, 0, 0, 16, LINEAR_MODIFIER);
    let id = client.send_zwp_linux_buffer_params_v1_create_immed(params, 4, 4, ARGB8888.drm, 0);
    let buffer = Rc::new(TestBuffer {
        id,
        released: Cell::new(true),
    });
    client.set_synthetic_event_handler(id, &buffer);
    Ok((mem, buffer))
}

async fn test_implicit_release(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let child = create_child(&client).await?;
    let (_mem, buffer) = create_dmabuf_buffer(&client)?;
    child.surface.attach(buffer.id);
    child.commit(&client).await;
    wait_until(run, "commit was not applied", || {
        child.surface.server.buffer.is_some()
    })
    .await?;

    client.take_screenshot(false).await?;

    let buffer2 = client.create_shm_buffer(4, 4)?;
    child.surface.attach(buffer2.buffer.id);
    child.commit(&client).await;
    tassert!(
        child
            .surface
            .server
            .buffer
            .get()
            .is_some_and(|b| b.buffer.buf.client_dmabuf.is_none())
    );
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

fn get_sync_file_surface(client: &TestClient, surface: &TestSurface) -> JaySyncFileSurfaceId {
    client.send_jay_compositor_get_sync_file_surface(surface.id)
}

fn get_release(client: &TestClient, sfs: JaySyncFileSurfaceId) -> Rc<Release> {
    let id = client.send_jay_sync_file_surface_get_release(sfs);
    let release = Rc::new(Release::default());
    client.set_synthetic_event_handler(id, &release);
    release
}

async fn test_sync_file_release(run: &Rc<TestRun>, render: bool) -> TestResult {
    let client = run.create_client()?;
    let child = create_child(&client).await?;
    let sfs = get_sync_file_surface(&client, &child.surface);
    let buffer1 = client.create_shm_buffer(4, 4)?;
    let release = get_release(&client, sfs);
    child.surface.attach(buffer1.buffer.id);
    child.commit(&client).await;
    tassert!(child.surface.server.buffer.is_some());

    if render {
        client.take_screenshot(false).await?;
    }

    let buffer2 = client.create_shm_buffer(4, 4)?;
    child.surface.attach(buffer2.buffer.id);
    child.commit(&client).await;
    if render {
        tassert!(release.sync_file.get());
        tassert!(!release.immediate.get());
    } else {
        tassert!(release.immediate.get());
        tassert!(!release.sync_file.get());
    }
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_sync_file_release_without_buffer(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let surface = client.create_surface().await?;
    let sfs = get_sync_file_surface(&client, &surface);
    get_release(&client, sfs);
    surface.commit();
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_err());
    Ok(())
}
