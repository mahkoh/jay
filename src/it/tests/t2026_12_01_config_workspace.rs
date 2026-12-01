use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::OutputNodeId;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::_private::ipc::ClientMessage;
use jay_config::_private::ipc::WorkspaceSource;
use jay_config::JcWorkspaceKind;
use jay_config::Workspace;
use jay_config::input::Seat;
use jay_config::video::Connector;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let cfg = &run.cfg;
    let missing_ws = Workspace(9999);
    let missing_seat = Seat(9999);
    let missing_connector = Connector(9999);

    let seat_id = cfg.get_seat("default")?;
    let seat = Seat(seat_id.raw() as _);
    let ws = tresponse!(
        cfg.reply(ClientMessage::GetSeatCursorWorkspace { seat })?,
        GetSeatCursorWorkspace { workspace }
    );
    tassert_eq!(ws, Workspace(0));

    let ds = run.create_default_setup().await?;
    let c1 = Connector(ds.connector.id.raw() as _);
    let ws_output = |name: &str| -> Option<OutputNodeId> {
        run.state
            .workspaces
            .get(name)
            .map(|ws| ws.node_state[LiveTL].output.id())
    };

    let default_ws = cfg.get_workspace("")?;
    let workspaces = tresponse!(
        cfg.reply(ClientMessage::GetWorkspaces)?,
        GetWorkspaces { workspaces }
    );
    tassert_eq!(workspaces, vec![default_ws]);
    let ws = tresponse!(
        cfg.reply(ClientMessage::GetSeatCursorWorkspace { seat })?,
        GetSeatCursorWorkspace { workspace }
    );
    tassert_eq!(ws, default_ws);
    tassert_eq!(cfg.get_seat_keyboard_workspace(seat_id)?, default_ws);
    let connector = tresponse!(
        cfg.reply(ClientMessage::GetWorkspaceConnector {
            workspace: default_ws,
        })?,
        GetWorkspaceConnector { connector }
    );
    tassert_eq!(connector, c1);
    let active = tresponse!(
        cfg.reply(ClientMessage::GetConnectorActiveWorkspace { connector: c1 })?,
        GetConnectorActiveWorkspace { workspace }
    );
    tassert_eq!(active, default_ws);
    let on_c1 = tresponse!(
        cfg.reply(ClientMessage::GetConnectorWorkspaces { connector: c1 })?,
        GetConnectorWorkspaces { workspaces }
    );
    tassert_eq!(on_c1, vec![default_ws]);

    let nope = cfg.get_workspace("nope")?;
    let connector = tresponse!(
        cfg.reply(ClientMessage::GetWorkspaceConnector { workspace: nope })?,
        GetWorkspaceConnector { connector }
    );
    tassert_eq!(connector, Connector(0));

    let kind = tresponse!(
        cfg.reply(ClientMessage::GetWorkspaceKind {
            workspace: default_ws,
        })?,
        GetWorkspaceKind { kind }
    );
    tassert_eq!(kind, JcWorkspaceKind::Normal);
    let ov = tresponse!(
        cfg.reply(ClientMessage::GetOverlay { name: "ov" })?,
        GetWorkspace { workspace }
    );
    let kind = tresponse!(
        cfg.reply(ClientMessage::GetWorkspaceKind { workspace: ov })?,
        GetWorkspaceKind { kind }
    );
    tassert_eq!(kind, JcWorkspaceKind::Overlay);

    let capture = |workspace| -> TestResult<bool> {
        Ok(tresponse!(
            cfg.reply(ClientMessage::GetWorkspaceCapture { workspace })?,
            GetWorkspaceCapture { capture }
        ))
    };
    let default_capture = || -> TestResult<bool> {
        Ok(tresponse!(
            cfg.reply(ClientMessage::GetDefaultWorkspaceCapture)?,
            GetDefaultWorkspaceCapture { capture }
        ))
    };
    tassert!(capture(default_ws)?);
    cfg.send_msg(ClientMessage::SetWorkspaceCapture {
        workspace: default_ws,
        capture: false,
    })?;
    tassert!(!capture(default_ws)?);
    tassert!(!run.state.workspaces.get("").unwrap().may_capture.get());
    tassert!(default_capture()?);
    tassert!(capture(nope)?);
    cfg.send_msg(ClientMessage::SetDefaultWorkspaceCapture { capture: false })?;
    tassert!(!default_capture()?);
    tassert!(!capture(nope)?);
    cfg.send_msg(ClientMessage::SetDefaultWorkspaceCapture { capture: true })?;
    cfg.send_msg(ClientMessage::SetWorkspaceCapture {
        workspace: nope,
        capture: false,
    })?;
    tassert!(run.state.workspaces.get("nope").is_none());
    cfg.send_msg(ClientMessage::SetWorkspaceCapture {
        workspace: default_ws,
        capture: true,
    })?;

    let a = cfg.get_workspace("a")?;
    cfg.send_msg(ClientMessage::ShowWorkspaceOn {
        seat,
        workspace: a,
        connector: c1,
    })?;
    tassert_eq!(ws_output("a"), Some(ds.output.id));
    tassert_eq!(
        ds.output.node_state[LiveTL]
            .workspace
            .get()
            .map(|ws| ws.name.to_string()),
        Some("a".to_string())
    );

    cfg.set_workspace_initial_connector("b", Some(c1))?;
    cfg.show_workspace(seat_id, "b")?;
    tassert_eq!(ws_output("b"), Some(ds.output.id));

    cfg.send_msg(ClientMessage::ShowWorkspace {
        seat,
        workspace: ov,
    })?;
    tassert_eq!(ws_output("ov"), Some(ds.output.id));
    tassert!(ds.output.node_state[LiveTL].overlay.is_some());
    cfg.send_msg(ClientMessage::HideWorkspace { workspace: a })?;
    tassert!(ds.output.node_state[LiveTL].overlay.is_some());
    cfg.send_msg(ClientMessage::HideWorkspace { workspace: ov })?;
    tassert!(ds.output.node_state[LiveTL].overlay.is_none());
    tassert!(ws_output("ov").is_none());
    cfg.send_msg(ClientMessage::HideWorkspace { workspace: ov })?;
    cfg.send_msg(ClientMessage::HideWorkspace { workspace: nope })?;
    cfg.send_msg(ClientMessage::ShowWorkspace {
        seat,
        workspace: ov,
    })?;
    tassert!(ds.output.node_state[LiveTL].overlay.is_some());
    cfg.send_msg(ClientMessage::HideOverlays)?;
    tassert!(ds.output.node_state[LiveTL].overlay.is_none());

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    client.sync().await;
    let win = cfg.get_keyboard_window(seat_id)?;
    let win_ws = || {
        w1.tl.server.tl_data().workspace[LiveTL]
            .get()
            .map(|ws| ws.name.to_string())
    };
    tassert_eq!(win_ws(), Some("b".to_string()));

    cfg.send_msg(ClientMessage::SetSeatWorkspace { seat, workspace: a })?;
    tassert_eq!(win_ws(), Some("a".to_string()));
    cfg.show_workspace(seat_id, "a")?;
    client.sync().await;
    tassert_eq!(cfg.get_keyboard_window(seat_id)?, win);
    let c = cfg.get_workspace("c")?;
    cfg.send_msg(ClientMessage::SetSeatWorkspace { seat, workspace: c })?;
    tassert_eq!(win_ws(), Some("c".to_string()));
    tassert_eq!(ws_output("c"), Some(ds.output.id));
    cfg.show_workspace(seat_id, "c")?;
    client.sync().await;
    tassert_eq!(cfg.get_keyboard_window(seat_id)?, win);
    cfg.set_workspace_initial_connector("d", Some(c1))?;
    let d = cfg.get_workspace("d")?;
    cfg.send_msg(ClientMessage::SetSeatWorkspace { seat, workspace: d })?;
    tassert_eq!(win_ws(), Some("d".to_string()));
    cfg.show_workspace(seat_id, "d")?;
    client.sync().await;
    tassert_eq!(cfg.get_keyboard_window(seat_id)?, win);
    let d_node = run.state.workspaces.get("d");
    tassert!(d_node.is_some());
    cfg.send_msg(ClientMessage::SetSeatWorkspace { seat, workspace: d })?;
    tassert_eq!(win_ws(), Some("d".to_string()));
    tassert_eq!(
        run.state.workspaces.get("d").map(|ws| ws.id),
        d_node.map(|ws| ws.id)
    );
    let ov2 = tresponse!(
        cfg.reply(ClientMessage::GetOverlay { name: "ov2" })?,
        GetWorkspace { workspace }
    );
    cfg.send_msg(ClientMessage::SetSeatWorkspace {
        seat,
        workspace: ov2,
    })?;
    tassert_eq!(win_ws(), Some("ov2".to_string()));

    cfg.set_workspace_initial_connector("e", Some(c1))?;
    let e = cfg.get_workspace("e")?;
    cfg.send_msg(ClientMessage::SetWindowWorkspace {
        window: win,
        workspace: e,
    })?;
    tassert_eq!(win_ws(), Some("e".to_string()));
    let f = cfg.get_workspace("f")?;
    cfg.send_msg(ClientMessage::SetWindowWorkspace {
        window: win,
        workspace: f,
    })?;
    tassert_eq!(win_ws(), Some("f".to_string()));
    tassert_eq!(ws_output("f"), Some(ds.output.id));
    let ov3 = tresponse!(
        cfg.reply(ClientMessage::GetOverlay { name: "ov3" })?,
        GetWorkspace { workspace }
    );
    cfg.send_msg(ClientMessage::SetWindowWorkspace {
        window: win,
        workspace: ov3,
    })?;
    tassert_eq!(win_ws(), Some("ov3".to_string()));
    cfg.send_msg(ClientMessage::SetWindowWorkspace {
        window: win,
        workspace: a,
    })?;
    tassert_eq!(win_ws(), Some("a".to_string()));
    let a_node = run.state.workspaces.get("a");
    tassert!(a_node.is_some());
    cfg.send_msg(ClientMessage::SetWindowWorkspace {
        window: win,
        workspace: a,
    })?;
    tassert_eq!(win_ws(), Some("a".to_string()));
    tassert_eq!(
        run.state.workspaces.get("a").map(|ws| ws.id),
        a_node.map(|ws| ws.id)
    );

    let second = run.create_second_output().await?;
    let c2 = Connector(second.global.connector.connector.id().raw() as _);
    cfg.send_msg(ClientMessage::MoveToOutput {
        workspace: WorkspaceSource::Explicit(a),
        connector: c2,
    })?;
    tassert_eq!(ws_output("a"), Some(second.id));
    let on_c2 = tresponse!(
        cfg.reply(ClientMessage::GetConnectorWorkspaces { connector: c2 })?,
        GetConnectorWorkspaces { workspaces }
    );
    tassert!(on_c2.contains(&a));
    let unknown = cfg.get_workspace("unknown")?;
    cfg.send_msg(ClientMessage::MoveToOutput {
        workspace: WorkspaceSource::Explicit(unknown),
        connector: c2,
    })?;
    tassert!(run.state.workspaces.get("unknown").is_none());
    let Some(fallback) = ds.seat.get_fallback_workspace() else {
        bail!("seat has no fallback workspace");
    };
    tassert_eq!(fallback.node_state[LiveTL].output.id(), ds.output.id);
    cfg.send_msg(ClientMessage::MoveToOutput {
        workspace: WorkspaceSource::Seat(seat),
        connector: c2,
    })?;
    tassert_eq!(fallback.node_state[LiveTL].output.id(), second.id);

    let other_seat = cfg.get_seat("other")?;
    tassert_eq!(cfg.get_seat_keyboard_workspace(other_seat)?, Workspace(0));

    cfg.send_msg(ClientMessage::GetWorkspaceKind {
        workspace: missing_ws,
    })?;
    cfg.send_msg(ClientMessage::GetWorkspaceCapture {
        workspace: missing_ws,
    })?;
    cfg.send_msg(ClientMessage::SetWorkspaceCapture {
        workspace: missing_ws,
        capture: false,
    })?;
    cfg.send_msg(ClientMessage::HideWorkspace {
        workspace: missing_ws,
    })?;
    cfg.send_msg(ClientMessage::GetWorkspaceConnector {
        workspace: missing_ws,
    })?;
    cfg.send_msg(ClientMessage::ShowWorkspace {
        seat,
        workspace: missing_ws,
    })?;
    cfg.send_msg(ClientMessage::ShowWorkspace {
        seat: missing_seat,
        workspace: a,
    })?;
    cfg.send_msg(ClientMessage::ShowWorkspaceOn {
        seat,
        workspace: a,
        connector: missing_connector,
    })?;
    cfg.send_msg(ClientMessage::SetSeatWorkspace {
        seat,
        workspace: missing_ws,
    })?;
    cfg.send_msg(ClientMessage::SetSeatWorkspace {
        seat: missing_seat,
        workspace: a,
    })?;
    cfg.send_msg(ClientMessage::SetWindowWorkspace {
        window: win,
        workspace: missing_ws,
    })?;
    cfg.send_msg(ClientMessage::MoveToOutput {
        workspace: WorkspaceSource::Explicit(missing_ws),
        connector: c1,
    })?;
    cfg.send_msg(ClientMessage::MoveToOutput {
        workspace: WorkspaceSource::Seat(missing_seat),
        connector: c1,
    })?;
    cfg.send_msg(ClientMessage::MoveToOutput {
        workspace: WorkspaceSource::Explicit(a),
        connector: missing_connector,
    })?;
    cfg.send_msg(ClientMessage::GetSeatCursorWorkspace { seat: missing_seat })?;
    cfg.send_msg(ClientMessage::GetSeatKeyboardWorkspace { seat: missing_seat })?;

    Ok(())
}
