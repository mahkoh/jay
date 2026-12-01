use crate::backend::BackendConnectorState;
use crate::backend::Connector;
use crate::backend::Mode;
use crate::backend::transaction::ConnectorTransaction;
use crate::client::Client;
use crate::format::XRGB8888;
use crate::gfx_api::AcquireSync;
use crate::gfx_api::GfxFramebuffer;
use crate::gfx_api::GfxTexture;
use crate::gfx_api::ReleaseSync;
use crate::it::test_backend::TestrunSetupOptions;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::it::test_gfx_api::TestGfxCtx;
use crate::it::test_ifs::test_shm_buffer::TestShmBuffer;
use crate::it::test_mem::TestMem;
use crate::it::testrun::TestRun;
use crate::tree::OutputNode;
use crate::tree::TreeTimeline::LiveTL;
use crate::udmabuf::Udmabuf;
use crate::video::LINEAR_MODIFIER;
use crate::wire::WlBufferId;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use crate::wire::zwlr_screencopy_frame_v1::*;
use std::cell::Cell;
use std::rc::Rc;

testcase!();

#[derive(Default)]
struct Frame {
    ready: Cell<bool>,
    failed: Cell<bool>,
}

synthetic_event_handler!(Frame);

impl ZwlrScreencopyFrameV1EventHandler for Frame {
    type Error = TestErrorError;

