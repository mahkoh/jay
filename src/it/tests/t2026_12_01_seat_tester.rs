use crate::backend::AxisSource;
use crate::backend::InputDeviceCapability;
use crate::backend::InputEvent;
use crate::backend::ScrollAxis;
use crate::fixed::Fixed;
use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::wl_seat::tablet::PadButtonState;
use crate::ifs::wl_seat::tablet::TabletPadGroupInit;
use crate::ifs::wl_seat::tablet::TabletPadInit;
use crate::ifs::wl_seat::tablet::TabletRingEventSource;
use crate::ifs::wl_seat::tablet::TabletStripEventSource;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_seat_events::TestSeatEventsExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::input::SwitchEvent;
use std::rc::Rc;

testcase!();

const KEY_A: u32 = 30;
const KEY_LEFTSHIFT: u32 = 42;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let client = run.create_client()?;
    let tester = client.create_seat_events();
    let win = client.create_window().await?;
    win.map2().await?;
    client.sync().await;

    let rel = tester.pointer_rel.expect()?;
    let abs = tester.pointer_abs.expect()?;
    ds.move_to(100, 100);
    ds.mouse.abs(&ds.connector, 200.0, 150.0);
    client.sync().await;
    let ev = rel.next().with_context(|| "pointer_rel")?;
    tassert_eq!(ev.seat, ds.seat.id().raw());
    tassert_eq!((ev.x.round_down(), ev.y.round_down()), (100, 100));
    let ev = abs.next().with_context(|| "pointer_abs")?;
    tassert_eq!((ev.x.round_down(), ev.y.round_down()), (200, 150));

    let dev = run.backend.create_input_device(
        "multi",
        &[
            InputDeviceCapability::Pointer,
            InputDeviceCapability::Switch,
            InputDeviceCapability::Gesture,
        ],
        None,
    );
    client.sync().await;
    dev.send(InputEvent::MotionAbsolute {
        time_usec: dev.now(),
        x_normed: 0.5,
        y_normed: 0.25,
    });
    client.sync().await;
    let ev = abs.next().with_context(|| "absolute motion")?;
    tassert_eq!((ev.x.round_down(), ev.y.round_down()), (400, 150));
    tassert_eq!(ds.seat.pointer_cursor().position_int(), (400, 150));

    let buttons = tester.button.expect()?;
    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    let ev = buttons.next().with_context(|| "button press")?;
    tassert_eq!((ev.button, ev.state), (BTN_LEFT, 1));
    let ev = buttons.next().with_context(|| "button release")?;
    tassert_eq!((ev.button, ev.state), (BTN_LEFT, 0));

    let frames = tester.axis_frame.expect()?;
    let px = tester.axis_px.expect()?;
    let stops = tester.axis_stop.expect()?;
    let v120 = tester.axis_120.expect()?;
    let sources = tester.axis_source.expect()?;
    ds.mouse.scroll(2);
    client.sync().await;
    tassert!(frames.next().is_ok());
    tassert_eq!(v120.next()?.dist, 240);
    tassert_eq!(sources.next()?.source, AxisSource::Wheel as u32);
    tassert_eq!(px.next()?.dist, Fixed::from_f64(30.0));

    let data = match run.state.input_device_handlers.borrow().get(&dev.common.id) {
        Some(d) => d.data.clone(),
        None => bail!("device has no handler"),
    };
    data.set_px_scroll_multiplier(&run.state, 2.0);
    tassert_eq!(data.px_scroll_multiplier.get(), Some(2.0));
    dev.send(InputEvent::AxisSource {
        source: AxisSource::Finger,
    });
    dev.send(InputEvent::AxisPx {
        dist: 10.0,
        axis: ScrollAxis::Horizontal,
        inverted: false,
    });
    dev.send(InputEvent::AxisStop {
        axis: ScrollAxis::Vertical,
    });
    dev.send(InputEvent::AxisFrame {
        time_usec: dev.now(),
    });
    client.sync().await;
    tassert!(frames.next().is_ok());
    let ev = px.next().with_context(|| "multiplied px")?;
    tassert_eq!(ev.dist, Fixed::from_f64(20.0));
    tassert_eq!(ev.axis, ScrollAxis::Horizontal as u32);
    tassert_eq!(stops.next()?.axis, ScrollAxis::Vertical as u32);
    data.set_px_scroll_multiplier(&run.state, 1.0);
    tassert_eq!(data.px_scroll_multiplier.get(), None);

    let swipe_begin = tester.swipe_begin.expect()?;
    let swipe_update = tester.swipe_update.expect()?;
    let swipe_end = tester.swipe_end.expect()?;
    let pinch_begin = tester.pinch_begin.expect()?;
    let pinch_update = tester.pinch_update.expect()?;
    let pinch_end = tester.pinch_end.expect()?;
    let hold_begin = tester.hold_begin.expect()?;
    let hold_end = tester.hold_end.expect()?;
    ds.mouse.swipe_begin(3);
    ds.mouse
        .swipe_update(Fixed::from_int(1), Fixed::from_int(2));
    ds.mouse.swipe_end(true);
    ds.mouse.pinch_begin(2);
    ds.mouse.pinch_update(
        Fixed::from_int(3),
        Fixed::from_int(4),
        Fixed::from_int(2),
        Fixed::from_int(5),
    );
    ds.mouse.pinch_end(false);
    ds.mouse.hold_begin(4);
    ds.mouse.hold_end(true);
    client.sync().await;
    tassert_eq!(swipe_begin.next()?.fingers, 3);
    let ev = swipe_update.next()?;
    tassert_eq!((ev.dx, ev.dy), (Fixed::from_int(1), Fixed::from_int(2)));
    tassert_eq!(swipe_end.next()?.cancelled, 1);
    tassert_eq!(pinch_begin.next()?.fingers, 2);
    let ev = pinch_update.next()?;
    tassert_eq!(
        (ev.scale, ev.rotation),
        (Fixed::from_int(2), Fixed::from_int(5))
    );
    tassert_eq!(pinch_end.next()?.cancelled, 0);
    tassert_eq!(hold_begin.next()?.fingers, 4);
    tassert_eq!(hold_end.next()?.cancelled, 1);

    let switches = tester.switch_event.expect()?;
    dev.send(InputEvent::SwitchEvent {
        time_usec: dev.now(),
        event: SwitchEvent::LidClosed,
    });
    client.sync().await;
    let ev = switches.next().with_context(|| "switch event")?;
    tassert_eq!(ev.event, SwitchEvent::LidClosed as u32);
    tassert_eq!(ev.input_device, dev.common.id.raw());

    let keys = tester.key.expect()?;
    let mods = tester.modifiers.expect()?;
    let shift = ds.kb.press(KEY_LEFTSHIFT);
    let a = ds.kb.press(KEY_A);
    drop(a);
    drop(shift);
    client.sync().await;
    tassert_eq!(keys.next()?.key, KEY_LEFTSHIFT);
    let ev = keys.next()?;
    tassert_eq!((ev.key, ev.state), (KEY_A, 1));
    let ev = keys.next()?;
    tassert_eq!((ev.key, ev.state), (KEY_A, 0));
    tassert_eq!(keys.next()?.key, KEY_LEFTSHIFT);
    tassert_ne!(mods.next()?.modifiers, 0);
    tassert_eq!(mods.next()?.modifiers, 0);

    let tablet = run.backend.create_tablet("pad-tablet");
    let pad = run.backend.create_input_device(
        "pad",
        &[InputDeviceCapability::TabletPad],
        Some(TabletPadInit {
            id: run.state.tablet_pad_ids.next(),
            group: tablet.init.group,
            path: "/dev/input/pad".to_string(),
            buttons: 2,
            strips: 1,
            rings: 1,
            dials: 1,
            groups: vec![TabletPadGroupInit {
                buttons: vec![0, 1],
                rings: vec![0],
                strips: vec![0],
                dials: vec![0],
                modes: 2,
                mode: 0,
            }],
        }),
    );
    client.sync().await;
    let Some(pad_init) = pad.tablet_pad.clone() else {
        bail!("pad has no init");
    };
    let pad_buttons = tester.tablet_pad_button.expect()?;
    let pad_modes = tester.tablet_pad_mode_switch.expect()?;
    let pad_rings = tester.tablet_pad_ring_frame.expect()?;
    let pad_strips = tester.tablet_pad_strip_frame.expect()?;
    let pad_dials = tester.tablet_pad_dial_frame.expect()?;
    pad.send(InputEvent::TabletPadButton {
        time_usec: pad.now(),
        id: pad_init.id,
        button: 1,
        state: PadButtonState::Pressed,
    });
    pad.send(InputEvent::TabletPadButton {
        time_usec: pad.now(),
        id: pad_init.id,
        button: 1,
        state: PadButtonState::Released,
    });
    pad.send(InputEvent::TabletPadModeSwitch {
        time_usec: pad.now(),
        pad: pad_init.id,
        group: 0,
        mode: 1,
    });
    pad.send(InputEvent::TabletPadRing {
        time_usec: pad.now(),
        pad: pad_init.id,
        ring: 0,
        source: Some(TabletRingEventSource::Finger),
        angle: Some(90.0),
    });
    pad.send(InputEvent::TabletPadStrip {
        time_usec: pad.now(),
        pad: pad_init.id,
        strip: 0,
        source: Some(TabletStripEventSource::Finger),
        position: Some(0.5),
    });
    pad.send(InputEvent::TabletPadDial {
        time_usec: pad.now(),
        pad: pad_init.id,
        dial: 0,
        value120: 120,
    });
    client.sync().await;
    tassert_eq!(pad_buttons.next()?.button, 1);
    tassert_eq!(pad_buttons.next()?.button, 1);
    tassert_eq!(pad_modes.next()?.mode, 1);
    tassert!(pad_rings.next().is_ok());
    tassert!(pad_strips.next().is_ok());
    tassert!(pad_dials.next().is_ok());

    let other = run.get_seat("pad-other")?;
    run.cfg.set_input_device_seat(pad.common.id, other.id())?;
    client.sync().await;
    pad.send(InputEvent::TabletPadButton {
        time_usec: pad.now(),
        id: pad_init.id,
        button: 0,
        state: PadButtonState::Pressed,
    });
    client.sync().await;
    tassert_eq!(pad_buttons.next()?.seat, other.id().raw());
    run.cfg.set_input_device_seat(pad.common.id, ds.seat.id())?;
    client.sync().await;

    let w2 = client.create_window().await?;
    w2.map2().await?;
    ds.seat.focus_toplevel(w2.tl.server.clone());
    client.sync().await;
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        w2.surface.server.node_id()
    );
    let (x, y) = win.tl.server.node_absolute_position(LiveTL).center();
    ds.move_to(x, y);
    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        win.surface.server.node_id()
    );
    win.tl.core.destroy();
    client.sync().await;
    pad.remove();
    tablet.remove();
    dev.remove();
    client.sync().await;

    Ok(())
}
