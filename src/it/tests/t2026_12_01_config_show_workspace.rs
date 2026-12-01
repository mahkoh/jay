use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::OutputNodeId;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::_private::WorkspaceShowOpV1;
use jay_config::_private::WorkspaceShowOpV2;
use jay_config::_private::ipc::ClientMessage;
use jay_config::Workspace;
use jay_config::input::JcFallbackOutputMode;
use jay_config::input::Seat;
use jay_config::video::Connector;
use std::rc::Rc;

testcase!();

fn op(workspace: Workspace) -> WorkspaceShowOpV1 {
    WorkspaceShowOpV1 {
        workspace,
        connector: None,
        move_to_connector: false,
        seat: None,
        fallback_output_mode: None,
        focus: false,
    }
}

fn toggle() -> WorkspaceShowOpV2 {
    WorkspaceShowOpV2 { toggle: Some(true) }
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let second = run.create_second_output().await?;
    let cfg = &run.cfg;
    let seat = Seat(ds.seat.id().raw() as _);
    let c1 = Connector(ds.connector.id.raw() as _);
    let c2 = Connector(second.global.connector.connector.id().raw() as _);
    let ws_output = |name: &str| -> Option<OutputNodeId> {
        run.state
            .workspaces
            .get(name)
            .map(|ws| ws.node_state[LiveTL].output.id())
    };
    let show = |v1: WorkspaceShowOpV1, v2: WorkspaceShowOpV2| {
        cfg.send_msg(ClientMessage::ShowWorkspace4 { v1, v2 })
    };

    let x = cfg.get_workspace("x")?;
    show(op(x), Default::default())?;
    tassert!(run.state.workspaces.get("x").is_none());

    show(
        WorkspaceShowOpV1 {
            connector: Some(c2),
            seat: Some(seat),
            focus: true,
            ..op(x)
        },
        Default::default(),
    )?;
    tassert_eq!(ws_output("x"), Some(second.id));
    tassert_eq!(cfg.get_seat_keyboard_workspace(ds.seat.id())?, x);
    let client = run.create_client()?;
    let wx = client.create_window().await?;
    wx.map2().await?;
    let Some(x_node) = run.state.workspaces.get("x") else {
        bail!("workspace x does not exist");
    };
    wx.set_workspace(&x_node);
    client.sync().await;

    let y = cfg.get_workspace("y")?;
    show(
        WorkspaceShowOpV1 {
            seat: Some(seat),
            focus: true,
            fallback_output_mode: Some(JcFallbackOutputMode::Focus),
            ..op(y)
        },
        Default::default(),
    )?;
    tassert_eq!(ws_output("y"), Some(second.id));

    cfg.set_workspace_initial_connector("z", Some(c1))?;
    let z = cfg.get_workspace("z")?;
    show(op(z), Default::default())?;
    tassert_eq!(ws_output("z"), Some(ds.output.id));

    show(
        WorkspaceShowOpV1 {
            seat: Some(seat),
            focus: true,
            ..op(x)
        },
        Default::default(),
    )?;
    tassert_eq!(ws_output("x"), Some(second.id));
    tassert_eq!(
        second.node_state[LiveTL].workspace.id(),
        run.state.workspaces.get("x").map(|ws| ws.id)
    );

    show(
        WorkspaceShowOpV1 {
            connector: Some(c1),
            move_to_connector: true,
            seat: Some(seat),
            focus: true,
            ..op(x)
        },
        Default::default(),
    )?;
    tassert_eq!(ws_output("x"), Some(ds.output.id));
    tassert_eq!(cfg.get_seat_keyboard_workspace(ds.seat.id())?, x);

    show(
        WorkspaceShowOpV1 {
            move_to_connector: true,
            ..op(x)
        },
        Default::default(),
    )?;
    tassert_eq!(ws_output("x"), Some(ds.output.id));

    let ov = tresponse!(
        cfg.reply(ClientMessage::GetOverlay { name: "ov" })?,
        GetWorkspace { workspace }
    );
    show(
        WorkspaceShowOpV1 {
            connector: Some(c1),
            ..op(ov)
        },
        toggle(),
    )?;
    tassert_eq!(ws_output("ov"), Some(ds.output.id));
    tassert!(ds.output.node_state[LiveTL].overlay.is_some());
    let wo = client.create_window().await?;
    wo.map2().await?;
    let Some(ov_node) = run.state.workspaces.get("ov") else {
        bail!("workspace ov does not exist");
    };
    wo.set_workspace(&ov_node);
    client.sync().await;
    show(
        WorkspaceShowOpV1 {
            connector: Some(c1),
            ..op(ov)
        },
        Default::default(),
    )?;
    tassert!(ds.output.node_state[LiveTL].overlay.is_some());
    show(op(ov), toggle())?;
    tassert!(ds.output.node_state[LiveTL].overlay.is_none());
    tassert_eq!(ws_output("ov"), Some(run.state.dummy_output_id));

    cfg.send_msg(ClientMessage::HideWorkspace { workspace: ov })?;
    tassert_eq!(ws_output("ov"), Some(run.state.dummy_output_id));
    show(op(ov), Default::default())?;
    tassert_eq!(ws_output("ov"), Some(run.state.dummy_output_id));

    show(
        WorkspaceShowOpV1 {
            connector: Some(c2),
            ..op(ov)
        },
        Default::default(),
    )?;
    tassert_eq!(ws_output("ov"), Some(second.id));
    tassert!(second.node_state[LiveTL].overlay.is_some());

    let w = cfg.get_workspace("w")?;
    cfg.send_msg(ClientMessage::ShowWorkspace3 {
        v1: WorkspaceShowOpV1 {
            seat: Some(seat),
            ..op(w)
        },
    })?;
    tassert!(run.state.workspaces.get("w").is_some());

    show(op(Workspace(9999)), Default::default())?;
    show(
        WorkspaceShowOpV1 {
            seat: Some(Seat(9999)),
            focus: true,
            ..op(x)
        },
        Default::default(),
    )?;
    show(
        WorkspaceShowOpV1 {
            connector: Some(Connector(9999)),
            ..op(cfg.get_workspace("v")?)
        },
        Default::default(),
    )?;
    tassert!(run.state.workspaces.get("v").is_none());

    Ok(())
}
