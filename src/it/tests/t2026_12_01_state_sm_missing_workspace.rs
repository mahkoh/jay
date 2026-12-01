use crate::ifs::xdg_session_manager_v1::REASON_LAUNCH;
use crate::ifs::xdg_session_manager_v1::REASON_RECOVER;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::OutputNode;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::WorkspaceNode;
use jay_config::video::Connector;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let setup = run.create_session_management_setup().await?;
    let o0 = setup.outputs[0].node.clone();
    let o1 = setup.outputs[1].node.clone();
    let state = &run.state;

    let ws1 = o0.create_normal_workspace("1");
    let ws2 = o1.create_normal_workspace("2");
    let ws3 = o1.create_normal_workspace("3");
    let (_o2_vo, o2) = run.create_virtual_output("o2", 0).await?;
    o2.set_position(1600, 0);
    let ws4 = o2.create_normal_workspace("4");
    run.sync().await;

    let client = run.create_client()?;
    let keeper1 = client.create_window().await?;
    keeper1.map().await?;
    keeper1.set_workspace(&ws1);
    let keeper2 = client.create_window().await?;
    keeper2.map().await?;
    keeper2.set_workspace(&ws2);

    let session = client.get_session(REASON_LAUNCH, None);
    let mut windows = vec![];
    for (ws, name) in [
        (&ws3, "launch"),
        (&ws3, "recover"),
        (&ws4, "create"),
        (&ws4, "initial"),
    ] {
        let win = client.create_window().await?;
        win.map().await?;
        win.set_workspace(ws);
        tassert_eq!(win.workspace_id(), Some(ws.id));
        session.add_toplevel(&win, name).destroy();
        windows.push(win);
    }
    let session_id = session.result_created().await?;
    for win in windows {
        win.tl.core.destroy();
    }
    client.sync().await;

    let remove_ws = |ws: &Rc<WorkspaceNode>, output: &Rc<OutputNode>, name: &str| -> TestResult {
        state.show_workspace2(None, output, ws);
        state.show_workspace2(None, output, &ws1);
        tassert!(state.workspaces.get(name).is_none());
        Ok(())
    };

    state.show_workspace2(None, &o1, &ws3);
    state.show_workspace2(None, &o1, &ws2);
    tassert!(state.workspaces.get("3").is_none());

    let (win, _ts) = client.restore_window(&session, "launch").await?;
    win.map().await?;
    tassert_eq!(win.workspace_id(), Some(ws2.id));

    let recover = client.get_session(REASON_RECOVER, Some(&session_id));
    let (win, _ts) = client.restore_window(&recover, "recover").await?;
    win.map().await?;
    let Some(recreated) = state.workspaces.get("3") else {
        bail!("workspace 3 was not recreated");
    };
    tassert_eq!(recreated.node_state[LiveTL].output.get().id, o1.id);
    tassert_eq!(win.workspace_id(), Some(recreated.id));

    state.move_ws_to_output(&ws4, &o0);
    tassert!(o2.node_state[LiveTL].workspace.is_none());
    remove_ws(&ws4, &o0, "4")?;

    let launch = client.get_session(REASON_LAUNCH, Some(&session_id));
    let (win, _ts) = client.restore_window(&launch, "create").await?;
    win.map().await?;
    let Some(created) = state.workspaces.get("4") else {
        bail!("workspace 4 was not recreated");
    };
    tassert_eq!(created.node_state[LiveTL].output.get().id, o2.id);
    tassert_eq!(win.workspace_id(), Some(created.id));
    win.tl.core.destroy();
    client.sync().await;

    state.move_ws_to_output(&created, &o0);
    tassert!(o2.node_state[LiveTL].workspace.is_none());
    remove_ws(&created, &o0, "4")?;
    let o0_connector = Connector(o0.global.connector.connector.id().raw() as _);
    run.cfg
        .set_workspace_initial_connector("4", Some(o0_connector))?;

    let (win, _ts) = client.restore_window(&launch, "initial").await?;
    win.map().await?;
    tassert!(state.workspaces.get("4").is_none());
    let Some(generated) = o2.node_state[LiveTL].workspace.get() else {
        bail!("o2 has no workspace");
    };
    tassert_eq!(win.workspace_id(), Some(generated.id));

    Ok(())
}
