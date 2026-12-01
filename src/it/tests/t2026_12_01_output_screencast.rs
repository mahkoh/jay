use crate::backend::ConnectorEvent;
use crate::backend::Mode;
use crate::format::XRGB8888;
use crate::gfx_api::AcquireSync;
use crate::gfx_api::ReleaseSync;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::it::test_mem::TestMem;
use crate::it::testrun::TestRun;
use crate::tree::OutputNode;
use crate::video::LINEAR_MODIFIER;
use crate::wire::JayOutputId;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use crate::wire::ext_image_copy_capture_session_v1;
use crate::wire::ext_image_copy_capture_session_v1::ExtImageCopyCaptureSessionV1EventHandler;
use crate::wire::jay_screencast;
use crate::wire::jay_screencast::JayScreencastEventHandler;
use std::cell::Cell;
use std::rc::Rc;

testcase!();

#[derive(Default)]
struct Screencast {
    ready: Cell<u32>,
    missed: Cell<u32>,
}

synthetic_event_handler!(Screencast);

impl JayScreencastEventHandler for Screencast {
    type Error = TestErrorError;

    fn plane(&self, _ev: jay_screencast::Plane, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn buffer(&self, _ev: jay_screencast::Buffer, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn buffers_done(
        &self,
        _ev: jay_screencast::BuffersDone,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn ready(&self, _ev: jay_screencast::Ready, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.ready.set(self.ready.get() + 1);
        Ok(())
    }

    fn destroyed(
        &self,
        _ev: jay_screencast::Destroyed,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn missed_frame(
        &self,
        _ev: jay_screencast::MissedFrame,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.missed.set(self.missed.get() + 1);
        Ok(())
    }

    fn config_output(
        &self,
        _ev: jay_screencast::ConfigOutput,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn config_allow_all_workspaces(
        &self,
        _ev: jay_screencast::ConfigAllowAllWorkspaces,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn config_allow_workspace(
        &self,
        _ev: jay_screencast::ConfigAllowWorkspace,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn config_use_linear_buffers(
        &self,
        _ev: jay_screencast::ConfigUseLinearBuffers,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn config_running(
        &self,
        _ev: jay_screencast::ConfigRunning,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn config_done(
        &self,
        _ev: jay_screencast::ConfigDone,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn config_size(
        &self,
        _ev: jay_screencast::ConfigSize,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }
}

#[derive(Default)]
struct Session {
    buffer_size: Cell<Option<(u32, u32)>>,
}

synthetic_event_handler!(Session);

impl ExtImageCopyCaptureSessionV1EventHandler for Session {
    type Error = TestErrorError;

    fn buffer_size(
        &self,
        ev: ext_image_copy_capture_session_v1::BufferSize,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.buffer_size.set(Some((ev.width, ev.height)));
        Ok(())
    }

    fn shm_format(
        &self,
        _ev: ext_image_copy_capture_session_v1::ShmFormat,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn dmabuf_device(
        &self,
        _ev: ext_image_copy_capture_session_v1::DmabufDevice,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn dmabuf_format(
        &self,
        _ev: ext_image_copy_capture_session_v1::DmabufFormat<'_>,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn done(
        &self,
        _ev: ext_image_copy_capture_session_v1::Done,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn stopped(
        &self,
        _ev: ext_image_copy_capture_session_v1::Stopped,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }
}

fn present(run: &TestRun, output: &Rc<OutputNode>) -> TestResult {
    let Some(ctx) = run.state.render_ctx.get() else {
        bail!("No render context");
    };
    let mode = output.global.mode.get();
    let (fb, tex) =
        ctx.create_read_write_img(&run.state.dma_buf_ids, mode.width, mode.height, XRGB8888)?;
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

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let output = &ds.output;
    let mode = output.global.mode.get();
    let (width, height) = (mode.width, mode.height);
    run.cfg.show_workspace(ds.seat.id(), "1")?;

    let client = run.create_client()?;
    let wl_output: WlOutputId = client.bind_global(output.global.name, WlOutput, 4);
    let jay_output: JayOutputId = client.send_jay_compositor_get_output(wl_output);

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
    let buffer =
        client.send_zwp_linux_buffer_params_v1_create_immed(params, width, height, XRGB8888.drm, 0);

    let sc_id = client.send_jay_compositor_create_screencast();
    let sc = Rc::new(Screencast::default());
    client.set_synthetic_event_handler(sc_id, &sc);
    client.send_jay_screencast_add_buffer(sc_id, buffer);
    client.send_jay_screencast_set_output(sc_id, jay_output);
    client.send_jay_screencast_set_allow_all_workspaces(sc_id, true);
    client.send_jay_screencast_set_running(sc_id, true);
    client.send_jay_screencast_configure(sc_id);
    client.sync().await;
    tassert_eq!(output.screencasts.len(), 1);
    run.state.idle().await;
    tassert!(
        output
            .render_data
            .borrow()
            .active_workspace
            .is_some_and(|ws| ws.captured)
    );

    present(&run, output)?;
    client.sync().await;
    tassert_eq!(sc.ready.get(), 1);
    tassert_eq!(sc.missed.get(), 0);
    present(&run, output)?;
    client.sync().await;
    tassert_eq!(sc.ready.get(), 1);
    tassert_eq!(sc.missed.get(), 1);

    let source = client.send_ext_output_image_capture_source_manager_v1_create_source(wl_output);
    let session_id = client.send_ext_image_copy_capture_manager_v1_create_session(source, 0);
    let session = Rc::new(Session::default());
    client.set_synthetic_event_handler(session_id, &session);
    client.sync().await;
    tassert_eq!(output.ext_copy_sessions.len(), 1);
    tassert_eq!(
        session.buffer_size.take(),
        Some((width as u32, height as u32))
    );

    let mut state = ds.connector.state.borrow().clone();
    state.serial = run.state.backend_connector_state_serials.next();
    state.mode = Mode {
        width: 1024,
        height: 768,
        refresh_rate_millihz: 60_000,
    };
    *ds.connector.state.borrow_mut() = state.clone();
    ds.connector.events.send_event(ConnectorEvent::State(state));
    client.sync().await;
    tassert_eq!(session.buffer_size.take(), Some((1024, 768)));

    client.send_jay_screencast_set_output(sc_id, JayOutputId::NONE);
    client.send_jay_screencast_configure(sc_id);
    client.sync().await;
    tassert_eq!(output.screencasts.len(), 0);

    Ok(())
}
