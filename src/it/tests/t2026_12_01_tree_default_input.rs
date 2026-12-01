use crate::backend::InputDeviceId;
use crate::evdev::input_event_codes::InputEventCode;
use crate::fixed::Fixed;
use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::wl_seat::tablet::PadButtonState;
use crate::ifs::wl_seat::tablet::TabletPadGroupInit;
use crate::ifs::wl_seat::tablet::TabletPadInit;
use crate::ifs::wl_seat::tablet::TabletRingEventSource;
use crate::ifs::wl_seat::tablet::TabletStripEventSource;
use crate::ifs::wl_seat::tablet::TabletToolType;
use crate::ifs::wl_seat::tablet::ToolButtonState;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

const EMPTY: (i32, i32) = (50, 300);

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat_id = ds.seat.id();
    run.cfg.show_workspace(seat_id, "1")?;
    run.sync().await;
    let ws = ds.output.workspace2()?;
    let keyboard_node = || ds.seat.get_keyboard_node().node_id();
    let pointer_node = || ds.seat.pointer_node().map(|n| n.node_id());

    let tablet = run.backend.create_tablet("tablet");
    run.state.idle().await;
    run.cfg.set_input_device_seat(tablet.common.id, seat_id)?;
    run.state.idle().await;
    let tool = tablet.add_tool(TabletToolType::Pen, vec![]);
    run.state.idle().await;

    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let win = client.create_window().await?;
    win.map2().await?;
    win.set_floating(true);
    client.sync().await;
    let float = win.tl.float_parent()?;
    float.set_position(Rect::new_sized(200, 150, 300, 200).unwrap());
    client.sync().await;
    let (win_x, win_y) = win.tl.server.node_absolute_position(LiveTL).center();

    let output = ds.output.node_id();
    tassert_eq!(run.state.node_at(EMPTY.0, EMPTY.1).node.node_id(), output);
    ds.seat.focus_node(ws.clone());
    ds.move_to(EMPTY.0, EMPTY.1);
    client.sync().await;
    tassert_eq!(keyboard_node(), ws.node_id());
    tassert_eq!(pointer_node(), Some(output));

    let modifiers = seat.kb.modifiers.expect()?;
    let buttons = seat.pointer.button.expect()?;

    {
        let _shift = ds.kb.press(InputEventCode::KEY_LEFTSHIFT.raw());
        client.sync().await;
    }
    client.sync().await;
    ds.mouse.swipe_begin(3);
    ds.mouse
        .swipe_update(Fixed::from_int(5), Fixed::from_int(-7));
    ds.mouse.swipe_end(false);
    ds.mouse.pinch_begin(2);
    ds.mouse.pinch_update(
        Fixed::from_int(1),
        Fixed::from_int(2),
        Fixed::from_f64(1.5),
        Fixed::from_int(10),
    );
    ds.mouse.pinch_end(true);
    ds.mouse.hold_begin(4);
    ds.mouse.hold_end(false);
    client.sync().await;
    modifiers.none()?;
    tassert_eq!(keyboard_node(), ws.node_id());
    tassert_eq!(pointer_node(), Some(output));

    let (tx, ty) = (Fixed::from_int(EMPTY.0), Fixed::from_int(EMPTY.1));
    let now = run.state.now_usec();
    ds.seat.touch_down_at(now, 0, tx, ty);
    ds.seat.touch_motion_at(now, 0, tx + Fixed::from_int(5), ty);
    ds.seat.touch_frame(now);
    ds.seat.touch_up(now, 0);
    ds.seat.touch_frame(now);
    ds.seat.touch_down_at(now, 1, tx, ty);
    ds.seat.touch_frame(now);
    ds.seat.touch_cancel(now, 1);
    client.sync().await;
    tassert_eq!(keyboard_node(), ws.node_id());

    run.cfg.set_window_management_enabled(seat_id, true)?;
    client.sync().await;
    ds.move_to(EMPTY.0, EMPTY.1);
    client.sync().await;
    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    tassert_eq!(float.node_state[LiveTL].position.get().x1(), 200);
    run.cfg.set_window_management_enabled(seat_id, false)?;
    client.sync().await;
    buttons.none()?;

    tool.move_to_abs(EMPTY.0 as f64, EMPTY.1 as f64);
    client.sync().await;
    tool.move_to_abs(EMPTY.0 as f64 + 5.0, EMPTY.1 as f64 + 5.0);
    client.sync().await;
    let stylus = InputEventCode::BTN_STYLUS.raw();
    tool.button(stylus, ToolButtonState::Pressed);
    tool.button(stylus, ToolButtonState::Released);
    client.sync().await;
    tassert_eq!(keyboard_node(), ws.node_id());

    let pad = run.state.tablet_pad_ids.next();
    let pad_dev: InputDeviceId = run.state.input_device_ids.next();
    ds.seat.tablet_add_tablet_pad(
        pad_dev,
        &TabletPadInit {
            id: pad,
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
        },
    );
    let now = run.state.now_usec();
    ds.seat
        .tablet_event_pad_button(pad, now, 0, PadButtonState::Pressed);
    ds.seat
        .tablet_event_pad_button(pad, now, 0, PadButtonState::Released);
    ds.seat.tablet_event_pad_mode_switch(pad, now, 0, 1);
    ds.seat
        .tablet_event_pad_ring(pad, 0, Some(TabletRingEventSource::Finger), Some(90.0), now);
    ds.seat
        .tablet_event_pad_strip(pad, 0, Some(TabletStripEventSource::Finger), Some(0.5), now);
    ds.seat.tablet_event_pad_dial(pad, 0, 120, now);
    ds.seat
        .tablet_event_pad_button(pad, now, 1, PadButtonState::Pressed);
    ds.seat.tablet_remove_tablet_pad(pad);
    client.sync().await;
    tassert_eq!(keyboard_node(), ws.node_id());

    drop(buttons);
    let button = seat.pointer.button.expect()?;
    ds.move_to(win_x, win_y);
    client.sync().await;
    tassert_eq!(pointer_node(), Some(win.surface.server.node_id()));
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    let dev = client.get_data_device(&seat.seat);
    let src = client.create_data_source();
    src.set_actions(1);
    dev.start_drag(&src, &win.surface, None, button.next()?.serial);
    client.sync().await;
    ds.move_to(EMPTY.0, EMPTY.1);
    client.sync().await;
    ds.move_to(EMPTY.0 + 10, EMPTY.1 + 10);
    client.sync().await;
    tassert_eq!(
        run.state.node_at(EMPTY.0 + 10, EMPTY.1 + 10).node.node_id(),
        output,
    );
    drop(click);
    client.sync().await;

    Ok(())
}
