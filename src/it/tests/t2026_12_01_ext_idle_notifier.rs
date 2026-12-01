use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

const TIMEOUT_MS: u32 = 1000;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;

    let window = client.create_window().await?;
    window.map().await?;

    let inhibitor = client.create_idle_inhibitor(&window.surface.surface);
    client.sync().await;
    tassert!(run.state.idle.inhibitors.is_not_empty());

    ds.mouse.rel(1.0, 1.0);
    client.sync().await;

    let notification = client.get_idle_notification(&seat.seat, TIMEOUT_MS);
    let input_notification = client.get_input_idle_notification(&seat.seat, TIMEOUT_MS);
    let events = notification.events.expect()?;
    let input_events = input_notification.events.expect()?;

    client.sync().await;
    events.none()?;
    input_events.none()?;

    inhibitor.destroy();
    client.sync().await;
    tassert!(run.state.idle.inhibitors.is_empty());
    events.none().with_context(|| "uninhibit")?;
    input_events.none()?;

    input_notification.destroy();
    notification.destroy();
    client.sync().await;

    Ok(())
}
