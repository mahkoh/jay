use crate::format::XRGB8888;
use crate::gfx_api::AcquireSync;
use crate::gfx_api::FdSync;
use crate::gfx_api::GfxTexture;
use crate::gfx_api::LazyTexture;
use crate::gfx_api::ReleaseSync;
use crate::gfx_api::TextureUse;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_screencast::TestJayScreencastEvent as E;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::test_utils::test_workspace_node_ext::TestWorkspaceNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::OutputNode;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::JayOutputId;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use std::error::Error;
use std::io;
use std::rc::Rc;

testcase!();

#[derive(Debug)]
struct FailingLazyTexture;

impl LazyTexture for FailingLazyTexture {
    fn record_use(&self, _ty: TextureUse) {}

    fn perform_lazy_work(&self, _sync: &mut Vec<FdSync>) -> Result<(), Box<dyn Error + Send>> {
        Err(Box::new(io::Error::other("lazy work failed")))
    }

    fn has_lazy_work(&self) -> bool {
        true
    }
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;
    let ws1 = ds.output.workspace2()?;
    let (width, height) = ds.output.pixel_size();

    let client = run.create_client()?;
    let jay_output = get_jay_output(&client, &ds.output);
    let _watcher = client.watch_workspaces();
    client.sync().await;
    let jw1 = ws1.first_jay_workspace()?;

    let buffer = client.create_dmabuf_buffer(width, height)?;
    let sc = client.create_jay_screencast();
    client.send_jay_screencast_add_buffer(sc.id, buffer.id);
    client.send_jay_screencast_set_output(sc.id, jay_output);
    client.send_jay_screencast_allow_workspace(sc.id, jw1);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    tassert_eq!(sc.take().last(), Some(&E::ConfigDone { serial: 1 }));

    present(&run, &ds.output)?;
    client.sync().await;
    tassert!(sc.take().is_empty());

    client.send_jay_screencast_set_running(sc.id, true);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    present(&run, &ds.output)?;
    client.sync().await;
    tassert_eq!(sc.take(), [E::Ready { idx: 0 }]);
    present(&run, &ds.output)?;
    client.sync().await;
    tassert_eq!(sc.take(), [E::MissedFrame]);
    client.send_jay_screencast_release_buffer(sc.id, 0);
    client.sync().await;
    present(&run, &ds.output)?;
    client.sync().await;
    tassert_eq!(sc.take(), [E::Ready { idx: 0 }]);
    client.send_jay_screencast_release_buffer(sc.id, 0);

    client.send_jay_screencast_touch_allowed_workspaces(sc.id);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    tassert!(!ws1.has_capture.get());
    present(&run, &ds.output)?;
    client.sync().await;
    tassert!(sc.take().is_empty());

    client.send_jay_screencast_set_allow_all_workspaces(sc.id, true);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    tassert!(ws1.has_capture.get());
    tassert!(sc.take().is_empty());
    present(&run, &ds.output)?;
    client.sync().await;
    tassert_eq!(sc.take(), [E::Ready { idx: 0 }]);
    client.send_jay_screencast_release_buffer(sc.id, 0);
    client.sync().await;

    let Some(ctx) = run.state.render_ctx.get() else {
        bail!("No render context");
    };
    let (_, tex) = ctx.create_read_write_img(&run.state.dma_buf_ids, width, height, XRGB8888)?;
    let lazy: Rc<dyn LazyTexture> = Rc::new(FailingLazyTexture);
    perform_screencopies(&run, &ds.output, &tex, Some(&lazy));
    client.sync().await;
    tassert_eq!(sc.take(), [E::MissedFrame]);
    perform_screencopies(&run, &ds.output, &tex, None);
    client.sync().await;
    tassert_eq!(sc.take(), [E::Ready { idx: 0 }]);
    client.send_jay_screencast_release_buffer(sc.id, 0);

    client.send_jay_screencast_clear_buffers(sc.id);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    present(&run, &ds.output)?;
    client.sync().await;
    tassert_eq!(sc.take(), [E::MissedFrame]);

    client.lookup(sc.id)?.update_latch_listener();

    let second = run.create_second_output().await?;
    tassert!(second.node_state[LiveTL].workspace.is_none());
    let (width2, height2) = second.pixel_size();
    let jay_output2 = get_jay_output(&client, &second);
    let buffer2 = client.create_dmabuf_buffer(width2, height2)?;
    let sc2 = client.create_jay_screencast();
    client.send_jay_screencast_add_buffer(sc2.id, buffer2.id);
    client.send_jay_screencast_set_output(sc2.id, jay_output2);
    client.send_jay_screencast_set_running(sc2.id, true);
    client.send_jay_screencast_configure(sc2.id);
    client.sync().await;
    tassert_eq!(sc2.take().last(), Some(&E::ConfigDone { serial: 1 }));
    present(&run, &second)?;
    client.sync().await;
    tassert!(sc2.take().is_empty());
    client.send_jay_screencast_set_allow_all_workspaces(sc2.id, true);
    client.send_jay_screencast_configure(sc2.id);
    client.sync().await;
    present(&run, &second)?;
    client.sync().await;
    tassert_eq!(sc2.take(), [E::Ready { idx: 0 }]);
    tassert!(sc.take().is_empty());

    Ok(())
}

fn get_jay_output(client: &TestClient, output: &OutputNode) -> JayOutputId {
    let wl_output: WlOutputId = client.bind_global(output.global.name, WlOutput, 4);
    client.send_jay_compositor_get_output(wl_output)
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

fn perform_screencopies(
    run: &TestRun,
    output: &OutputNode,
    tex: &Rc<dyn GfxTexture>,
    lazy: Option<&Rc<dyn LazyTexture>>,
) {
    output.perform_screencopies(
        tex,
        run.state.color_manager.srgb_gamma22(),
        None,
        lazy,
        &AcquireSync::Unnecessary,
        ReleaseSync::None,
        false,
        0,
        0,
        None,
    );
}
