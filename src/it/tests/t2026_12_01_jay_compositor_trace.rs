use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::wire::JayClientTraceId;
use crate::wire::jay_client_trace;
use crate::wire::jay_client_trace::JayClientTraceEventHandler;
use crate::wire::jay_global_tracer;
use crate::wire::jay_global_tracer::JayGlobalTracerEventHandler;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

testcase!();

#[derive(Default)]
struct ClientTrace {
    failed: RefCell<Option<String>>,
    info: Cell<bool>,
    storage: Cell<bool>,
}

synthetic_event_handler!(ClientTrace);

impl JayClientTraceEventHandler for ClientTrace {
    type Error = TestErrorError;

    fn failed(&self, ev: jay_client_trace::Failed<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.failed.borrow_mut() = Some(ev.msg.to_string());
        Ok(())
    }

    fn info(&self, _ev: jay_client_trace::Info, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.info.set(true);
        Ok(())
    }

    fn storage(&self, _ev: jay_client_trace::Storage, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.storage.set(true);
        Ok(())
    }

    fn disconnected(
        &self,
        _ev: jay_client_trace::Disconnected,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }
}

#[derive(Default)]
struct GlobalTracer {
    traces: RefCell<Vec<JayClientTraceId>>,
}

synthetic_event_handler!(GlobalTracer);

impl JayGlobalTracerEventHandler for GlobalTracer {
    type Error = TestErrorError;

    fn stopped(&self, _ev: jay_global_tracer::Stopped, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn client_trace(
        &self,
        ev: jay_global_tracer::ClientTrace,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.traces.borrow_mut().push(ev.id);
        Ok(())
    }
}

fn trace_client(client: &TestClient, target: u64) -> (JayClientTraceId, Rc<ClientTrace>) {
    let id = client.send_jay_compositor_trace_client(target);
    let trace = Rc::new(ClientTrace::default());
    client.set_synthetic_event_handler(id, &trace);
    (id, trace)
}

/// Test tracing clients and killing matched clients via jay_compositor.
async fn test(run: Rc<TestRun>) -> TestResult {
    let alive = |client: &TestClient| run.state.clients.get(client.id).is_ok();
    let client = run.create_client()?;
    let target = run.create_client()?;
    let xwayland = run.create_xwayland_client()?;
    client.sync().await;

    let (_, missing) = trace_client(&client, u64::MAX);
    client.sync().await;
    tassert_eq!(
        missing.failed.take().as_deref(),
        Some("Client does not exist")
    );
    tassert!(!missing.info.get());
    tassert!(!missing.storage.get());

    let (trace_id, trace) = trace_client(&client, target.id.raw());
    client.sync().await;
    tassert_eq!(trace.failed.take(), None);
    tassert!(trace.info.get());
    tassert!(trace.storage.get());
    tassert_eq!(target.tracers.num.get(), 1);
    client.send_jay_client_trace_destroy(trace_id);
    client.sync().await;
    tassert_eq!(target.tracers.num.get(), 0);

    let (_, cmb) = client.send_jay_compositor_create_client_match_builder();
    client.send_jay_client_match_builder_is_xwayland(cmb);
    let is_xwayland = client.send_jay_client_match_builder_get(cmb);
    let tracer_id = client.send_jay_compositor_trace_clients(is_xwayland);
    let tracer = Rc::new(GlobalTracer::default());
    client.set_synthetic_event_handler(tracer_id, &tracer);
    client.sync().await;
    let traces = tracer.traces.take();
    tassert_eq!(traces.len(), 1);
    match client.objects.get_obj(traces[0].into()) {
        Ok(obj) => tassert_eq!(obj.interface().name(), "jay_client_trace"),
        Err(e) => bail!("Client trace does not exist: {}", e),
    }
    tassert_eq!(xwayland.tracers.num.get(), 1);
    tassert_eq!(target.tracers.num.get(), 0);
    tassert_eq!(client.tracers.num.get(), 0);

    client.send_jay_compositor_kill_matched_clients(is_xwayland);
    client.sync().await;
    tassert!(!alive(&xwayland));
    tassert!(alive(&target));
    tassert!(alive(&client));

    Ok(())
}
