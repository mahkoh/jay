use crate::it::test_backend::TestrunSetupOptions;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_syncobj_timeline::TestSyncobjTimeline;
use crate::it::testrun::TestRun;
use crate::syncobj::SyncobjCtx;
use crate::syncobj::SyncobjError;
use crate::syncobj::wait_for_syncobj::SyncobjWaiter;
use crate::syncobj::wait_for_syncobj::WaitForSyncobjHandle;
use crate::theme::Color;
use crate::utils::errorfmt::ErrorFmt;
use crate::video::drm::syncobj::Syncobj;
use crate::video::drm::syncobj::SyncobjPoint;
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
    render_sync_files: false,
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
    test_sync_point_errors(&run, &syncobj).await?;
    test_two_acquire_points(&run, &ctx, &syncobj).await?;
    test_uncommitted_release_point(&run, &ctx, &syncobj).await?;
    test_release_without_render_ctx(&run, &ctx, &syncobj, None).await?;
    test_release_without_render_ctx(
        &run,
        &ctx,
        &syncobj,
        Some(TestrunSetupOptions {
            need_syncobj: false,
            ..OPTIONS
        }),
    )
    .await?;
    run.backend.reinstall_render_context(OPTIONS)?;
    test_wait_error(&run, &syncobj).await?;
    run.backend.reinstall_render_context(OPTIONS)?;
    Ok(())
}

async fn test_wait_error(run: &Rc<TestRun>, syncobj: &Rc<Syncobj>) -> TestResult {
    let client = run.create_client()?;
    let timeline = client.import_syncobj_timeline(syncobj);
    let surface = client.create_surface().await?;
    let sync = client.get_syncobj_surface(&surface);
    attach_with_points(
        &client,
        &surface,
        &sync,
        &timeline,
        Points {
            acquire: 20_000,
            release: 20_001,
        },
    );
    surface.commit();
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_ok());
    run.state.set_render_ctx(None);
    wait_until(run, "client was not disconnected", || {
        run.state.clients.get(client.id).is_err()
    })
    .await?;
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

fn wait_for_point(
    run: &TestRun,
    syncobj: &Rc<Syncobj>,
    point: u64,
) -> TestResult<(Rc<Waiter>, WaitForSyncobjHandle)> {
    let waiter = Rc::new(Waiter::default());
    let handle =
        run.state
            .wait_for_syncobj
            .wait(syncobj, SyncobjPoint(point), true, waiter.clone())?;
    Ok((waiter, handle))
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

async fn expect_disconnected(run: &TestRun, client: &TestClient) -> TestResult {
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_err());
    Ok(())
}

async fn test_sync_point_errors(run: &Rc<TestRun>, syncobj: &Rc<Syncobj>) -> TestResult {
    {
        let client = run.create_client()?;
        let surface = client.create_surface().await?;
        let _sync = client.get_syncobj_surface(&surface);
        surface.commit();
        client.sync().await;
        tassert!(run.state.clients.get(client.id).is_ok());
        let buffer = client.create_single_pixel_buffer(Color::SOLID_BLACK);
        surface.attach(buffer.id);
        surface.commit();
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let timeline = client.import_syncobj_timeline(syncobj);
        let surface = client.create_surface().await?;
        let sync = client.get_syncobj_surface(&surface);
        sync.set_acquire_point(&timeline, 1);
        sync.set_release_point(&timeline, 2);
        surface.commit();
        expect_disconnected(run, &client).await?;
    }
    {
        let client = run.create_client()?;
        let timeline = client.import_syncobj_timeline(syncobj);
        let surface = client.create_surface().await?;
        let sync = client.get_syncobj_surface(&surface);
        let buffer = client.create_single_pixel_buffer(Color::SOLID_BLACK);
        surface.attach(buffer.id);
        sync.set_acquire_point(&timeline, 1);
        surface.commit();
        expect_disconnected(run, &client).await?;
    }
    Ok(())
}

struct Points {
    acquire: u64,
    release: u64,
}

fn attach_with_points(
    client: &TestClient,
    surface: &crate::it::test_ifs::test_surface::TestSurface,
    sync: &crate::it::test_ifs::test_syncobj_surface::TestSyncobjSurface,
    timeline: &TestSyncobjTimeline,
    points: Points,
) {
    let buffer = client.create_single_pixel_buffer(Color::SOLID_BLACK);
    surface.attach(buffer.id);
    sync.set_acquire_point(timeline, points.acquire);
    sync.set_release_point(timeline, points.release);
}

