use crate::backend::ConnectorEvent;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use std::rc::Rc;
use std::time::Duration;

testcase!();

/// Tests that a connector whose monitor reconnects with a stale active state is
/// (de)activated according to the current idle status.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    run.cfg.set_idle(Duration::from_micros(100))?;
    run.cfg.set_idle_grace_period(Duration::from_secs(0))?;

    let idle = ds.connector.idle.expect()?;
    run.state.wheel.timeout(3).await?;
    tassert_eq!(idle.next().with_context(|| "idle")?, true);

    let reconnect = async |active: bool| {
        let mut info = run.backend.default_monitor_info.clone();
        info.state.active = active;
        info.state.serial = run.state.backend_connector_state_serials.next();
        ds.connector
            .events
            .send_event(ConnectorEvent::Connected(info));
        run.state.eng.yield_now().await;
    };

    // The monitor comes back while idle, claiming to be active.
    ds.connector.events.send_event(ConnectorEvent::Disconnected);
    run.state.eng.yield_now().await;
    reconnect(true).await;
    tassert_eq!(
        idle.next().with_context(|| "deactivate on reconnect")?,
        true
    );
    tassert!(!ds.connector.state.borrow().active);

    // The compositor wakes up while the monitor is disconnected and the monitor comes
    // back claiming to be inactive.
    ds.connector.events.send_event(ConnectorEvent::Disconnected);
    run.state.eng.yield_now().await;
    ds.mouse.rel(1.0, 1.0);
    run.state.eng.yield_now().await;
    tassert_eq!(idle.next().with_context(|| "wake")?, false);
    reconnect(false).await;
    tassert_eq!(idle.next().with_context(|| "activate on reconnect")?, false);
    tassert!(ds.connector.state.borrow().active);
    tassert!(idle.next().is_err());

    Ok(())
}
