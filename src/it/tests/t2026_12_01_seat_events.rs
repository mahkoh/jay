use crate::backend::AxisSource as BackendAxisSource;
use crate::backend::ButtonState;
use crate::backend::InputEvent;
use crate::backend::KeyState;
use crate::backend::ScrollAxis;
use crate::evdev::input_event_codes::InputEventCode;
use crate::fixed::Fixed;
use crate::ifs::wl_seat::PX_PER_SCROLL;
use crate::ifs::wl_seat::tablet::PadButtonState;
use crate::ifs::wl_seat::tablet::TabletRingEventSource;
use crate::ifs::wl_seat::tablet::TabletStripEventSource;
use crate::ifs::wl_seat::tablet::TabletTool2dChange;
use crate::ifs::wl_seat::tablet::TabletToolCapability;
use crate::ifs::wl_seat::tablet::TabletToolChanges;
use crate::ifs::wl_seat::tablet::TabletToolInit;
use crate::ifs::wl_seat::tablet::TabletToolPositionChange;
use crate::ifs::wl_seat::tablet::TabletToolType;
use crate::ifs::wl_seat::tablet::TabletToolWheelChange;
use crate::ifs::wl_seat::tablet::ToolButtonState;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_seat_events::TestJaySeatEvents;
use crate::it::test_utils::test_dfs::dfs_read;
use crate::it::testrun::TestRun;
use crate::object::ObjectDebugfs;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::jay_seat_events::*;
use jay_config::input::SwitchEvent as ConfigSwitchEvent;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = ds.seat.id().raw();
    let mouse = &ds.mouse.common;
    let kb = &ds.kb.common;

    let client = run.create_client()?;
    let se = client.seat_events();
    client.sync().await;
    tassert_eq!(run.state.testers.borrow().len(), 1);
    se.none()?;

    {
        let tester = run.state.testers.borrow().get(&(client.id, se.id)).cloned();
        let Some(tester) = tester else {
            bail!("Seat events object is not registered");
        };
        let dir = tester.clone().object_debugfs(&client.client);
        tassert_eq!(dfs_read(&dir, &["object_interface"])?, "jay_seat_events\n");
        tassert_eq!(
            dfs_read(&dir, &["object_version"])?,
            format!("{}\n", tester.version.0),
        );
    }

    {
        kb.event(InputEvent::Key {
            time_usec: 1001,
            key: InputEventCode::KEY_LEFTSHIFT.raw(),
            state: KeyState::Pressed,
        });
        client.sync().await;
        let ev: Key = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, 1001);
        tassert_eq!(ev.key, InputEventCode::KEY_LEFTSHIFT.raw());
        tassert_eq!(ev.state, KeyState::Pressed as u32);
        let ev: Modifiers = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.modifiers, 1);
        tassert_eq!(ev.group, 0);
        se.none()?;

        kb.event(InputEvent::Key {
            time_usec: 1002,
            key: InputEventCode::KEY_LEFTSHIFT.raw(),
            state: KeyState::Released,
        });
        client.sync().await;
        let ev: Key = se.next()?;
        tassert_eq!(ev.time_usec, 1002);
        tassert_eq!(ev.state, KeyState::Released as u32);
        let ev: Modifiers = se.next()?;
        tassert_eq!(ev.modifiers, 0);
        tassert_eq!(ev.group, 0);
        se.none()?;
    }

    {
        mouse.event(InputEvent::ConnectorPosition {
            time_usec: 2001,
            connector: ds.connector.id,
            x: Fixed::from_int(100),
            y: Fixed::from_int(50),
        });
        client.sync().await;
        let ev: PointerAbs = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, 2001);
        tassert_eq!(ev.x, Fixed::from_int(100));
        tassert_eq!(ev.y, Fixed::from_int(50));
        se.none()?;

        mouse.event(InputEvent::Motion {
            time_usec: 2002,
            dx: Fixed::from_int(10),
            dy: Fixed::from_int(5),
            dx_unaccelerated: Fixed::from_int(20),
            dy_unaccelerated: Fixed::from_int(15),
        });
        client.sync().await;
        let ev: PointerRel = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, 2002);
        tassert_eq!(ev.x, Fixed::from_int(110));
        tassert_eq!(ev.y, Fixed::from_int(55));
        tassert_eq!(ev.dx, Fixed::from_int(10));
        tassert_eq!(ev.dy, Fixed::from_int(5));
        tassert_eq!(ev.dx_unaccelerated, Fixed::from_int(20));
        tassert_eq!(ev.dy_unaccelerated, Fixed::from_int(15));
        se.none()?;

        let btn = InputEventCode::BTN_MOUSE.raw();
        mouse.event(InputEvent::Button {
            time_usec: 2003,
            button: btn,
            state: ButtonState::Pressed,
        });
        mouse.event(InputEvent::Button {
            time_usec: 2004,
            button: btn,
            state: ButtonState::Released,
        });
        client.sync().await;
        let ev: Button = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, 2003);
        tassert_eq!(ev.button, btn);
        tassert_eq!(ev.state, ButtonState::Pressed as u32);
        let ev: Button = se.next()?;
        tassert_eq!(ev.time_usec, 2004);
        tassert_eq!(ev.state, ButtonState::Released as u32);
        se.none()?;
    }

    {
        mouse.event(InputEvent::AxisSource {
            source: BackendAxisSource::Wheel,
        });
        mouse.event(InputEvent::Axis120 {
            dist: 120,
            axis: ScrollAxis::Vertical,
            inverted: true,
        });
        mouse.event(InputEvent::AxisPx {
            dist: 3.0,
            axis: ScrollAxis::Horizontal,
            inverted: false,
        });
        mouse.event(InputEvent::AxisStop {
            axis: ScrollAxis::Horizontal,
        });
        mouse.event(InputEvent::AxisFrame { time_usec: 3001 });
        client.sync().await;
        let ev: AxisSource = se.next()?;
        tassert_eq!(ev.source, BackendAxisSource::Wheel as u32);
        let ev: AxisInverted = se.next()?;
        tassert_eq!(ev.axis, ScrollAxis::Horizontal as u32);
        tassert!(!ev.inverted);
        let ev: AxisPx = se.next()?;
        tassert_eq!(ev.axis, ScrollAxis::Horizontal as u32);
        tassert_eq!(ev.dist, Fixed::from_f64(3.0));
        let ev: AxisStop = se.next()?;
        tassert_eq!(ev.axis, ScrollAxis::Horizontal as u32);
        let ev: Axis120 = se.next()?;
        tassert_eq!(ev.axis, ScrollAxis::Vertical as u32);
        tassert_eq!(ev.dist, 120);
        let ev: AxisInverted = se.next()?;
        tassert_eq!(ev.axis, ScrollAxis::Vertical as u32);
        tassert!(ev.inverted);
        let ev: AxisPx = se.next()?;
        tassert_eq!(ev.axis, ScrollAxis::Vertical as u32);
        tassert_eq!(ev.dist, Fixed::from_f64(PX_PER_SCROLL));
        let ev: AxisFrame = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, 3001);
        se.none()?;

        mouse.event(InputEvent::AxisStop {
            axis: ScrollAxis::Vertical,
        });
        mouse.event(InputEvent::AxisFrame { time_usec: 3002 });
        client.sync().await;
        let ev: AxisStop = se.next()?;
        tassert_eq!(ev.axis, ScrollAxis::Vertical as u32);
        let ev: AxisFrame = se.next()?;
        tassert_eq!(ev.time_usec, 3002);
        se.none()?;
    }

    {
        mouse.event(InputEvent::SwipeBegin {
            time_usec: 4001,
            finger_count: 3,
        });
        mouse.event(InputEvent::SwipeUpdate {
            time_usec: 4002,
            dx: Fixed::from_int(1),
            dy: Fixed::from_int(2),
            dx_unaccelerated: Fixed::from_int(3),
            dy_unaccelerated: Fixed::from_int(4),
        });
        mouse.event(InputEvent::SwipeEnd {
            time_usec: 4003,
            cancelled: true,
        });
        client.sync().await;
        let ev: SwipeBegin = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, 4001);
        tassert_eq!(ev.fingers, 3);
        let ev: SwipeUpdate = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, 4002);
        tassert_eq!(ev.dx, Fixed::from_int(1));
        tassert_eq!(ev.dy, Fixed::from_int(2));
        tassert_eq!(ev.dx_unaccelerated, Fixed::from_int(3));
        tassert_eq!(ev.dy_unaccelerated, Fixed::from_int(4));
        let ev: SwipeEnd = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, 4003);
        tassert_eq!(ev.cancelled, 1);
        se.none()?;

        mouse.event(InputEvent::PinchBegin {
            time_usec: 4011,
            finger_count: 2,
        });
        mouse.event(InputEvent::PinchUpdate {
            time_usec: 4012,
            dx: Fixed::from_int(5),
            dy: Fixed::from_int(6),
            dx_unaccelerated: Fixed::from_int(7),
            dy_unaccelerated: Fixed::from_int(8),
            scale: Fixed::from_f64(1.5),
            rotation: Fixed::from_int(45),
        });
        mouse.event(InputEvent::PinchEnd {
            time_usec: 4013,
            cancelled: false,
        });
        client.sync().await;
        let ev: PinchBegin = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, 4011);
        tassert_eq!(ev.fingers, 2);
        let ev: PinchUpdate = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, 4012);
        tassert_eq!(ev.dx, Fixed::from_int(5));
        tassert_eq!(ev.dy, Fixed::from_int(6));
        tassert_eq!(ev.dx_unaccelerated, Fixed::from_int(7));
        tassert_eq!(ev.dy_unaccelerated, Fixed::from_int(8));
        tassert_eq!(ev.scale, Fixed::from_f64(1.5));
        tassert_eq!(ev.rotation, Fixed::from_int(45));
        let ev: PinchEnd = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, 4013);
        tassert_eq!(ev.cancelled, 0);
        se.none()?;

        mouse.event(InputEvent::HoldBegin {
            time_usec: 4021,
            finger_count: 4,
        });
        mouse.event(InputEvent::HoldEnd {
            time_usec: 4022,
            cancelled: true,
        });
        client.sync().await;
        let ev: HoldBegin = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, 4021);
        tassert_eq!(ev.fingers, 4);
        let ev: HoldEnd = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, 4022);
        tassert_eq!(ev.cancelled, 1);
        se.none()?;
    }

    {
        mouse.event(InputEvent::SwitchEvent {
            time_usec: 5001,
            event: ConfigSwitchEvent::LidClosed,
        });
        mouse.event(InputEvent::SwitchEvent {
            time_usec: 5002,
            event: ConfigSwitchEvent::ConvertedToTablet,
        });
        client.sync().await;
        let ev: SwitchEvent = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, 5001);
        tassert_eq!(ev.input_device, mouse.id.raw());
        tassert_eq!(ev.event, ConfigSwitchEvent::LidClosed as u32);
        let ev: SwitchEvent = se.next()?;
        tassert_eq!(ev.time_usec, 5002);
        tassert_eq!(ev.event, ConfigSwitchEvent::ConvertedToTablet as u32);
        se.none()?;
    }

    {
        let extents = run.state.root.node_state[LiveTL].extents.get();
        let pos = |x_normed: f64, y_normed: f64| {
            (
                Fixed::from_f64(extents.x1() as f64 + extents.width() as f64 * x_normed),
                Fixed::from_f64(extents.y1() as f64 + extents.height() as f64 * y_normed),
            )
        };
        mouse.event(InputEvent::TouchDown {
            time_usec: 6001,
            id: 7,
            x_normed: Fixed::from_f64(0.25),
            y_normed: Fixed::from_f64(0.5),
        });
        mouse.event(InputEvent::TouchMotion {
            time_usec: 6002,
            id: 7,
            x_normed: Fixed::from_f64(0.5),
            y_normed: Fixed::from_f64(0.75),
        });
        mouse.event(InputEvent::TouchFrame { time_usec: 6003 });
        mouse.event(InputEvent::TouchUp {
            time_usec: 6004,
            id: 7,
        });
        mouse.event(InputEvent::TouchDown {
            time_usec: 6005,
            id: 8,
            x_normed: Fixed::from_f64(0.5),
            y_normed: Fixed::from_f64(0.5),
        });
        mouse.event(InputEvent::TouchCancel {
            time_usec: 6006,
            id: 8,
        });
        client.sync().await;
        let ev: TouchDown = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, 6001);
        tassert_eq!(ev.id, 7);
        tassert_eq!((ev.x, ev.y), pos(0.25, 0.5));
        let ev: TouchMotion = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, 6002);
        tassert_eq!(ev.id, 7);
        tassert_eq!((ev.x, ev.y), pos(0.5, 0.75));
        let ev: TouchUp = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, 6004);
        tassert_eq!(ev.id, 7);
        let ev: TouchDown = se.next()?;
        tassert_eq!(ev.time_usec, 6005);
        tassert_eq!(ev.id, 8);
        tassert_eq!((ev.x, ev.y), pos(0.5, 0.5));
        let ev: TouchCancel = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, 6006);
        tassert_eq!(ev.id, 8);
        se.none()?;
    }

    test_tablet_tool(&run, &se, seat).await?;
    test_tablet_pad(&run, &se, seat).await?;

    {
        let client2 = run.create_client()?;
        let se2 = client2.seat_events();
        client2.sync().await;
        tassert_eq!(run.state.testers.borrow().len(), 2);

        client.request(Key {
            self_id: se.id,
            seat: 0,
            time_usec: 0,
            key: 0,
            state: 0,
        });
        client.sync().await;
        tassert!(run.state.clients.get(client.id).is_err());
        tassert_eq!(run.state.testers.borrow().len(), 1);
        tassert!(
            run.state
                .testers
                .borrow()
                .contains_key(&(client2.id, se2.id))
        );

        mouse.event(InputEvent::Button {
            time_usec: 7001,
            button: InputEventCode::BTN_RIGHT.raw(),
            state: ButtonState::Pressed,
        });
        mouse.event(InputEvent::Button {
            time_usec: 7002,
            button: InputEventCode::BTN_RIGHT.raw(),
            state: ButtonState::Released,
        });
        client2.sync().await;
        let ev: Button = se2.next()?;
        tassert_eq!(ev.time_usec, 7001);
        let ev: Button = se2.next()?;
        tassert_eq!(ev.time_usec, 7002);
        se2.none()?;

        client2.kill();
        client2.sync().await;
        tassert!(run.state.testers.borrow().is_empty());
    }

    Ok(())
}