async fn test_two_acquire_points(
    run: &Rc<TestRun>,
    ctx: &Rc<SyncobjCtx>,
    syncobj: &Rc<Syncobj>,
) -> TestResult {
    let client = run.create_client()?;
    let timeline = client.import_syncobj_timeline(syncobj);
    let parent = client.create_surface().await?;
    let parent_sync = client.get_syncobj_surface(&parent);
    let child = client.create_surface().await?;
    let child_sync = client.get_syncobj_surface(&child);
    client.get_subsurface(child.id, parent.id);

    attach_with_points(
        &client,
        &child,
        &child_sync,
        &timeline,
        Points {
            acquire: 101,
            release: 201,
        },
    );
    child.commit();
    attach_with_points(
        &client,
        &parent,
        &parent_sync,
        &timeline,
        Points {
            acquire: 102,
            release: 202,
        },
    );
    parent.commit();
    client.sync().await;
    tassert!(parent.server.buffer.is_none());
    tassert!(child.server.buffer.is_none());

    ctx.signal(syncobj, SyncobjPoint(102))?;
    wait_until(run, "commit was not applied", || {
        parent.server.buffer.is_some() && child.server.buffer.is_some()
    })
    .await?;

    let (child_released, _h1) = wait_for_point(run, syncobj, 201)?;
    child_sync.destroy();
    let buffer = client.create_single_pixel_buffer(Color::SOLID_BLACK);
    child.attach(buffer.id);
    child.commit();
    parent_sync.destroy();
    parent.commit();
    client.sync().await;
    wait_until(run, "release point was not signaled", || {
        child_released.0.get()
    })
    .await?;
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_uncommitted_release_point(
    run: &Rc<TestRun>,
    ctx: &Rc<SyncobjCtx>,
    syncobj: &Rc<Syncobj>,
) -> TestResult {
    let client = run.create_client()?;
    let timeline = client.import_syncobj_timeline(syncobj);
    let surface = client.create_surface().await?;
    let sync = client.get_syncobj_surface(&surface);
    let (released, _handle) = wait_for_point(run, syncobj, 10_000)?;
    sync.set_release_point(&timeline, 10_000);
    attach_with_points(
        &client,
        &surface,
        &sync,
        &timeline,
        Points {
            acquire: 302,
            release: 303,
        },
    );
    surface.commit();
    client.sync().await;
    tassert!(!released.0.get());
    ctx.signal(syncobj, SyncobjPoint(302))?;
    wait_until(run, "commit was not applied", || {
        surface.server.buffer.is_some()
    })
    .await?;
    tassert!(!released.0.get());
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_release_without_render_ctx(
    run: &Rc<TestRun>,
    ctx: &Rc<SyncobjCtx>,
    syncobj: &Rc<Syncobj>,
    new_ctx: Option<TestrunSetupOptions>,
) -> TestResult {
    run.backend.reinstall_render_context(OPTIONS)?;
    let base = match &new_ctx {
        None => 400,
        Some(_) => 500,
    };
    let client = run.create_client()?;
    let timeline = client.import_syncobj_timeline(syncobj);
    let surface = client.create_surface().await?;
    let sync = client.get_syncobj_surface(&surface);
    attach_with_points(
        &client,
        &surface,
        &sync,
        &timeline,
        Points {
            acquire: base + 1,
            release: base + 2,
        },
    );
    surface.commit();
    ctx.signal(syncobj, SyncobjPoint(base + 1))?;
    wait_until(run, "commit was not applied", || {
        surface.server.buffer.is_some()
    })
    .await?;
    let (released, _handle) = wait_for_point(run, syncobj, base + 2)?;

    match new_ctx {
        None => run.state.set_render_ctx(None),
        Some(options) => run.backend.reinstall_render_context(options)?,
    }
    client.sync().await;
    sync.destroy();
    let buffer = client.create_single_pixel_buffer(Color::SOLID_BLACK);
    surface.attach(buffer.id);
    surface.commit();
    client.sync().await;
    for _ in 0..3 {
        ring_iteration(run).await;
    }
    tassert!(!released.0.get());
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}
