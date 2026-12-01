use crate::format::XRGB8888;
use crate::gfx_api::AcquireSync;
use crate::gfx_api::ReleaseSync;
use crate::it::test_backend::TestrunSetupOptions;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_screencast::TestJayScreencast;
use crate::it::test_ifs::test_jay_screencast::TestJayScreencastEvent as E;
use crate::it::testrun::TestRun;
use crate::tree::OutputNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::video::INVALID_MODIFIER;
use crate::video::LINEAR_MODIFIER;
use crate::video::Modifier;
use crate::wire::JayOutputId;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use std::rc::Rc;

testcase!();

const X_TILED_MODIFIER: Modifier = (1 << 56) | 1;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;
    let (width, height) = ds.output.pixel_size();

    let client = run.create_client()?;
    let jay_output = get_jay_output(&client, &ds.output);
    let win = client.create_window().await?;
    let data = win.tl.server.tl_data();
    tassert!(data.workspace[LiveTL].is_none());
    tassert_eq!(data.desired_pixel_size(LiveTL), (0, 0));
    let identifier = data.identifier.get().to_string();
    let _select = client.send_jay_compositor_get_toplevel(&identifier);
    client.sync().await;
    let jtl = match data.jay_toplevels.lock().values().next() {
        Some(jtl) => jtl.id,
        None => bail!("toplevel has no jay toplevel"),
    };

    let sc = client.create_jay_screencast_with_version(6);
    client.send_jay_screencast_set_output(sc.id, jay_output);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    check_buffers(&sc.take(), 1, LINEAR_MODIFIER, width, height, 3)?;

    client.send_jay_screencast_release_buffer(sc.id, 100);
    client.send_jay_screencast_ack_buffers(sc.id, 0);
    client.send_jay_screencast_release_buffer(sc.id, 100);
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_ok());
    client.send_jay_screencast_ack_buffers(sc.id, 1);

    client.send_jay_screencast_set_running(sc.id, true);
    client.send_jay_screencast_set_allow_all_workspaces(sc.id, true);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    tassert!(sc.take().is_empty());
    present(&run, &ds.output)?;
    client.sync().await;
    tassert_eq!(sc.take(), [E::Ready { idx: 0 }]);
    present(&run, &ds.output)?;
    client.sync().await;
    tassert_eq!(sc.take(), [E::Ready { idx: 1 }]);
    client.send_jay_screencast_release_buffer(sc.id, 0);
    client.send_jay_screencast_release_buffer(sc.id, 1);

    client.send_jay_screencast_set_use_linear_buffers(sc.id, true);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    check_buffers(&sc.take(), 2, LINEAR_MODIFIER, width, height, 3)?;

    client.send_jay_screencast_set_toplevel(sc.id, jtl);
    client.send_jay_screencast_set_use_linear_buffers(sc.id, false);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    tassert_eq!(data.jay_screencasts.len(), 1);
    tassert!(sc.take().is_empty());
    client.send_jay_screencast_ack_buffers(sc.id, 2);
    client.sync().await;
    tassert_eq!(sc.take(), [E::BuffersDone { serial: 3 }]);
    client.send_jay_screencast_ack_buffers(sc.id, 3);

    client.send_jay_screencast_set_output(sc.id, jay_output);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    check_buffers(&sc.take(), 4, LINEAR_MODIFIER, width, height, 3)?;
    client.send_jay_screencast_ack_buffers(sc.id, 4);
    client.send_jay_screencast_set_output(sc.id, JayOutputId::NONE);
    client.send_jay_screencast_set_use_linear_buffers(sc.id, true);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    tassert_eq!(sc.take(), [E::BuffersDone { serial: 5 }]);

    run.backend.replace_render_context(TestrunSetupOptions {
        xrgb8888_write_modifiers: Some(&[INVALID_MODIFIER]),
        ..Default::default()
    })?;
    let (client2, sc2) = create_screencast(&run, &ds.output, true).await?;
    tassert!(run.state.clients.get(client2.id).is_ok());
    let events = sc2.take();
    tassert_eq!(events.len(), 7);
    tassert_eq!(events.last(), Some(&E::BuffersDone { serial: 1 }));

    let failures = [
        (
            TestrunSetupOptions {
                no_xrgb8888: true,
                ..Default::default()
            },
            false,
        ),
        (
            TestrunSetupOptions {
                xrgb8888_write_modifiers: Some(&[]),
                ..Default::default()
            },
            false,
        ),
        (
            TestrunSetupOptions {
                xrgb8888_write_modifiers: Some(&[X_TILED_MODIFIER]),
                ..Default::default()
            },
            true,
        ),
        (
            TestrunSetupOptions {
                xrgb8888_write_modifiers: Some(&[X_TILED_MODIFIER]),
                ..Default::default()
            },
            false,
        ),
    ];
    for (options, linear) in failures {
        run.backend.replace_render_context(options)?;
        let (client, _) = create_screencast(&run, &ds.output, linear).await?;
        tassert!(run.state.clients.get(client.id).is_err());
    }
    let gfx = run.backend.replace_render_context(Default::default())?;
    gfx.fail_dmabuf_fb.set(true);
    let (client3, _) = create_screencast(&run, &ds.output, false).await?;
    gfx.fail_dmabuf_fb.set(false);
    tassert!(run.state.clients.get(client3.id).is_err());

    Ok(())
}

fn get_jay_output(client: &TestClient, output: &OutputNode) -> JayOutputId {
    let wl_output: WlOutputId = client.bind_global(output.global.name, WlOutput, 4);
    client.send_jay_compositor_get_output(wl_output)
}

async fn create_screencast(
    run: &Rc<TestRun>,
    output: &OutputNode,
    linear: bool,
) -> TestResult<(TestClient, Rc<TestJayScreencast>)> {
    let client = run.create_client()?;
    let jay_output = get_jay_output(&client, output);
    let sc = client.create_jay_screencast_with_version(6);
    client.send_jay_screencast_set_output(sc.id, jay_output);
    client.send_jay_screencast_set_use_linear_buffers(sc.id, linear);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    Ok((client, sc))
}

fn check_buffers(
    events: &[E],
    serial: u32,
    modifier: Modifier,
    width: i32,
    height: i32,
    num: usize,
) -> TestResult {
    tassert_eq!(events.len(), 2 * num + 1);
    for chunk in events[..2 * num].chunks(2) {
        tassert!(matches!(chunk[0], E::Plane { offset: 0, .. }));
        tassert_eq!(
            chunk[1],
            E::Buffer {
                format: XRGB8888.drm,
                modifier,
                width,
                height,
            }
        );
    }
    tassert_eq!(events[2 * num], E::BuffersDone { serial });
    Ok(())
}

fn present(run: &TestRun, output: &Rc<OutputNode>) -> TestResult {
    let Some(ctx) = run.state.render_ctx.get() else {
        bail!("No render context");
    };
    let (width, height) = output.pixel_size();
    let (fb, tex) = ctx.create_read_write_img(&run.state.dma_buf_ids, width, height, XRGB8888)?;
    let cd = run.state.color_manager.srgb_gamma22();
    run.state.present_output(
        output,
        &fb,
        cd,
        AcquireSync::Unnecessary,
        ReleaseSync::None,
        &tex,
        false,
        None,
        cd,
    )?;
    Ok(())
}
