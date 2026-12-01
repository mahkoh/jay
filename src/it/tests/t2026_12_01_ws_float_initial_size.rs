use crate::backend::ConnectorEvent;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::calculate_float_position;
use std::rc::Rc;

testcase!();

/// Test that a float created while its workspace is on the dummy output is centered on
/// the output the workspace moves to.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;
    let dummy = run.state.dummy_output.get().unwrap();

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let ws = ds.output.workspace2()?;

    ds.connector.events.send_event(ConnectorEvent::Disconnected);
    client.sync().await;
    tassert_eq!(ws.node_state[LiveTL].output.get().id, dummy.id);

    win.set_floating(true);
    client.sync().await;
    let float = win.tl.float_parent()?;
    tassert!(float.needs_initial_size.get());
    let size = float.node_state[LiveTL].position.get();

    ds.connector.events.send_event(ConnectorEvent::Connected(
        run.backend.default_monitor_info.clone(),
    ));
    client.sync().await;
    let output = ws.node_state[LiveTL].output.get();
    tassert!(!output.is_dummy);
    tassert_eq!(output.global.connector.connector.id(), ds.connector.id);
    tassert!(!float.needs_initial_size.get());
    let expected = calculate_float_position(
        output.node_state[LiveTL].pos.get(),
        size.width(),
        size.height(),
    );
    tassert_eq!(float.node_state[LiveTL].position.get(), expected);

    Ok(())
}