async fn test_tablet_tool(run: &Rc<TestRun>, se: &TestJaySeatEvents, seat: u32) -> TestResult {
    let ds_seat = run.get_seat("default")?;
    let tablet = run.backend.create_tablet("seat-events-tablet");
    run.state.idle().await;
    run.cfg
        .set_input_device_seat(tablet.common.id, ds_seat.id())?;
    run.state.idle().await;
    se.events.borrow_mut().clear();
    let dev = tablet.common.id.raw();

    let extents = run.state.root.node_state[LiveTL].extents.get();
    let pos = |x_normed: f64, y_normed: f64| {
        (
            Fixed::from_f64(extents.x1() as f64 + extents.width() as f64 * x_normed),
            Fixed::from_f64(extents.y1() as f64 + extents.height() as f64 * y_normed),
        )
    };
    let move_to = |x: f64, y: f64| {
        Some(TabletTool2dChange {
            x: TabletToolPositionChange { x, dx: 0.0 },
            y: TabletToolPositionChange { x: y, dx: 0.0 },
        })
    };

    let init = TabletToolInit {
        tablet_id: tablet.init.id,
        id: run.state.tablet_tool_ids.next(),
        type_: TabletToolType::Pen,
        hardware_serial: 1,
        hardware_id_wacom: 2,
        capabilities: vec![
            TabletToolCapability::Pressure,
            TabletToolCapability::Distance,
            TabletToolCapability::Tilt,
            TabletToolCapability::Rotation,
            TabletToolCapability::Slider,
            TabletToolCapability::Wheel,
        ],
    };
    let tool = init.id;
    let tool_raw = tool.raw() as u32;
    let check_frame = |time_usec: u64| -> TestResult {
        let ev: TabletToolFrame = se.next()?;
        tassert_eq!(ev.seat, seat);
        tassert_eq!(ev.time_usec, time_usec);
        tassert_eq!(ev.input_device, dev);
        tassert_eq!(ev.tool, tool_raw);
        Ok(())
    };

    tablet.common.event(InputEvent::TabletToolAdded {
        time_usec: 8001,
        init: Box::new(init),
    });
    run.state.idle().await;
    let _: TabletToolProximityIn = se.next()?;
    check_frame(8001)?;
    se.none()?;

    tablet.common.event(InputEvent::TabletToolChanged {
        time_usec: 8002,
        id: tool,
        changes: Box::new(TabletToolChanges {
            pos: move_to(0.25, 0.5),
            ..Default::default()
        }),
    });
    run.state.idle().await;
    let _: TabletToolMotion = se.next()?;
    check_frame(8002)?;
    se.none()?;

    tablet.common.event(InputEvent::TabletToolChanged {
        time_usec: 8003,
        id: tool,
        changes: Box::new(TabletToolChanges {
            down: Some(true),
            pos: move_to(0.5, 0.5),
            pressure: Some(0.25),
            distance: Some(0.125),
            tilt: Some(TabletTool2dChange { x: 10.0, y: -20.0 }),
            rotation: Some(90.0),
            slider: Some(0.5),
            wheel: Some(TabletToolWheelChange {
                degrees: 15.0,
                clicks: 1,
            }),
        }),
    });
    run.state.idle().await;
    let _: TabletToolDown = se.next()?;
    let ev: TabletToolMotion = se.next()?;
    tassert_eq!((ev.x, ev.y), pos(0.25, 0.5));
    let ev: TabletToolPressure = se.next()?;
    tassert_eq!(ev.pressure, 0.25);
    let ev: TabletToolDistance = se.next()?;
    tassert_eq!(ev.distance, 0.125);
    let ev: TabletToolTilt = se.next()?;
    tassert_eq!(ev.tilt_x, 10.0);
    tassert_eq!(ev.tilt_y, -20.0);
    let ev: TabletToolRotation = se.next()?;
    tassert_eq!(ev.degrees, 90.0);
    let ev: TabletToolSlider = se.next()?;
    tassert_eq!(ev.position, 0.5);
    let ev: TabletToolWheel = se.next()?;
    tassert_eq!(ev.degrees, 15.0);
    tassert_eq!(ev.clicks, 1);
    check_frame(8003)?;
    se.none()?;

    tablet.common.event(InputEvent::TabletToolChanged {
        time_usec: 8004,
        id: tool,
        changes: Box::new(TabletToolChanges {
            down: Some(false),
            pos: move_to(0.75, 0.25),
            ..Default::default()
        }),
    });
    run.state.idle().await;
    let _: TabletToolUp = se.next()?;
    let ev: TabletToolMotion = se.next()?;
    tassert_eq!((ev.x, ev.y), pos(0.5, 0.5));
    check_frame(8004)?;
    se.none()?;

    tablet.common.event(InputEvent::TabletToolChanged {
        time_usec: 8005,
        id: tool,
        changes: Default::default(),
    });
    run.state.idle().await;
    check_frame(8005)?;
    se.none()?;

    let stylus = InputEventCode::BTN_STYLUS.raw();
    tablet.common.event(InputEvent::TabletToolButton {
        time_usec: 8006,
        id: tool,
        button: stylus,
        state: ToolButtonState::Pressed,
    });
    tablet.common.event(InputEvent::TabletToolButton {
        time_usec: 8007,
        id: tool,
        button: stylus,
        state: ToolButtonState::Released,
    });
    run.state.idle().await;
    let ev: TabletToolButton = se.next()?;
    tassert_eq!(ev.button, stylus);
    tassert_eq!(ev.state, ToolButtonState::Pressed as u32);
    check_frame(8006)?;
    let ev: TabletToolButton = se.next()?;
    tassert_eq!(ev.button, stylus);
    tassert_eq!(ev.state, ToolButtonState::Released as u32);
    check_frame(8007)?;
    se.none()?;

    tablet.common.event(InputEvent::TabletToolRemoved {
        time_usec: 8008,
        id: tool,
    });
    run.state.idle().await;
    let _: TabletToolProximityOut = se.next()?;
    check_frame(8008)?;
    se.none()?;

    tablet.remove();
    run.state.idle().await;
    se.none()?;
    Ok(())
}

