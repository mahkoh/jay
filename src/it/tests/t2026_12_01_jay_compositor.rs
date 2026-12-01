use crate::backend::ConnectorEvent;
use crate::compositor::LogLevel;
use crate::env::XDG_RUNTIME_DIR;
use crate::ifs::jay_compositor::Cap;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_compositor::TestJayCompositorSeat;
use crate::it::test_ifs::test_screenshot::TestJayScreenshot;
use crate::it::testrun::TestRun;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::JayAcceptorRequestId;
use crate::wire::JayOutputId;
use crate::wire::JayScreenshotId;
use crate::wire::JayToplevelId;
use crate::wire::ObjectId;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use crate::wire::jay_acceptor_request;
use crate::wire::jay_acceptor_request::JayAcceptorRequestEventHandler;
use crate::wire::jay_log_file;
use crate::wire::jay_log_file::JayLogFileEventHandler;
use crate::wire::jay_output;
use crate::wire::jay_output::JayOutputEventHandler;
use linearize::Linearize;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

testcase!();

#[derive(Default)]
struct LogFile {
    path: RefCell<Option<Vec<u8>>>,
}

synthetic_event_handler!(LogFile);

impl JayLogFileEventHandler for LogFile {
    type Error = TestErrorError;

    fn path(&self, ev: jay_log_file::Path<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.path.borrow_mut() = Some(ev.path.to_vec());
        Ok(())
    }
}

#[derive(Default)]
struct JayOutput {
    linear_id: Cell<Option<u32>>,
    destroyed: Cell<bool>,
}

synthetic_event_handler!(JayOutput);

impl JayOutputEventHandler for JayOutput {
    type Error = TestErrorError;

    fn linear_id(&self, ev: jay_output::LinearId, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.linear_id.set(Some(ev.linear_id));
        Ok(())
    }

    fn unused(&self, _ev: jay_output::Unused, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn destroyed(&self, _ev: jay_output::Destroyed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.destroyed.set(true);
        Ok(())
    }
}

#[derive(Default)]
struct AcceptorRequest {
    done: RefCell<Option<String>>,
    failed: RefCell<Option<String>>,
}

synthetic_event_handler!(AcceptorRequest);

impl JayAcceptorRequestEventHandler for AcceptorRequest {
    type Error = TestErrorError;

    fn done(&self, ev: jay_acceptor_request::Done<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.done.borrow_mut() = Some(ev.name.to_string());
        Ok(())
    }

    fn failed(
        &self,
        ev: jay_acceptor_request::Failed<'_>,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        *self.failed.borrow_mut() = Some(ev.msg.to_string());
        Ok(())
    }
}

fn interface(client: &TestClient, id: impl Into<ObjectId>) -> TestResult<&'static str> {
    match client.objects.get_obj(id.into()) {
        Ok(obj) => Ok(obj.interface().name()),
        Err(e) => bail!("Object does not exist: {}", e),
    }
}

fn screenshot(client: &TestClient, id: JayScreenshotId) -> Rc<TestJayScreenshot> {
    let js = Rc::new(TestJayScreenshot {
        state: client.state.clone(),
        result: Default::default(),
    });
    client.set_synthetic_event_handler(id, &js);
    js
}

