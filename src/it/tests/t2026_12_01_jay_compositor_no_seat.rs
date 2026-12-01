use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_screenshot::TestJayScreenshot;
use crate::it::testrun::TestRun;
use crate::wire::JayToplevelId;
use crate::wire::WlSeatId;
use crate::wire::jay_open_control_center_request;
use crate::wire::jay_open_control_center_request::JayOpenControlCenterRequestEventHandler;
use std::cell::RefCell;
use std::rc::Rc;

testcase!();

#[derive(Default)]
struct OpenControlCenterRequest {
    failed: RefCell<Option<String>>,
}

synthetic_event_handler!(OpenControlCenterRequest);

impl JayOpenControlCenterRequestEventHandler for OpenControlCenterRequest {
    type Error = TestErrorError;

    fn failed(
        &self,
        ev: jay_open_control_center_request::Failed<'_>,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        *self.failed.borrow_mut() = Some(ev.msg.to_string());
        Ok(())
    }
}

/// Test jay_compositor requests that depend on a seat or a render context when
/// neither exists.
async fn test(run: Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    client.sync().await;
    tassert!(run.state.seat_queue.is_empty());
    tassert!(run.state.render_ctx.get().is_none());

    let toplevel_client = run.create_client()?;
    let select_toplevel = toplevel_client.select_toplevel(WlSeatId::NONE);
    toplevel_client.sync().await;
    tassert_eq!(select_toplevel.done.get(), Some(JayToplevelId::NONE));

    let select_workspace = client.select_workspace(WlSeatId::NONE);
    client.sync().await;
    tassert!(select_workspace.cancelled.get());
    tassert_eq!(select_workspace.selected.get(), None);
    tassert!(client.objects.get_obj(select_workspace.id.into()).is_err());

    let occ_id = client.send_jay_compositor_open_control_center();
    let occ = Rc::new(OpenControlCenterRequest::default());
    client.set_synthetic_event_handler(occ_id, &occ);
    client.sync().await;
    tassert_eq!(
        occ.failed.take().as_deref(),
        Some("Could not get the egg context: There is no render context"),
    );

    let ss_id = client.send_jay_compositor_take_screenshot2(false);
    let ss = Rc::new(TestJayScreenshot {
        state: run.state.clone(),
        result: Default::default(),
    });
    client.set_synthetic_event_handler(ss_id, &ss);
    client.sync().await;
    match ss.result.take() {
        Some(Err(msg)) => tassert_eq!(msg, "There is no render context"),
        Some(Ok(_)) => bail!("Compositor took a screenshot without a render context"),
        None => bail!("Compositor did not respond to the screenshot request"),
    }

    tassert!(run.state.clients.get(client.id).is_ok());

    Ok(())
}
