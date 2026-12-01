use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let state = &run.state;

    let client = run.create_client()?;
    client.send_jay_compositor_get_render_ctx();
    let wl_output: WlOutputId = client.bind_global(ds.output.global.name, WlOutput, 4);
    let jay_output = client.send_jay_compositor_get_output(wl_output);
    let sc = client.send_jay_compositor_create_screencast();
    client.send_jay_screencast_set_output(sc, jay_output);
    client.send_jay_screencast_configure(sc);
    let source = client.create_output_image_capture_source(wl_output);
    let session = client.create_image_copy_capture_session(source);
    client.sync().await;
    tassert_eq!(state.render_ctx_watchers.len(), 1);
    tassert_eq!(ds.output.screencasts.len(), 1);
    tassert!(session.done.get());
    tassert!(!session.stopped.get());

    let ctx = state.render_ctx.get();
    tassert!(ctx.is_some());
    let version = state.render_ctx_version.get();

    state.set_render_ctx(None);
    client.sync().await;
    tassert!(state.render_ctx.is_none());
    tassert!(state.cursors.is_none());
    tassert!(!state.explicit_sync_supported.get());
    tassert_eq!(ds.output.screencasts.len(), 0);
    tassert!(session.stopped.get());
    run.cfg.set_color_management_enabled(true)?;
    tassert!(!state.color_management_available());
    run.cfg.set_color_management_enabled(false)?;

    state.set_render_ctx(ctx);
    client.sync().await;
    tassert!(state.render_ctx.is_some());
    tassert_eq!(state.render_ctx_version.get(), version + 2);
    tassert_eq!(state.render_ctx_watchers.len(), 1);

    Ok(())
}