/// Test the requests of jay_compositor.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let client = run.create_client()?;
    let alive = |client: &TestClient| run.state.clients.get(client.id).is_ok();
    let jc = client.jay_compositor();

    let bound = client.bind_jay_compositor(47);
    client.sync().await;
    tassert_eq!(
        bound.capabilities.borrow().clone(),
        Some(vec![Cap::NONE, Cap::WINDOW_CAPTURE, Cap::SELECT_WORKSPACE]),
    );
    tassert_eq!(interface(&client, bound.id)?, "jay_compositor");
    bound.destroy();
    client.sync().await;
    tassert!(client.objects.get_obj(bound.id.into()).is_err());

    let old = client.bind_jay_compositor(44);
    let old_ss = old.take_screenshot();
    client.sync().await;
    match old_ss.result.take() {
        Some(Err(msg)) => tassert_eq!(msg, "This client version is no longer supported"),
        Some(Ok(_)) => bail!("Old jay_compositor version took a screenshot"),
        None => bail!("Old jay_compositor version did not respond"),
    }

    let extents = run.state.root.node_state[LiveTL].extents.get();
    let ss1 = screenshot(&client, client.send_jay_compositor_take_screenshot());
    let ss3 = screenshot(
        &client,
        client.send_jay_compositor_take_screenshot3(true, false),
    );
    let ss3_hdr = screenshot(
        &client,
        client.send_jay_compositor_take_screenshot3(false, true),
    );
    client.sync().await;
    for ss in [&ss1, &ss3] {
        match ss.result.take() {
            Some(Ok(buf)) => {
                tassert_eq!((buf.width, buf.height), (extents.width(), extents.height()))
            }
            Some(Err(e)) => bail!("Could not take a screenshot: {}", e),
            None => bail!("Compositor did not send a screenshot"),
        }
    }
    match ss3_hdr.result.take() {
        Some(Err(msg)) => tassert_eq!(msg, "Renderer does not support color management"),
        Some(Ok(_)) => bail!("Test renderer took an HDR10 screenshot"),
        None => bail!("Compositor did not respond to the HDR10 screenshot"),
    }

    let log_file_id = client.send_jay_compositor_get_log_file();
    let log_file = Rc::new(LogFile::default());
    client.set_synthetic_event_handler(log_file_id, &log_file);
    client.sync().await;
    let expected_path = match &run.state.logger {
        Some(logger) => logger.path().to_vec(),
        None => vec![],
    };
    tassert_eq!(log_file.path.borrow().clone(), Some(expected_path));
    tassert_eq!(interface(&client, log_file_id)?, "jay_log_file");

    client.send_jay_compositor_set_log_level(LogLevel::Info.linearize() as u32);
    client.sync().await;
    tassert!(alive(&client));

    client.send_jay_compositor_get_client_id();
    client.send_jay_compositor_get_pid();
    client.send_jay_compositor_get_seats();
    client.send_jay_compositor_get_exe();
    client.sync().await;
    tassert_eq!(jc.client_id.get(), Some(client.id.raw()));
    tassert_eq!(jc.pid.get(), Some(run.state.pid));
    let expected_seats: Vec<_> = run
        .state
        .globals
        .seats
        .lock()
        .values()
        .map(|seat| TestJayCompositorSeat {
            id: seat.id().raw(),
            name: seat.seat_name().to_string(),
        })
        .collect();
    tassert_eq!(jc.seats.borrow().clone(), expected_seats);
    tassert!(
        jc.seats
            .borrow()
            .iter()
            .any(|s| s.id == ds.seat.id().raw() && s.name == "default")
    );
    let Some(exe) = jc.exe.take() else {
        bail!("Compositor did not send its executable");
    };
    let exe_stat = uapi::fstat(exe.raw())?;
    let self_exe_stat = uapi::stat("/proc/self/exe")?;
    tassert_eq!(
        (exe_stat.st_dev, exe_stat.st_ino),
        (self_exe_stat.st_dev, self_exe_stat.st_ino),
    );

    let seat_events = client.send_jay_compositor_seat_events();
    let idle = client.send_jay_compositor_get_idle();
    let randr = client.send_jay_compositor_get_randr();
    let input = client.send_jay_compositor_get_input();
    let ei_session_builder = client.send_jay_compositor_create_ei_session();
    let xwayland = client.send_jay_compositor_get_xwayland();
    let color_management = client.send_jay_compositor_get_color_management();
    let reexec = client.send_jay_compositor_reexec();
    let client_query = client.send_jay_compositor_create_client_query();
    let keymap_builder = client.send_jay_compositor_create_keymap_builder();
    let debugfs = client.send_jay_compositor_get_debugfs();
    let (client_gmb, cmb) = client.send_jay_compositor_create_client_match_builder();
    let (window_gmb, wmb) = client.send_jay_compositor_create_window_match_builder();
    let surface = client.create_surface().await?;
    let sync_file_surface = client.send_jay_compositor_get_sync_file_surface(surface.id);
    client.sync().await;
    tassert!(alive(&client));
    tassert_eq!(interface(&client, seat_events)?, "jay_seat_events");
    tassert!(
        run.state
            .testers
            .borrow()
            .contains_key(&(client.id, seat_events))
    );
    tassert_eq!(interface(&client, idle)?, "jay_idle");
    tassert_eq!(interface(&client, randr)?, "jay_randr");
    tassert_eq!(interface(&client, input)?, "jay_input");
    tassert_eq!(
        interface(&client, ei_session_builder)?,
        "jay_ei_session_builder"
    );
    tassert_eq!(interface(&client, xwayland)?, "jay_xwayland");
    tassert_eq!(
        interface(&client, color_management)?,
        "jay_color_management"
    );
    tassert_eq!(interface(&client, reexec)?, "jay_reexec");
    tassert_eq!(interface(&client, client_query)?, "jay_client_query");
    tassert_eq!(interface(&client, keymap_builder)?, "jay_keymap_builder");
    tassert_eq!(interface(&client, debugfs)?, "jay_debugfs");
    tassert_eq!(interface(&client, client_gmb)?, "jay_generic_match_builder");
    tassert_eq!(interface(&client, cmb)?, "jay_client_match_builder");
    tassert_eq!(interface(&client, window_gmb)?, "jay_generic_match_builder");
    tassert_eq!(interface(&client, wmb)?, "jay_window_match_builder");
    tassert_eq!(
        interface(&client, sync_file_surface)?,
        "jay_sync_file_surface"
    );

    let invalid = client.get_toplevel("not a toplevel id");
    client.sync().await;
    tassert_eq!(invalid.done.get(), Some(JayToplevelId::NONE));
    tassert!(client.objects.get_obj(invalid.id.into()).is_err());

    let victim = run.create_client()?;
    client.sync().await;
    tassert!(alive(&victim));
    client.send_jay_compositor_kill_client(victim.id.raw());
    client.send_jay_compositor_kill_client(u64::MAX);
    client.sync().await;
    tassert!(!alive(&victim));
    tassert!(alive(&client));

    let acceptor_id: JayAcceptorRequestId =
        client.send_jay_compositor_get_tagged_acceptor("jay-compositor-test");
    let acceptor = Rc::new(AcceptorRequest::default());
    client.set_synthetic_event_handler(acceptor_id, &acceptor);
    client.sync().await;
    if XDG_RUNTIME_DIR.is_some() {
        let Some(name) = acceptor.done.take() else {
            bail!(
                "Tagged acceptor was not created: {:?}",
                acceptor.failed.take()
            );
        };
        tassert!(name.starts_with("wayland-"));
    } else {
        tassert_eq!(
            acceptor.failed.take().as_deref(),
            Some("XDG_RUNTIME_DIR is not set")
        );
    }
    run.state.tagged_acceptors.clear();

    let wl_output: WlOutputId = client.bind_global(ds.output.global.name, WlOutput, 4);
    let live_id: JayOutputId = client.send_jay_compositor_get_output(wl_output);
    let live = Rc::new(JayOutput::default());
    client.set_synthetic_event_handler(live_id, &live);
    client.sync().await;
    tassert_eq!(live.linear_id.get(), Some(ds.output.id.raw()));
    tassert!(!live.destroyed.get());

    ds.connector.events.send_event(ConnectorEvent::Disconnected);
    client.sync().await;
    tassert!(live.destroyed.get());
    let dead_id: JayOutputId = client.send_jay_compositor_get_output(wl_output);
    let dead = Rc::new(JayOutput::default());
    client.set_synthetic_event_handler(dead_id, &dead);
    client.sync().await;
    tassert!(dead.destroyed.get());
    tassert_eq!(dead.linear_id.get(), None);
    tassert!(alive(&client));

    let invalid_level = run.create_client()?;
    invalid_level.send_jay_compositor_set_log_level(LogLevel::LENGTH as u32);
    invalid_level.sync().await;
    tassert!(!alive(&invalid_level));

    Ok(())
}
