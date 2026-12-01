use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use std::rc::Rc;

testcase!();

/// Test that screencasts mark the workspaces they show as captured.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;
    let ws = ds.output.workspace2()?;
    tassert_eq!(ws.name.as_str(), "1");
    tassert!(ws.may_capture.get());
    tassert!(!ws.has_capture.get());

    let client = run.create_client()?;
    let wl_output: WlOutputId = client.bind_global(ds.output.global.name, WlOutput, 4);
    let jay_output = client.send_jay_compositor_get_output(wl_output);
    let sc = client.send_jay_compositor_create_screencast();
    client.send_jay_screencast_set_output(sc, jay_output);
    client.send_jay_screencast_configure(sc);
    client.sync().await;
    tassert_eq!(ds.output.screencasts.len(), 1);
    tassert!(!ws.has_capture.get());

    client.send_jay_screencast_set_allow_all_workspaces(sc, true);
    client.send_jay_screencast_configure(sc);
    client.sync().await;
    tassert!(ws.has_capture.get());

    run.cfg.set_workspace_capture("1", false)?;
    tassert!(!ws.may_capture.get());
    tassert!(!ws.has_capture.get());

    run.cfg.set_workspace_capture("1", true)?;
    tassert!(ws.may_capture.get());
    tassert!(ws.has_capture.get());

    client.send_jay_screencast_set_allow_all_workspaces(sc, false);
    client.send_jay_screencast_configure(sc);
    client.sync().await;
    tassert!(!ws.has_capture.get());

    Ok(())
}