    fn buffer(&self, _ev: Buffer, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn flags(&self, _ev: Flags, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn ready(&self, _ev: Ready, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.ready.set(true);
        Ok(())
    }

    fn failed(&self, _ev: Failed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.failed.set(true);
        Ok(())
    }

    fn damage(&self, _ev: Damage, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn linux_dmabuf(&self, _ev: LinuxDmabuf, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn buffer_done(&self, _ev: BufferDone, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }
}

fn capture(client: &Rc<Client>, output: WlOutputId, buffer: WlBufferId) -> Rc<Frame> {
    let id = client.send_zwlr_screencopy_manager_v1_capture_output(0, output);
    let frame = Rc::new(Frame::default());
    client.set_synthetic_event_handler(id, &frame);
    client.send_zwlr_screencopy_frame_v1_copy(id, buffer);
    frame
}

fn create_shm_buffer(
    client: &TestClient,
    width: i32,
    height: i32,
) -> TestResult<Rc<TestShmBuffer>> {
    let pool = client.create_shm_pool((width * height * 4) as usize)?;
    pool.create_buffer(0, width, height, width * 4, XRGB8888)
}

struct PresentTarget {
    fb: Rc<dyn GfxFramebuffer>,
    tex: Rc<dyn GfxTexture>,
}

fn create_present_target(run: &TestRun, output: &OutputNode) -> TestResult<PresentTarget> {
    let Some(ctx) = run.state.render_ctx.get() else {
        bail!("No render context");
    };
    let mode = output.global.mode.get();
    let (fb, tex) =
        ctx.create_read_write_img(&run.state.dma_buf_ids, mode.width, mode.height, XRGB8888)?;
    Ok(PresentTarget { fb, tex })
}

fn present(run: &TestRun, output: &Rc<OutputNode>, target: &PresentTarget) -> TestResult {
    let cd = run.state.color_manager.srgb_gamma22();
    run.state.present_output(
        output,
        &target.fb,
        cd,
        AcquireSync::Unnecessary,
        ReleaseSync::None,
        &target.tex,
        false,
        None,
        cd,
    )?;
    Ok(())
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let output = &ds.output;
    let mode = output.global.mode.get();
    let (width, height) = (mode.width, mode.height);

    run.cfg.show_workspace(ds.seat.id(), "1")?;
    let client = run.create_client()?;
    let window = client.create_window().await?;
    window.map().await?;
    run.cfg.show_workspace(ds.seat.id(), "2")?;
    run.state.idle().await;
    {
        let rd = output.render_data.borrow();
        tassert_eq!(rd.inactive_workspaces.len(), 1);
        tassert!(rd.captured_inactive_workspaces.is_empty());
    }

    let wl_output: WlOutputId = client.bind_global(output.global.name, WlOutput, 4);
    let shm = create_shm_buffer(&client, width, height)?;
    let frame = capture(&client, wl_output, shm.buffer.id);
    client.sync().await;
    run.state.idle().await;
    {
        let rd = output.render_data.borrow();
        tassert!(rd.inactive_workspaces.is_empty());
        tassert_eq!(rd.captured_inactive_workspaces.len(), 1);
        tassert!(rd.active_workspace.is_some_and(|ws| ws.captured));
    }
    let target = create_present_target(&run, output)?;
    present(&run, output, &target)?;
    client.sync().await;
    tassert!(frame.ready.get());
    tassert!(!frame.failed.get());
    run.state.idle().await;
    tassert_eq!(output.render_data.borrow().inactive_workspaces.len(), 1);

    run.cfg.set_workspace_capture("2", false)?;
    let frame = capture(&client, wl_output, shm.buffer.id);
    client.sync().await;
    present(&run, output, &target)?;
    client.sync().await;
    tassert!(!frame.ready.get());
    tassert!(!frame.failed.get());
    run.cfg.set_workspace_capture("2", true)?;
    present(&run, output, &target)?;
    client.sync().await;
    tassert!(frame.ready.get());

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
    let dmabuf_buffer =
        client.send_zwp_linux_buffer_params_v1_create_immed(params, width, height, XRGB8888.drm, 0);
    let frame = capture(&client, wl_output, dmabuf_buffer);
    client.sync().await;
    present(&run, output, &target)?;
    client.sync().await;
    tassert!(frame.ready.get());
    tassert!(!frame.failed.get());

    let surface = client.create_surface().await?;
    surface.attach(dmabuf_buffer);
    surface.commit();
    client.sync().await;
    let frame = capture(&client, wl_output, dmabuf_buffer);
    client.sync().await;
    let ctx = TestGfxCtx::new(
        &Rc::new(Udmabuf::new()?),
        None,
        &TestrunSetupOptions::default(),
    )?;
    run.state.set_render_ctx(Some(ctx));
    run.state.idle().await;
    let target = create_present_target(&run, output)?;
    present(&run, output, &target)?;
    client.sync().await;
    tassert!(frame.failed.get());
    tassert!(!frame.ready.get());

    let frame = capture(&client, wl_output, shm.buffer.id);
    client.sync().await;
    let ctx = run.state.render_ctx.get();
    run.state.set_render_ctx(None);
    present(&run, output, &target)?;
    client.sync().await;
    tassert!(frame.failed.get());
    tassert!(!frame.ready.get());
    run.state.set_render_ctx(ctx);
    run.state.idle().await;

    let vo = run
        .state
        .virtual_outputs
        .get_or_create(&run.state, "no-workspace");
    let mut ct = ConnectorTransaction::new(&run.state);
    ct.add(
        &(vo.clone() as _),
        BackendConnectorState {
            serial: run.state.backend_connector_state_serials.next(),
            enabled: true,
            active: true,
            mode: Mode {
                width,
                height,
                refresh_rate_millihz: 0,
            },
            non_desktop_override: None,
            vrr: true,
            tearing: false,
            format: XRGB8888,
            color_space: Default::default(),
            eotf: Default::default(),
            gamma_lut: Default::default(),
        },
    )?;
    ct.prepare()?.apply()?.commit();
    run.sync().await;
    let Some(vo_node) = run.state.root.outputs.get(&vo.id()) else {
        bail!("Virtual output has no output node");
    };
    tassert!(vo_node.node_state[LiveTL].workspace.is_none());
    let vo_output: WlOutputId = client.bind_global(vo_node.global.name, WlOutput, 4);
    let frame = capture(&client, vo_output, shm.buffer.id);
    client.sync().await;
    let target = create_present_target(&run, &vo_node)?;
    present(&run, &vo_node, &target)?;
    client.sync().await;
    tassert!(frame.ready.get());
    tassert!(!frame.failed.get());

    Ok(())
}
