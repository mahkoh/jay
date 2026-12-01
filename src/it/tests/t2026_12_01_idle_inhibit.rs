use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let client = run.create_client()?;

    let hidden = client.create_surface().await?;
    let hidden_inhibitor = client.send_zwp_idle_inhibit_manager_v1_create_inhibitor(hidden.id);
    client.sync().await;
    tassert_eq!(run.state.idle.inhibitors.len(), 0);

    let window = client.create_window().await?;
    window.map().await?;

    let inhibitor = client.send_zwp_idle_inhibit_manager_v1_create_inhibitor(window.surface.id);
    client.sync().await;
    tassert_eq!(run.state.idle.inhibitors.len(), 1);

    client.send_zwp_idle_inhibitor_v1_destroy(inhibitor);
    client.sync().await;
    tassert_eq!(run.state.idle.inhibitors.len(), 0);

    client.send_zwp_idle_inhibitor_v1_destroy(hidden_inhibitor);
    Ok(())
}
