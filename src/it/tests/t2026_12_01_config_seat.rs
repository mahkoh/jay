use crate::ifs::wl_seat::FallbackOutputMode;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::ContainerMonoStyle;
use crate::tree::ContainerSplit;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::_private::ipc::ClientMessage;
use jay_config::Axis;
use jay_config::Direction;
use jay_config::JcContainerTarget;
use jay_config::JcRelativeAxis;
use jay_config::input::FocusFollowsMouseMode;
use jay_config::input::JcFallbackOutputMode;
use jay_config::input::Seat;
use jay_config::keyboard::Group;
use jay_config::keyboard::Keymap;
use jay_config::keyboard::mods::Modifiers;
use jay_config::keyboard::syms::SYM_F13;
use jay_config::window::JcMonoStyle;
use std::rc::Rc;

testcase!();

const KEYMAP: &str = r#"
xkb_keymap {
    xkb_keycodes {
          <1> = 9;
    };
    xkb_types {
    };
    xkb_compatibility {
    };
    xkb_symbols {
        key <1> { [ F13 ] };
    };
};
"#;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let cfg = &run.cfg;
    let seat_id = ds.seat.id();
    let seat = Seat(seat_id.raw() as _);
    let missing = Seat(9999);

    let get_fullscreen = || -> TestResult<bool> {
        Ok(tresponse!(
            cfg.reply(ClientMessage::GetSeatFullscreen { seat })?,
            GetFullscreen { fullscreen }
        ))
    };
    let get_pinned = || -> TestResult<bool> {
        Ok(tresponse!(
            cfg.reply(ClientMessage::GetSeatFloatPinned { seat })?,
            GetFloatPinned { pinned }
        ))
    };
    let get_mono = |target: Option<JcContainerTarget>| -> TestResult<bool> {
        let msg = match target {
            None => ClientMessage::GetSeatMono { seat },
            Some(target) => ClientMessage::GetSeatContainerMono { seat, target },
        };
        Ok(tresponse!(cfg.reply(msg)?, GetMono { mono }))
    };
    let get_split = |target: Option<JcContainerTarget>| -> TestResult<Axis> {
        let msg = match target {
            None => ClientMessage::GetSeatSplit { seat },
            Some(target) => ClientMessage::GetSeatContainerSplit { seat, target },
        };
        Ok(tresponse!(cfg.reply(msg)?, GetSplit { axis }))
    };

    tassert!(!get_fullscreen()?);
    tassert!(!get_pinned()?);
    tassert!(!get_mono(None)?);
    tassert_eq!(get_split(None)?, Axis::Horizontal);

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    client.sync().await;
    let container = w2.tl.container_parent()?;

    cfg.send_msg(ClientMessage::SetSeatFullscreen {
        seat,
        fullscreen: true,
    })?;
    client.sync().await;
    tassert!(get_fullscreen()?);
    cfg.send_msg(ClientMessage::SetSeatFullscreen {
        seat,
        fullscreen: false,
    })?;
    client.sync().await;
    tassert!(!get_fullscreen()?);

    cfg.send_msg(ClientMessage::SetSeatMono { seat, mono: true })?;
    client.sync().await;
    tassert!(get_mono(None)?);
    tassert!(container.node_state[LiveTL].mono_child.is_some());
    cfg.send_msg(ClientMessage::SetSeatContainerMono {
        seat,
        target: JcContainerTarget::Parent,
        mono: false,
    })?;
    client.sync().await;
    tassert!(!get_mono(Some(JcContainerTarget::Parent))?);
    tassert!(container.node_state[LiveTL].mono_child.is_none());

    cfg.send_msg(ClientMessage::SetSeatSplit {
        seat,
        axis: Axis::Vertical,
    })?;
    client.sync().await;
    tassert_eq!(get_split(None)?, Axis::Vertical);
    tassert_eq!(
        container.node_state[LiveTL].split.get(),
        ContainerSplit::Vertical
    );
    cfg.send_msg(ClientMessage::SetSeatContainerSplit {
        seat,
        target: JcContainerTarget::Parent,
        axis: Axis::Horizontal,
    })?;
    client.sync().await;
    tassert_eq!(
        get_split(Some(JcContainerTarget::Parent))?,
        Axis::Horizontal
    );

    cfg.set_container_mono_style(seat_id, JcContainerTarget::Parent, JcMonoStyle::Stacked)?;
    client.sync().await;
    tassert_eq!(
        cfg.get_container_mono_style(seat_id, JcContainerTarget::Parent)?,
        JcMonoStyle::Stacked
    );
    tassert_eq!(
        container.node_state[LiveTL].mono_style.get(),
        ContainerMonoStyle::Stacked
    );

    let rect = w2.tl.server.node_absolute_position(LiveTL);
    tassert!(rect.height() > rect.width());
    cfg.send_msg(ClientMessage::CreateSeatSplitRelative {
        seat,
        axis: JcRelativeAxis::Minor,
    })?;
    client.sync().await;
    let nested = w2.tl.container_parent()?;
    tassert_ne!(nested.node_id(), container.node_id());
    tassert_eq!(
        nested.node_state[LiveTL].split.get(),
        ContainerSplit::Horizontal
    );

    w2.set_floating(true);
    client.sync().await;
    tassert!(!get_mono(None)?);
    tassert_eq!(get_split(None)?, Axis::Horizontal);
    tassert_eq!(
        cfg.get_container_mono_style(seat_id, JcContainerTarget::Parent)?,
        JcMonoStyle::Tabbed
    );
    cfg.send_msg(ClientMessage::SetSeatFloatPinned { seat, pinned: true })?;
    tassert!(get_pinned()?);
    tassert!(w2.tl.server.tl_data().pinned.get());
    cfg.send_msg(ClientMessage::SetSeatFloatPinned {
        seat,
        pinned: false,
    })?;
    tassert!(!get_pinned()?);

    let rate = tresponse!(
        cfg.reply(ClientMessage::SeatGetRepeatRate { seat })?,
        GetRepeatRate { rate, delay }
    );
    tassert_eq!(rate, ds.seat.get_rate());
    cfg.send_msg(ClientMessage::SeatSetRepeatRate {
        seat,
        rate: 30,
        delay: 300,
    })?;
    tassert_eq!(ds.seat.get_rate(), (30, 300));
    cfg.send_msg(ClientMessage::SeatSetRepeatRate {
        seat,
        rate: -1,
        delay: 300,
    })?;
    cfg.send_msg(ClientMessage::SeatSetRepeatRate {
        seat,
        rate: 30,
        delay: -1,
    })?;
    let rate = tresponse!(
        cfg.reply(ClientMessage::SeatGetRepeatRate { seat })?,
        GetRepeatRate { rate, delay }
    );
    tassert_eq!(rate, (30, 300));

    cfg.send_msg(ClientMessage::SetForward {
        seat,
        forward: true,
    })?;
    cfg.send_msg(ClientMessage::SetForward {
        seat,
        forward: false,
    })?;

    cfg.send_msg(ClientMessage::SetFocusFollowsMouseMode {
        seat,
        mode: FocusFollowsMouseMode::False,
    })?;
    tassert!(!ds.seat.focus_follows_mouse());
    cfg.send_msg(ClientMessage::SetFocusFollowsMouseMode {
        seat,
        mode: FocusFollowsMouseMode::True,
    })?;
    tassert!(ds.seat.focus_follows_mouse());

    cfg.send_msg(ClientMessage::SetFallbackOutputMode {
        seat,
        mode: JcFallbackOutputMode::Focus,
    })?;
    tassert_eq!(ds.seat.fallback_output_mode(), FallbackOutputMode::Focus);
    cfg.send_msg(ClientMessage::SetFallbackOutputMode {
        seat,
        mode: JcFallbackOutputMode::Cursor,
    })?;
    tassert_eq!(ds.seat.fallback_output_mode(), FallbackOutputMode::Cursor);

    cfg.send_msg(ClientMessage::SetCursorSize { seat, size: 32 })?;
    tassert_eq!(ds.seat.cursor_group().cursor_size(), 32);
    cfg.send_msg(ClientMessage::SetCursorSize { seat, size: -1 })?;
    tassert_eq!(ds.seat.cursor_group().cursor_size(), 32);

    cfg.send_msg(ClientMessage::SetUseHardwareCursor {
        seat,
        use_hardware_cursor: false,
    })?;
    tassert!(!ds.seat.cursor_group().hardware_cursor());
    cfg.send_msg(ClientMessage::SetUseHardwareCursor {
        seat,
        use_hardware_cursor: true,
    })?;
    tassert!(ds.seat.cursor_group().hardware_cursor());

    cfg.send_msg(ClientMessage::DisablePointerConstraint { seat })?;

    let keymap = cfg.parse_keymap(KEYMAP)?;
    cfg.set_keymap(seat_id, keymap)?;
    let invalid = tresponse!(
        cfg.reply(ClientMessage::ParseKeymap {
            keymap: "not a keymap",
        })?,
        ParseKeymap { keymap }
    );
    tassert!(invalid.is_invalid());
    let from_names = tresponse!(
        cfg.reply(ClientMessage::KeymapFromNames {
            rules: None,
            model: None,
            groups: Some(vec![Group {
                layout: "us",
                variant: "",
            }]),
            options: Some(vec![]),
        })?,
        KeymapFromNames { keymap }
    );
    tassert!(!from_names.is_invalid());

    let sym = SYM_F13;
    cfg.send_msg(ClientMessage::AddShortcut2 {
        seat,
        mods: Modifiers(0),
        mod_mask: Modifiers(!0),
        sym,
    })?;
    cfg.send_msg(ClientMessage::SetRepeatShortcut {
        seat,
        mods: Modifiers(0),
        sym,
        repeat: true,
    })?;
    run.sync().await;
    ds.kb.press(1);
    run.sync().await;
    tassert!(cfg.invoked_shortcuts.contains(&(seat_id, sym.into())));
    cfg.invoked_shortcuts.clear();
    cfg.send_msg(ClientMessage::RemoveShortcut {
        seat,
        mods: Modifiers(0),
        sym,
    })?;
    run.sync().await;
    ds.kb.press(1);
    run.sync().await;
    tassert!(cfg.invoked_shortcuts.is_empty());

    tassert!(!Rc::ptr_eq(&ds.seat.keymap(), &run.state.default_keymap));
    cfg.send_msg(ClientMessage::SeatSetKeymap {
        seat,
        keymap: Keymap::INVALID,
    })?;
    tassert!(Rc::ptr_eq(&ds.seat.keymap(), &run.state.default_keymap));
    cfg.send_msg(ClientMessage::SeatSetKeymap {
        seat,
        keymap: from_names,
    })?;
    let from_names_map = ds.seat.keymap();
    tassert!(!Rc::ptr_eq(&from_names_map, &run.state.default_keymap));
    cfg.send_msg(ClientMessage::SeatSetKeymap {
        seat,
        keymap: Keymap(9999),
    })?;
    tassert!(Rc::ptr_eq(&ds.seat.keymap(), &from_names_map));

    cfg.send_msg(ClientMessage::SeatFocus {
        seat,
        direction: Direction::Left,
    })?;

    for msg in [
        ClientMessage::GetSeatFullscreen { seat: missing },
        ClientMessage::SetSeatFullscreen {
            seat: missing,
            fullscreen: true,
        },
        ClientMessage::SeatSetKeymap {
            seat: missing,
            keymap: Keymap::INVALID,
        },
        ClientMessage::SetForward {
            seat: missing,
            forward: true,
        },
        ClientMessage::SetFocusFollowsMouseMode {
            seat: missing,
            mode: FocusFollowsMouseMode::True,
        },
        ClientMessage::SetFallbackOutputMode {
            seat: missing,
            mode: JcFallbackOutputMode::Cursor,
        },
        ClientMessage::SetWindowManagementEnabled {
            seat: missing,
            enabled: true,
        },
        ClientMessage::SeatClose { seat: missing },
        ClientMessage::SeatFocus {
            seat: missing,
            direction: Direction::Left,
        },
        ClientMessage::SeatMove {
            seat: missing,
            direction: Direction::Left,
        },
        ClientMessage::SeatGetRepeatRate { seat: missing },
        ClientMessage::SeatSetRepeatRate {
            seat: missing,
            rate: 1,
            delay: 1,
        },
        ClientMessage::SetCursorSize {
            seat: missing,
            size: 1,
        },
        ClientMessage::DisablePointerConstraint { seat: missing },
        ClientMessage::SetUseHardwareCursor {
            seat: missing,
            use_hardware_cursor: true,
        },
        ClientMessage::GetSeatFloatPinned { seat: missing },
        ClientMessage::SetSeatFloatPinned {
            seat: missing,
            pinned: true,
        },
        ClientMessage::GetSeatMono { seat: missing },
        ClientMessage::SetSeatMono {
            seat: missing,
            mono: true,
        },
        ClientMessage::GetSeatSplit { seat: missing },
        ClientMessage::SetSeatSplit {
            seat: missing,
            axis: Axis::Vertical,
        },
        ClientMessage::CreateSeatSplitRelative {
            seat: missing,
            axis: JcRelativeAxis::Major,
        },
        ClientMessage::SetSeatContainerSplitRelative {
            seat: missing,
            target: JcContainerTarget::Parent,
            axis: JcRelativeAxis::Major,
        },
        ClientMessage::GetSeatContainerMonoStyle {
            seat: missing,
            target: JcContainerTarget::Parent,
        },
        ClientMessage::SetSeatContainerMonoStyle {
            seat: missing,
            target: JcContainerTarget::Parent,
            style: JcMonoStyle::Tabbed,
        },
        ClientMessage::AddShortcut {
            seat: missing,
            mods: Modifiers(0),
            sym,
        },
        ClientMessage::RemoveShortcut {
            seat: missing,
            mods: Modifiers(0),
            sym,
        },
        ClientMessage::SetRepeatShortcut {
            seat: missing,
            mods: Modifiers(0),
            sym,
            repeat: false,
        },
    ] {
        cfg.send_msg(msg)?;
    }

    Ok(())
}
