use crate::backend::InputDeviceAccelProfile;
use crate::backend::InputDeviceId;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::state::DeviceHandlerData;
use jay_config::_private::ipc::ClientMessage;
use jay_config::input::InputDevice;
use jay_config::input::InputEventCode;
use jay_config::input::Seat;
use jay_config::input::acceleration::ACCEL_PROFILE_ADAPTIVE;
use jay_config::input::acceleration::ACCEL_PROFILE_FLAT;
use jay_config::input::acceleration::AccelProfile;
use jay_config::input::capability::CAP_GESTURE;
use jay_config::input::capability::CAP_KEYBOARD;
use jay_config::input::capability::CAP_POINTER;
use jay_config::input::capability::CAP_SWITCH;
use jay_config::input::capability::CAP_TABLET_PAD;
use jay_config::input::capability::CAP_TABLET_TOOL;
use jay_config::input::capability::CAP_TOUCH;
use jay_config::input::capability::Capability;
use jay_config::input::clickmethod::CLICK_METHOD_BUTTON_AREAS;
use jay_config::input::clickmethod::CLICK_METHOD_CLICKFINGER;
use jay_config::input::clickmethod::CLICK_METHOD_NONE;
use jay_config::input::clickmethod::ClickMethod;
use jay_config::input::scrollmethod::SCROLL_METHOD_EDGE;
use jay_config::input::scrollmethod::SCROLL_METHOD_NO_SCROLL;
use jay_config::input::scrollmethod::SCROLL_METHOD_ON_BUTTON_DOWN;
use jay_config::input::scrollmethod::SCROLL_METHOD_TWO_FINGERS;
use jay_config::input::scrollmethod::ScrollMethod;
use jay_config::keyboard::Keymap;
use jay_config::keyboard::syms::SYM_F13;
use jay_config::video::Connector;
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
    let seat = Seat(ds.seat.id().raw() as _);
    let mouse = InputDevice(ds.mouse.common.id.raw() as _);
    let kb = InputDevice(ds.kb.common.id.raw() as _);
    let missing = InputDevice(9999);
    let dhd = |id: InputDeviceId| -> Rc<DeviceHandlerData> {
        run.state
            .input_device_handlers
            .borrow()
            .get(&id)
            .unwrap()
            .data
            .clone()
    };
    let mouse_data = dhd(ds.mouse.common.id);
    let kb_data = dhd(ds.kb.common.id);

    cfg.send_msg(ClientMessage::SetLeftHanded {
        device: mouse,
        left_handed: true,
    })?;
    tassert!(ds.mouse.left_handed.get());
    cfg.send_msg(ClientMessage::SetLeftHanded {
        device: mouse,
        left_handed: false,
    })?;
    tassert!(!ds.mouse.left_handed.get());

    cfg.send_msg(ClientMessage::SetAccelProfile {
        device: mouse,
        profile: ACCEL_PROFILE_ADAPTIVE,
    })?;
    tassert_eq!(
        ds.mouse.accel_profile.get(),
        InputDeviceAccelProfile::Adaptive
    );
    cfg.send_msg(ClientMessage::SetAccelProfile {
        device: mouse,
        profile: ACCEL_PROFILE_FLAT,
    })?;
    tassert_eq!(ds.mouse.accel_profile.get(), InputDeviceAccelProfile::Flat);
    cfg.send_msg(ClientMessage::SetAccelProfile {
        device: mouse,
        profile: AccelProfile(1 << 10),
    })?;
    tassert_eq!(ds.mouse.accel_profile.get(), InputDeviceAccelProfile::Flat);

    cfg.send_msg(ClientMessage::SetAccelSpeed {
        device: mouse,
        speed: 0.5,
    })?;
    tassert_eq!(ds.mouse.accel_speed.get(), 0.5);
    cfg.send_msg(ClientMessage::SetAccelSpeed {
        device: mouse,
        speed: 1.0,
    })?;
    tassert_eq!(ds.mouse.accel_speed.get(), 1.0);

    cfg.send_msg(ClientMessage::SetTransformMatrix {
        device: mouse,
        matrix: [[2.0, 0.0], [0.0, 2.0]],
    })?;
    tassert_eq!(ds.mouse.transform_matrix.get(), [[2.0, 0.0], [0.0, 2.0]]);

    cfg.send_msg(ClientMessage::SetPxPerWheelScroll {
        device: mouse,
        px: 30.0,
    })?;
    tassert_eq!(mouse_data.px_per_scroll_wheel.get(), 30.0);

    cfg.send_msg(ClientMessage::SetPxScrollMultiplier {
        device: mouse,
        mul: 2.0,
    })?;
    tassert_eq!(mouse_data.px_scroll_multiplier.get(), Some(2.0));
    cfg.send_msg(ClientMessage::SetPxScrollMultiplier {
        device: mouse,
        mul: 1.0,
    })?;
    tassert_eq!(mouse_data.px_scroll_multiplier.get(), None);

    for enabled in [true, false] {
        cfg.send_msg(ClientMessage::SetTapEnabled {
            device: mouse,
            enabled,
        })?;
        cfg.send_msg(ClientMessage::SetDragEnabled {
            device: mouse,
            enabled,
        })?;
        cfg.send_msg(ClientMessage::SetDragLockEnabled {
            device: mouse,
            enabled,
        })?;
        cfg.send_msg(ClientMessage::SetNaturalScrollingEnabled {
            device: mouse,
            enabled,
        })?;
        cfg.send_msg(ClientMessage::SetScrollButtonLock {
            device: mouse,
            enabled,
        })?;
        cfg.send_msg(ClientMessage::SetDisableWhileTyping {
            device: mouse,
            enabled,
        })?;
        cfg.send_msg(ClientMessage::SetMiddleButtonEmulationEnabled {
            device: mouse,
            enabled,
        })?;
    }

    cfg.send_msg(ClientMessage::SetCalibrationMatrix {
        device: mouse,
        matrix: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
    })?;

    for method in [
        CLICK_METHOD_NONE,
        CLICK_METHOD_BUTTON_AREAS,
        CLICK_METHOD_CLICKFINGER,
        ClickMethod(1 << 10),
    ] {
        cfg.send_msg(ClientMessage::SetClickMethod {
            device: mouse,
            method,
        })?;
    }

    for method in [
        SCROLL_METHOD_NO_SCROLL,
        SCROLL_METHOD_TWO_FINGERS,
        SCROLL_METHOD_EDGE,
        SCROLL_METHOD_ON_BUTTON_DOWN,
        ScrollMethod(1 << 10),
    ] {
        cfg.send_msg(ClientMessage::SetScrollMethod {
            device: mouse,
            method,
        })?;
    }

    for button in [InputEventCode(0), InputEventCode(0x110), InputEventCode(!0)] {
        cfg.send_msg(ClientMessage::SetScrollButton {
            device: mouse,
            button,
        })?;
    }

    let caps = [
        (CAP_KEYBOARD, false),
        (CAP_POINTER, true),
        (CAP_TOUCH, false),
        (CAP_TABLET_TOOL, false),
        (CAP_TABLET_PAD, false),
        (CAP_GESTURE, false),
        (CAP_SWITCH, false),
        (Capability(1000), false),
    ];
    for (cap, expected) in caps {
        let has = tresponse!(
            cfg.reply(ClientMessage::HasCapability { device: mouse, cap })?,
            HasCapability { has }
        );
        tassert_eq!(has, expected);
    }
    let has = tresponse!(
        cfg.reply(ClientMessage::HasCapability {
            device: kb,
            cap: CAP_KEYBOARD,
        })?,
        HasCapability { has }
    );
    tassert!(has);

    let name = tresponse!(
        cfg.reply(ClientMessage::GetDeviceName { device: mouse })?,
        GetDeviceName { name }
    );
    tassert_eq!(name, "default-mouse");
    let syspath = tresponse!(
        cfg.reply(ClientMessage::GetInputDeviceSyspath { device: mouse })?,
        GetInputDeviceSyspath { syspath }
    );
    tassert_eq!(syspath, mouse_data.syspath.clone().unwrap_or_default());
    let devnode = tresponse!(
        cfg.reply(ClientMessage::GetInputDeviceDevnode { device: mouse })?,
        GetInputDeviceDevnode { devnode }
    );
    tassert_eq!(devnode, mouse_data.devnode.clone().unwrap_or_default());

    let connector = Connector(ds.connector.id.raw() as _);
    cfg.send_msg(ClientMessage::SetInputDeviceConnector {
        input_device: mouse,
        connector,
    })?;
    tassert!(mouse_data.output.is_some());
    cfg.send_msg(ClientMessage::RemoveInputMapping {
        input_device: mouse,
    })?;
    tassert!(mouse_data.output.is_none());
    cfg.send_msg(ClientMessage::SetInputDeviceConnector {
        input_device: mouse,
        connector: Connector(9999),
    })?;
    tassert!(mouse_data.output.is_none());

    cfg.add_shortcut(ds.seat.id(), SYM_F13)?;
    let keymap = cfg.parse_keymap(KEYMAP)?;
    cfg.send_msg(ClientMessage::DeviceSetKeymap { device: kb, keymap })?;
    tassert!(kb_data.keymap.is_some());
    run.sync().await;
    ds.kb.press(1);
    run.sync().await;
    tassert!(
        cfg.invoked_shortcuts
            .contains(&(ds.seat.id(), SYM_F13.into()))
    );
    cfg.send_msg(ClientMessage::DeviceSetKeymap {
        device: kb,
        keymap: Keymap::INVALID,
    })?;
    tassert!(kb_data.keymap.is_none());
    cfg.send_msg(ClientMessage::DeviceSetKeymap {
        device: kb,
        keymap: Keymap(9999),
    })?;
    tassert!(kb_data.keymap.is_none());

    let all = tresponse!(
        cfg.reply(ClientMessage::GetInputDevices { seat: None })?,
        GetInputDevices { devices }
    );
    tassert!(all.contains(&mouse));
    tassert!(all.contains(&kb));

    cfg.send_msg(ClientMessage::SetSeat {
        device: kb,
        seat: Seat::INVALID,
    })?;
    tassert!(kb_data.seat.is_none());
    let on_seat = tresponse!(
        cfg.reply(ClientMessage::GetInputDevices { seat: Some(seat) })?,
        GetInputDevices { devices }
    );
    tassert!(on_seat.contains(&mouse));
    tassert!(!on_seat.contains(&kb));
    cfg.send_msg(ClientMessage::SetSeat { device: kb, seat })?;
    tassert!(kb_data.seat.is_some());
    cfg.send_msg(ClientMessage::SetSeat {
        device: kb,
        seat: Seat(9999),
    })?;
    tassert!(kb_data.seat.is_some());
    cfg.send_msg(ClientMessage::SetSeat {
        device: missing,
        seat,
    })?;

    let seats = tresponse!(cfg.reply(ClientMessage::GetSeats)?, GetSeats { seats });
    tassert!(seats.contains(&seat));

    cfg.send_msg(ClientMessage::GrabKb { kb, grab: true })?;
    cfg.send_msg(ClientMessage::GrabKb { kb, grab: false })?;

    cfg.send_msg(ClientMessage::SetLeftHanded {
        device: missing,
        left_handed: true,
    })?;
    cfg.send_msg(ClientMessage::SetAccelProfile {
        device: missing,
        profile: ACCEL_PROFILE_FLAT,
    })?;
    cfg.send_msg(ClientMessage::SetAccelSpeed {
        device: missing,
        speed: 1.0,
    })?;
    cfg.send_msg(ClientMessage::SetTransformMatrix {
        device: missing,
        matrix: [[1.0, 0.0], [0.0, 1.0]],
    })?;
    cfg.send_msg(ClientMessage::SetCalibrationMatrix {
        device: missing,
        matrix: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
    })?;
    cfg.send_msg(ClientMessage::SetPxPerWheelScroll {
        device: missing,
        px: 1.0,
    })?;
    cfg.send_msg(ClientMessage::SetPxScrollMultiplier {
        device: missing,
        mul: 1.0,
    })?;
    cfg.send_msg(ClientMessage::SetTapEnabled {
        device: missing,
        enabled: true,
    })?;
    cfg.send_msg(ClientMessage::SetDragEnabled {
        device: missing,
        enabled: true,
    })?;
    cfg.send_msg(ClientMessage::SetDragLockEnabled {
        device: missing,
        enabled: true,
    })?;
    cfg.send_msg(ClientMessage::SetNaturalScrollingEnabled {
        device: missing,
        enabled: true,
    })?;
    cfg.send_msg(ClientMessage::SetScrollButtonLock {
        device: missing,
        enabled: true,
    })?;
    cfg.send_msg(ClientMessage::SetDisableWhileTyping {
        device: missing,
        enabled: true,
    })?;
    cfg.send_msg(ClientMessage::SetMiddleButtonEmulationEnabled {
        device: missing,
        enabled: true,
    })?;
    cfg.send_msg(ClientMessage::SetClickMethod {
        device: missing,
        method: CLICK_METHOD_NONE,
    })?;
    cfg.send_msg(ClientMessage::SetScrollMethod {
        device: missing,
        method: SCROLL_METHOD_EDGE,
    })?;
    cfg.send_msg(ClientMessage::SetScrollButton {
        device: missing,
        button: InputEventCode(0),
    })?;
    cfg.send_msg(ClientMessage::HasCapability {
        device: missing,
        cap: CAP_POINTER,
    })?;
    cfg.send_msg(ClientMessage::GetDeviceName { device: missing })?;
    cfg.send_msg(ClientMessage::GetInputDeviceSyspath { device: missing })?;
    cfg.send_msg(ClientMessage::GetInputDeviceDevnode { device: missing })?;
    cfg.send_msg(ClientMessage::SetInputDeviceConnector {
        input_device: missing,
        connector,
    })?;
    cfg.send_msg(ClientMessage::RemoveInputMapping {
        input_device: missing,
    })?;
    cfg.send_msg(ClientMessage::DeviceSetKeymap {
        device: missing,
        keymap: Keymap::INVALID,
    })?;
    cfg.send_msg(ClientMessage::GrabKb {
        kb: missing,
        grab: true,
    })?;

    Ok(())
}
