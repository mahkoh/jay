use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_screencast::TestJayScreencastEvent as E;
use crate::it::testrun::TestRun;
use crate::tree::OutputNode;
use crate::wire::JayOutputId;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let jay_output = get_jay_output(&client, &ds.output);
    client.sync().await;

    let sc = client.create_jay_screencast();
    client.send_jay_screencast_set_output(sc.id, jay_output);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    tassert!(sc.take().contains(&E::ConfigDone { serial: 1 }));
    client.send_jay_screencast_ack_config(sc.id, 1);
    client.sync().await;
    tassert!(sc.take().is_empty());

    client.send_jay_screencast_set_output(sc.id, JayOutputId::NONE);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    tassert!(sc.take().contains(&E::ConfigDone { serial: 2 }));

    Ok(())
}

fn get_jay_output(client: &TestClient, output: &OutputNode) -> JayOutputId {
    let wl_output: WlOutputId = client.bind_global(output.global.name, WlOutput, 4);
    client.send_jay_compositor_get_output(wl_output)
}
