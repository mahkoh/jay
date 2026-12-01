use crate::ifs::xdg_session_manager_v1::REASON_LAUNCH;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let setup = run.create_session_management_setup().await?;
    let o1 = setup.outputs[1].node.clone();

    setup.outputs[0].node.create_normal_workspace("1");
    let ws2 = o1.create_normal_workspace("2");

    let client = run.create_client()?;

    let floating = client.create_window().await?;
    floating.map().await?;
    floating.set_workspace(&ws2);
    floating.set_floating(true);

    let fullscreen = client.create_window().await?;
    fullscreen.map().await?;
    fullscreen.set_workspace(&ws2);
    fullscreen.tl.server.clone().tl_set_fullscreen(true, None);

    let tiled = client.create_window().await?;
    tiled.map().await?;
    tiled.set_workspace(&ws2);
    run.sync().await;
    tassert!(floating.tl.server.tl_data().parent_is_float.get());
    tassert!(fullscreen.tl.server.tl_data().is_fullscreen[LiveTL].get());

    let session = client.get_session(REASON_LAUNCH, None);
    session.add_toplevel(&floating, "floating").destroy();
    session.add_toplevel(&fullscreen, "fullscreen").destroy();
    session.add_toplevel(&tiled, "tiled").destroy();
    session.result_created().await?;
    floating.tl.core.destroy();
    fullscreen.tl.core.destroy();
    tiled.tl.core.destroy();
    client.sync().await;

    let o1_connector = o1.global.connector.connector.id();
    run.state.virtual_outputs.remove_output(&run.state, "o1");
    run.state.idle().await;
    tassert!(run.state.root.outputs.get(&o1_connector).is_none());
    tassert_ne!(ws2.node_state[LiveTL].output.get().id, o1.id);

    let (win, _ts) = client.restore_window(&session, "floating").await?;
    win.map().await?;
    tassert!(!win.tl.server.tl_data().parent_is_float.get());
    tassert!(win.workspace_id().is_some());

    let (win, _ts) = client.restore_window(&session, "fullscreen").await?;
    win.map().await?;
    tassert!(!win.tl.server.tl_data().is_fullscreen[LiveTL].get());
    tassert!(win.workspace_id().is_some());

    let (win, _ts) = client.restore_window(&session, "tiled").await?;
    win.map().await?;
    tassert!(win.workspace_id().is_some());

    Ok(())
}
