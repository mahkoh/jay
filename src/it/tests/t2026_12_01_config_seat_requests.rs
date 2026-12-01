use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::_private::ipc::ClientMessage;
use jay_config::Axis;
use jay_config::JcContainerTarget;
use jay_config::input::InputDevice;
use jay_config::input::JcWarpTarget;
use jay_config::input::LayerDirection;
use jay_config::input::Seat;
use jay_config::input::Timeline;
use jay_config::keyboard::syms::SYM_a;
use jay_config::video::Connector;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat_id = ds.seat.id();
    let seat = Seat(seat_id.raw() as _);
    let missing = Seat(u64::MAX);
    let cfg = &run.cfg;

    let seat_floating = || -> TestResult<bool> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetSeatFloating { seat },
            GetFloating { floating }
        ))
    };
    tassert!(!seat_floating()?);
    cfg.send(ClientMessage::GetSeatFloating { seat: missing })?;
    tassert!(!cfg.has_pending_response());

    let connector = Connector(ds.output.global.connector.id.raw() as _);
    let cursor_connector = |seat| -> TestResult<Connector> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetSeatCursorConnector { seat },
            GetSeatConnector { connector }
        ))
    };
    let keyboard_connector = |seat| -> TestResult<Connector> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetSeatKeyboardConnector { seat },
            GetSeatConnector { connector }
        ))
    };
    tassert_eq!(cursor_connector(seat)?, connector);
    cfg.send(ClientMessage::GetSeatCursorConnector { seat: missing })?;
    tassert!(!cfg.has_pending_response());

    let compositor_output = |connector| -> TestResult<bool> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::ConnectorCompositorOutput { connector },
            ConnectorCompositorOutput { compositor_output }
        ))
    };
    tassert!(compositor_output(connector)?);
    tassert!(!compositor_output(Connector(u64::MAX))?);

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    client.sync().await;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    client.sync().await;
    let window1 = w1.tl.server.node_id();
    let window2 = w2.tl.server.node_id();
    let focus = || ds.seat.get_keyboard_node().node_id();
    tassert_eq!(focus(), w2.surface.server.node_id());
    tassert_eq!(keyboard_connector(seat)?, connector);

    cfg.set_floating(seat_id, true)?;
    client.sync().await;
    tassert!(seat_floating()?);
    cfg.set_floating(seat_id, false)?;
    client.sync().await;
    tassert!(!seat_floating()?);

    cfg.send(ClientMessage::SeatCreateMark { seat, kc: Some(30) })?;
    cfg.focus_history(seat_id, Timeline::Older)?;
    client.sync().await;
    tassert_eq!(focus(), w1.surface.server.node_id());
    cfg.send(ClientMessage::SeatJumpToMark { seat, kc: Some(30) })?;
    client.sync().await;
    tassert_eq!(focus(), w2.surface.server.node_id());

    cfg.send(ClientMessage::SeatCopyMark {
        seat,
        src: 30,
        dst: 31,
    })?;
    cfg.focus_history(seat_id, Timeline::Older)?;
    client.sync().await;
    tassert_eq!(focus(), w1.surface.server.node_id());
    cfg.send(ClientMessage::SeatJumpToMark { seat, kc: Some(31) })?;
    client.sync().await;
    tassert_eq!(focus(), w2.surface.server.node_id());

    cfg.focus_history(seat_id, Timeline::Older)?;
    client.sync().await;
    tassert_eq!(focus(), w1.surface.server.node_id());
    cfg.send(ClientMessage::SeatCreateMark { seat, kc: None })?;
    drop(ds.kb.press(32));
    client.sync().await;
    cfg.focus_history(seat_id, Timeline::Newer)?;
    client.sync().await;
    tassert_eq!(focus(), w2.surface.server.node_id());
    cfg.send(ClientMessage::SeatJumpToMark { seat, kc: None })?;
    drop(ds.kb.press(32));
    client.sync().await;
    tassert_eq!(focus(), w1.surface.server.node_id());
    for msg in [
        ClientMessage::SeatCreateMark {
            seat: missing,
            kc: None,
        },
        ClientMessage::SeatJumpToMark {
            seat: missing,
            kc: None,
        },
        ClientMessage::SeatCopyMark {
            seat: missing,
            src: 1,
            dst: 2,
        },
    ] {
        cfg.send(msg)?;
    }

    cfg.send(ClientMessage::SeatFocusHistorySetOnlyVisible {
        seat,
        only_visible: true,
    })?;
    tassert!(ds.seat.focus_history_visible());
    cfg.send(ClientMessage::SeatFocusHistorySetOnlyVisible {
        seat,
        only_visible: false,
    })?;
    tassert!(!ds.seat.focus_history_visible());
    cfg.send(ClientMessage::SeatFocusHistorySetSameWorkspace {
        seat,
        same_workspace: true,
    })?;
    tassert!(ds.seat.focus_history_same_workspace());
    cfg.send(ClientMessage::SeatFocusHistorySetSameWorkspace {
        seat,
        same_workspace: false,
    })?;
    tassert!(!ds.seat.focus_history_same_workspace());
    cfg.send(ClientMessage::SeatFocusHistorySetOnlyVisible {
        seat: missing,
        only_visible: true,
    })?;
    cfg.send(ClientMessage::SeatFocusHistorySetSameWorkspace {
        seat: missing,
        same_workspace: true,
    })?;

    cfg.send(ClientMessage::SetPointerRevertKey { seat, key: SYM_a })?;
    tassert_eq!(ds.seat.pointer_revert_key(), SYM_a);
    cfg.send(ClientMessage::SetPointerRevertKey {
        seat: missing,
        key: SYM_a,
    })?;

    cfg.send(ClientMessage::SeatSetMouseFollowsFocus {
        seat,
        enabled: true,
    })?;
    tassert!(ds.seat.mouse_follows_focus());
    cfg.send(ClientMessage::SeatSetMouseFollowsFocus {
        seat,
        enabled: false,
    })?;
    tassert!(!ds.seat.mouse_follows_focus());
    cfg.send(ClientMessage::SeatSetMouseFollowsFocus {
        seat: missing,
        enabled: true,
    })?;

    let center = w1.tl.server.node_absolute_position(LiveTL).center();
    tassert_ne!(ds.seat.pointer_cursor().position_int(), center);
    cfg.send(ClientMessage::SeatWarpMouseToFocusTarget {
        seat,
        target: JcWarpTarget::Window,
    })?;
    client.sync().await;
    tassert_eq!(ds.seat.pointer_cursor().position_int(), center);
    let output_center = ds.output.node_absolute_position(LiveTL).center();
    cfg.send(ClientMessage::SeatWarpMouseToFocusTarget {
        seat,
        target: JcWarpTarget::Output,
    })?;
    client.sync().await;
    tassert_eq!(ds.seat.pointer_cursor().position_int(), output_center);
    cfg.send(ClientMessage::SeatWarpMouseToFocusTarget {
        seat: missing,
        target: JcWarpTarget::Workspace,
    })?;

    cfg.send(ClientMessage::SeatFocusLayerRel {
        seat,
        direction: LayerDirection::Below,
    })?;
    cfg.send(ClientMessage::SeatFocusLayerRel {
        seat: missing,
        direction: LayerDirection::Below,
    })?;
    client.sync().await;

    let simple_im = |seat| -> TestResult<bool> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::SeatGetSimpleImEnabled { seat },
            SeatGetSimpleImEnabled { enabled }
        ))
    };
    cfg.send(ClientMessage::SeatSetSimpleImEnabled {
        seat,
        enabled: false,
    })?;
    tassert!(!simple_im(seat)?);
    cfg.send(ClientMessage::SeatReloadSimpleIm { seat })?;
    cfg.send(ClientMessage::SeatSetSimpleImEnabled {
        seat,
        enabled: true,
    })?;
    tassert!(simple_im(seat)?);
    cfg.send(ClientMessage::SeatReloadSimpleIm { seat })?;
    cfg.send(ClientMessage::SeatEnableUnicodeInput { seat })?;
    client.sync().await;
    for msg in [
        ClientMessage::SeatSetSimpleImEnabled {
            seat: missing,
            enabled: true,
        },
        ClientMessage::SeatReloadSimpleIm { seat: missing },
        ClientMessage::SeatEnableUnicodeInput { seat: missing },
        ClientMessage::SeatGetSimpleImEnabled { seat: missing },
    ] {
        cfg.send(msg)?;
    }
    tassert!(!cfg.has_pending_response());

    w1.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    tassert_eq!(focus(), w1.surface.server.node_id());

    let mono = |target| -> TestResult<bool> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetSeatContainerMono { seat, target },
            GetMono { mono }
        ))
    };
    let split = |target| -> TestResult<Axis> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetSeatContainerSplit { seat, target },
            GetSplit { axis }
        ))
    };
    let plain_mono = cfg_reply!(cfg, ClientMessage::GetSeatMono { seat }, GetMono { mono });
    tassert!(!plain_mono);
    tassert!(!mono(JcContainerTarget::Parent)?);
    cfg.send(ClientMessage::SetSeatContainerMono {
        seat,
        target: JcContainerTarget::Parent,
        mono: true,
    })?;
    client.sync().await;
    tassert!(mono(JcContainerTarget::Parent)?);
    cfg.set_mono(seat_id, false)?;
    client.sync().await;
    tassert!(!mono(JcContainerTarget::Parent)?);
    tassert_eq!(split(JcContainerTarget::Parent)?, Axis::Horizontal);
    cfg.send(ClientMessage::SetSeatContainerSplit {
        seat,
        target: JcContainerTarget::Parent,
        axis: Axis::Vertical,
    })?;
    tassert_eq!(split(JcContainerTarget::Parent)?, Axis::Vertical);
    cfg.send(ClientMessage::SetSeatSplit {
        seat,
        axis: Axis::Horizontal,
    })?;
    tassert_eq!(cfg.get_split(seat_id)?, Axis::Horizontal);

    let enabled = run.state.enable_primary_selection.get();
    cfg.send(ClientMessage::SetMiddleClickPasteEnabled { enabled: !enabled })?;
    tassert_eq!(run.state.enable_primary_selection.get(), !enabled);
    cfg.send(ClientMessage::SetMiddleClickPasteEnabled { enabled })?;
    tassert_eq!(run.state.enable_primary_selection.get(), enabled);

    let kb = InputDevice(ds.kb.common.id.raw() as _);
    cfg.send(ClientMessage::GrabKb { kb, grab: true })?;
    cfg.send(ClientMessage::GrabKb { kb, grab: false })?;
    cfg.send(ClientMessage::GrabKb {
        kb: InputDevice(u64::MAX),
        grab: true,
    })?;

    tassert_ne!(window1, window2);
    Ok(())
}
