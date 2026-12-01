use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::state::ConnectorData;
use std::rc::Rc;

testcase!();

fn reset(connector: &ConnectorData) {
    connector.damaged.set(false);
    connector.damage.borrow_mut().clear();
}

async fn test(run: Rc<TestRun>) -> TestResult {
    run.backend.install_default().await?;
    let client = run.create_client()?;

    let connector_id = run.backend.default_connector.id;
    let connector = run.state.connectors.get(&connector_id).unwrap();
    let full = connector.damage_intersect.get();
    tassert!(!full.is_empty());

    let window = client.create_window().await?;
    window.map().await?;
    client.sync().await;

    client.send_jay_damage_tracking_set_visualizer_color(0.0, 1.0, 0.0, 0.5);
    client.send_jay_damage_tracking_set_visualizer_decay(100);
    client.send_jay_damage_tracking_set_visualizer_enabled(true);
    client.sync().await;

    window.surface.damage(0, 0, 10, 10);
    window.surface.commit();
    client.sync().await;

    reset(&connector);
    client.send_jay_damage_tracking_set_visualizer_enabled(false);
    client.sync().await;
    tassert!(connector.damaged.get());
    tassert_eq!(&*connector.damage.borrow(), &[full]);

    client.send_jay_damage_tracking_destroy();
    client.sync().await;

    Ok(())
}