async fn test_tablet_pad(run: &Rc<TestRun>, se: &TestJaySeatEvents, seat: u32) -> TestResult {
    let ds_seat = run.get_seat("default")?;
    let pad = run
        .backend
        .create_tablet_pad("seat-events-pad", run.state.input_device_group_ids.next());
    run.state.idle().await;
    run.cfg.set_input_device_seat(pad.common.id, ds_seat.id())?;
    run.state.idle().await;
    se.events.borrow_mut().clear();
    let dev = pad.common.id.raw();
    let id = pad.init.id;

    pad.common.event(InputEvent::TabletPadModeSwitch {
        time_usec: 9001,
        pad: id,
        group: 0,
        mode: 1,
    });
    pad.common.event(InputEvent::TabletPadModeSwitch {
        time_usec: 9002,
        pad: id,
        group: 0,
        mode: 1,
    });
    pad.common.event(InputEvent::TabletPadModeSwitch {
        time_usec: 9003,
        pad: id,
        group: 9,
        mode: 1,
    });
    run.state.idle().await;
    let ev: TabletPadModeSwitch = se.next()?;
    tassert_eq!(ev.seat, seat);
    tassert_eq!(ev.time_usec, 9001);
    tassert_eq!(ev.input_device, dev);
    tassert_eq!(ev.group, 0);
    tassert_eq!(ev.mode, 1);
    se.none()?;

    pad.common.event(InputEvent::TabletPadButton {
        time_usec: 9011,
        id,
        button: 1,
        state: PadButtonState::Pressed,
    });
    pad.common.event(InputEvent::TabletPadButton {
        time_usec: 9012,
        id,
        button: 1,
        state: PadButtonState::Released,
    });
    run.state.idle().await;
    let ev: TabletPadButton = se.next()?;
    tassert_eq!(ev.seat, seat);
    tassert_eq!(ev.time_usec, 9011);
    tassert_eq!(ev.input_device, dev);
    tassert_eq!(ev.button, 1);
    tassert_eq!(ev.state, PadButtonState::Pressed as u32);
    let ev: TabletPadButton = se.next()?;
    tassert_eq!(ev.time_usec, 9012);
    tassert_eq!(ev.state, PadButtonState::Released as u32);
    se.none()?;

    pad.common.event(InputEvent::TabletPadStrip {
        time_usec: 9021,
        pad: id,
        strip: 0,
        source: Some(TabletStripEventSource::Finger),
        position: Some(0.5),
    });
    pad.common.event(InputEvent::TabletPadStrip {
        time_usec: 9022,
        pad: id,
        strip: 0,
        source: None,
        position: None,
    });
    run.state.idle().await;
    let ev: TabletPadStripSource = se.next()?;
    tassert_eq!(ev.source, TabletStripEventSource::Finger as u32);
    let ev: TabletPadStripPosition = se.next()?;
    tassert_eq!(ev.position, 0.5);
    let ev: TabletPadStripFrame = se.next()?;
    tassert_eq!(ev.seat, seat);
    tassert_eq!(ev.time_usec, 9021);
    tassert_eq!(ev.input_device, dev);
    tassert_eq!(ev.strip, 0);
    let _: TabletPadStripStop = se.next()?;
    let ev: TabletPadStripFrame = se.next()?;
    tassert_eq!(ev.time_usec, 9022);
    se.none()?;

    pad.common.event(InputEvent::TabletPadRing {
        time_usec: 9031,
        pad: id,
        ring: 0,
        source: Some(TabletRingEventSource::Finger),
        angle: Some(90.0),
    });
    pad.common.event(InputEvent::TabletPadRing {
        time_usec: 9032,
        pad: id,
        ring: 0,
        source: None,
        angle: None,
    });
    run.state.idle().await;
    let ev: TabletPadRingSource = se.next()?;
    tassert_eq!(ev.source, TabletRingEventSource::Finger as u32);
    let ev: TabletPadRingAngle = se.next()?;
    tassert_eq!(ev.degrees, 90.0);
    let ev: TabletPadRingFrame = se.next()?;
    tassert_eq!(ev.seat, seat);
    tassert_eq!(ev.time_usec, 9031);
    tassert_eq!(ev.input_device, dev);
    tassert_eq!(ev.ring, 0);
    let _: TabletPadRingStop = se.next()?;
    let ev: TabletPadRingFrame = se.next()?;
    tassert_eq!(ev.time_usec, 9032);
    se.none()?;

    pad.common.event(InputEvent::TabletPadDial {
        time_usec: 9041,
        pad: id,
        dial: 0,
        value120: -120,
    });
    run.state.idle().await;
    let ev: TabletPadDialDelta = se.next()?;
    tassert_eq!(ev.value120, -120);
    let ev: TabletPadDialFrame = se.next()?;
    tassert_eq!(ev.seat, seat);
    tassert_eq!(ev.time_usec, 9041);
    tassert_eq!(ev.input_device, dev);
    tassert_eq!(ev.dial, 0);
    se.none()?;

    Ok(())
}
