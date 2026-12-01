use crate::fixed::Fixed;
use crate::ifs::wl_seat::tablet::PadButtonState;
use crate::ifs::wl_seat::tablet::TabletPadGroupInit;
use crate::ifs::wl_seat::tablet::TabletPadInit;
use crate::ifs::wl_seat::tablet::TabletRingEventSource;
use crate::ifs::wl_seat::tablet::TabletStripEventSource;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_window::TestWindow;
use crate::it::testrun::DefaultSetup;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let client = run.create_client()?;
    let win1 = client.create_window().await?;
    win1.map2().await?;
    let win2 = client.create_window().await?;
    win2.map2().await?;
    client.sync().await;
    tassert!(is_focused(&ds, &win2));

    test_touch(&run, &ds, &win1, &win2).await?;
    test_pad(&run, &ds, &win1, &win2).await?;
    tassert!(run.state.clients.get(client.id).is_ok());
    Ok(())
}

fn is_focused(ds: &DefaultSetup, win: &TestWindow) -> bool {
    ds.seat
        .get_keyboard_node()
        .node_into_surface()
        .is_some_and(|s| s.id == win.surface.id)
}

fn center(win: &TestWindow) -> (Fixed, Fixed) {
    let (x, y) = win.tl.server.node_absolute_position(LiveTL).center();
    (Fixed::from_int(x), Fixed::from_int(y))
}

async fn test_touch(
    run: &Rc<TestRun>,
    ds: &DefaultSetup,
    win1: &TestWindow,
    win2: &TestWindow,
) -> TestResult {
    let seat = &ds.seat;
    let now = run.state.now_usec();
    let (x, y) = center(win1);
    seat.touch_down_at(now, 0, x, y);
    seat.touch_frame(now);
    run.sync().await;
    tassert!(is_focused(ds, win1));
    seat.touch_motion_at(now, 0, x + Fixed::from_int(1), y + Fixed::from_int(1));
    seat.touch_frame(now);
    seat.touch_up(now, 0);
    seat.touch_frame(now);
    run.sync().await;

    let (x, y) = center(win2);
    seat.touch_down_at(now, 1, x, y);
    seat.touch_frame(now);
    run.sync().await;
    tassert!(is_focused(ds, win2));
    seat.touch_cancel(now, 1);
    seat.touch_frame(now);
    run.sync().await;
    tassert!(win2.surface.server.node_visible(LiveTL));
    Ok(())
}

async fn test_pad(
    run: &Rc<TestRun>,
    ds: &DefaultSetup,
    win1: &TestWindow,
    win2: &TestWindow,
) -> TestResult {
    let tablet = run.backend.create_tablet("surface-pad-tablet");
    run.cfg
        .set_input_device_seat(tablet.common.id, ds.seat.id())?;
    run.sync().await;

    let pad_id = run.state.tablet_pad_ids.next();
    let init = TabletPadInit {
        id: pad_id,
        group: tablet.init.group,
        path: "/dev/input/surface-pad".to_string(),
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
    };
    let seat = &ds.seat;
    seat.tablet_add_tablet_pad(run.state.input_device_ids.next(), &init);
    run.sync().await;

    let now = run.state.now_usec();
    seat.tablet_event_pad_button(pad_id, now, 0, PadButtonState::Pressed);
    seat.tablet_event_pad_button(pad_id, now, 0, PadButtonState::Released);
    seat.tablet_event_pad_mode_switch(pad_id, now, 0, 1);
    seat.tablet_event_pad_ring(
        pad_id,
        0,
        Some(TabletRingEventSource::Finger),
        Some(90.0),
        now,
    );
    seat.tablet_event_pad_strip(
        pad_id,
        0,
        Some(TabletStripEventSource::Finger),
        Some(0.5),
        now,
    );
    seat.tablet_event_pad_dial(pad_id, 0, 120, now);
    run.sync().await;

    let (x, y) = center(win1);
    seat.touch_down_at(now, 2, x, y);
    seat.touch_up(now, 2);
    seat.touch_frame(now);
    run.sync().await;
    tassert!(is_focused(ds, win1));
    tassert!(!is_focused(ds, win2));

    seat.tablet_remove_tablet_pad(pad_id);
    run.sync().await;
    Ok(())
}
