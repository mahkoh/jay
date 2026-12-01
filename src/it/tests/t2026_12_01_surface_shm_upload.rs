use crate::gfx_api::ReleaseSync;
use crate::it::test_backend::TestrunSetupOptions;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_gfx_api::TestDeferredShmUploads;
use crate::it::testrun::TestRun;
use crate::theme::Color;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

const OPTIONS: TestrunSetupOptions = TestrunSetupOptions {
    need_syncobj: false,
    render_node: None,
    supports_invalid_modifier: false,
    no_xrgb8888: false,
    xrgb8888_write_modifiers: None,
    supports_alpha_modes: false,
    slow_ram_access: true,
    defer_shm_uploads: true,
    render_sync_files: false,
};

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup2(OPTIONS).await?;
    let Some(deferred) = run.backend.gfx_ctx().and_then(|c| c.deferred_shm_uploads()) else {
        bail!("render context does not defer shm uploads");
    };
    test_uploads(&run, &deferred).await?;
    test_subsurface_uploads(&run, &deferred).await?;
    test_failed_upload(&run, &deferred).await?;
    test_gfx_ctx_change(&run).await?;
    Ok(())
}

async fn test_uploads(run: &Rc<TestRun>, deferred: &TestDeferredShmUploads) -> TestResult {
    let client = run.create_client()?;
    let surface = client.create_surface().await?;
    let buffer1 = client.create_shm_buffer(4, 4)?;
    buffer1.fill(Color::from_srgb(255, 0, 0));
    let buffer2 = client.create_shm_buffer(5, 5)?;
    buffer2.fill(Color::from_srgb(0, 255, 0));

    surface.attach(buffer1.buffer.id);
    surface.commit();
    client.sync().await;
    tassert_eq!(deferred.num_pending(), 1);
    tassert!(surface.server.buffer.is_none());
    tassert_eq!(deferred.complete(|| Ok(())), 1);
    client.sync().await;
    let Some(buffer) = surface.server.buffer.get() else {
        bail!("buffer was not applied");
    };
    tassert_eq!(buffer.release_sync.get(), ReleaseSync::None);
    tassert!(surface.server.shm_textures.front().tex.is_some());

    for damage_buffer in [true, false, true] {
        surface.attach(buffer1.buffer.id);
        if damage_buffer {
            surface.damage_buffer(0, 0, 1, 1);
        } else {
            surface.damage(0, 0, 1, 1);
        }
        surface.commit();
        client.sync().await;
        tassert_eq!(deferred.complete(|| Ok(())), 1);
        client.sync().await;
    }

    surface.attach(buffer2.buffer.id);
    surface.commit();
    client.sync().await;
    tassert_eq!(deferred.complete(|| Ok(())), 1);
    client.sync().await;
    tassert_eq!(surface.server.buffer_abs_pos[LiveTL].get().size(), (5, 5));

    surface.attach(buffer1.buffer.id);
    surface.commit();
    client.sync().await;
    surface.attach(buffer2.buffer.id);
    surface.commit();
    client.sync().await;
    tassert_eq!(deferred.num_pending(), 1);
    tassert_eq!(deferred.complete(|| Ok(())), 1);
    client.sync().await;
    tassert_eq!(deferred.complete(|| Ok(())), 1);
    client.sync().await;
    tassert_eq!(surface.server.buffer_abs_pos[LiveTL].get().size(), (5, 5));
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_subsurface_uploads(
    run: &Rc<TestRun>,
    deferred: &TestDeferredShmUploads,
) -> TestResult {
    let client = run.create_client()?;
    let parent = client.create_surface().await?;
    let child1 = client.create_surface().await?;
    client.get_subsurface(child1.id, parent.id);
    let child2 = client.create_surface().await?;
    client.get_subsurface(child2.id, parent.id);
    let child3 = client.create_surface().await?;
    client.get_subsurface(child3.id, parent.id);
    let child4 = client.create_surface().await?;
    let child4_ss = client.get_subsurface(child4.id, parent.id);
    child4_ss.set_position(3, 3);

    let buffer1 = client.create_shm_buffer(4, 4)?;
    let buffer2 = client.create_shm_buffer(4, 4)?;
    let spb = client.create_single_pixel_buffer(Color::from_srgb(0, 0, 255));

    child1.attach(buffer1.buffer.id);
    child1.commit();
    child2.attach(spb.id);
    child2.commit();
    child3.damage(0, 0, 1, 1);
    child3.commit();
    parent.attach(buffer2.buffer.id);
    parent.commit();
    client.sync().await;
    tassert_eq!(deferred.num_pending(), 2);
    tassert!(parent.server.buffer.is_none());
    tassert!(child1.server.buffer.is_none());

    tassert_eq!(deferred.complete(|| Ok(())), 2);
    client.sync().await;
    tassert!(parent.server.buffer.is_some());
    tassert!(child1.server.buffer.is_some());
    tassert!(child2.server.buffer.is_some());
    tassert!(child3.server.buffer.is_none());
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

async fn test_failed_upload(run: &Rc<TestRun>, deferred: &TestDeferredShmUploads) -> TestResult {
    let client = run.create_client()?;
    let surface = client.create_surface().await?;
    let buffer = client.create_shm_buffer(4, 4)?;
    surface.attach(buffer.buffer.id);
    surface.commit();
    client.sync().await;
    tassert_eq!(deferred.num_pending(), 1);
    deferred.fail();
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_err());
    tassert_eq!(deferred.num_pending(), 0);
    Ok(())
}

async fn test_gfx_ctx_change(run: &Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    let surface = client.create_surface().await?;
    let buffer = client.create_shm_buffer(4, 4)?;
    surface.attach(buffer.buffer.id);
    surface.commit();
    client.sync().await;
    let Some(deferred) = run.backend.gfx_ctx().and_then(|c| c.deferred_shm_uploads()) else {
        bail!("render context does not defer shm uploads");
    };
    deferred.complete(|| Ok(()));
    client.sync().await;
    tassert!(surface.server.shm_textures.front().tex.is_some());

    run.backend.reinstall_render_context(TestrunSetupOptions {
        defer_shm_uploads: false,
        ..OPTIONS
    })?;
    client.sync().await;
    tassert!(surface.server.buffer.is_some());
    tassert!(surface.server.shm_textures.front().tex.is_some());

    run.backend.reinstall_render_context(Default::default())?;
    client.sync().await;
    tassert!(surface.server.buffer.is_some());
    tassert!(surface.server.shm_textures.front().tex.is_none());
    tassert_eq!(
        surface.server.buffer.get().map(|b| b.release_sync.get()),
        Some(ReleaseSync::Keepalive),
    );
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}
