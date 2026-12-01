use crate::ifs::xdg_session_manager_v1::REASON_LAUNCH;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::WorkspaceType;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let setup = run.create_session_management_setup().await?;
    let o1 = setup.outputs[1].node.clone();
    let state = &run.state;
    let Some(dummy) = state.dummy_output.get() else {
        bail!("no dummy output");
    };

    setup.outputs[0].node.create_normal_workspace("1");
    o1.create_normal_workspace("2");

    let client = run.create_client()?;
    let session = client.get_session(REASON_LAUNCH, None);

    let hidden = state.create_overlay_workspace("hidden-overlay");
    let win = client.create_window().await?;
    win.map().await?;
    win.set_workspace(&hidden);
    tassert_eq!(win.workspace_id(), Some(hidden.id));
    session.add_toplevel(&win, "hidden").destroy();
    session.result_created().await?;
    win.tl.core.destroy();
    client.sync().await;
    tassert_eq!(hidden.node_state[LiveTL].output.get().id, dummy.id);

    let (win, _ts) = client.restore_window(&session, "hidden").await?;
    win.map().await?;
    tassert_eq!(win.workspace_id(), Some(hidden.id));
    win.tl.core.destroy();
    client.sync().await;

    let shown = state.create_overlay_workspace("shown-overlay");
    state.show_workspace2(None, &o1, &shown);
    tassert_eq!(shown.node_state[LiveTL].output.get().id, o1.id);
    let win = client.create_window().await?;
    win.map().await?;
    win.set_workspace(&shown);
    tassert_eq!(win.workspace_id(), Some(shown.id));
    session.add_toplevel(&win, "shown").destroy();
    win.tl.core.destroy();
    client.sync().await;

    let (win, _ts) = client.restore_window(&session, "shown").await?;
    win.map().await?;
    tassert_eq!(win.workspace_id(), Some(shown.id));
    win.tl.core.destroy();
    client.sync().await;

    o1.hide_overlay();
    tassert!(state.workspaces.get("shown-overlay").is_none());

    let (win, _ts) = client.restore_window(&session, "shown").await?;
    win.map().await?;
    let Some(recreated) = state.workspaces.get("shown-overlay") else {
        bail!("overlay workspace was not recreated");
    };
    tassert_eq!(recreated.ty, WorkspaceType::Overlay);
    tassert_ne!(recreated.id, shown.id);
    tassert_eq!(win.workspace_id(), Some(recreated.id));

    Ok(())
}
