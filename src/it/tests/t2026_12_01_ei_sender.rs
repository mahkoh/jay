use crate::ei::ei_ifs::ei_seat::EI_CAP_ALL;
use crate::ei::ei_ifs::ei_seat::EI_CAP_BUTTON;
use crate::ei::ei_ifs::ei_seat::EI_CAP_KEYBOARD;
use crate::ei::ei_ifs::ei_seat::EI_CAP_TOUCHSCREEN;
use crate::fixed::Fixed;
use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::wl_seat::POINTER;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ei_client::EI_CONTEXT_RECEIVER;
use crate::it::test_utils::test_ei_client::EI_CONTEXT_SENDER;
use crate::it::test_utils::test_ei_client::TestEiClient;
use crate::it::test_utils::test_ei_client::TestEiDevice;
use crate::it::test_utils::test_ei_client::TestEiSeat;
use crate::it::testrun::TestRun;
use crate::wire_ei::EiButtonId;
use crate::wire_ei::EiKeyboardId;
use crate::wire_ei::EiPointerAbsoluteId;
use crate::wire_ei::EiPointerId;
use crate::wire_ei::EiScrollId;
use crate::wire_ei::EiTouchscreenId;
use crate::wire_ei::ei_button;
use crate::wire_ei::ei_connection;
use crate::wire_ei::ei_device;
use crate::wire_ei::ei_keyboard;
use crate::wire_ei::ei_pointer;
use crate::wire_ei::ei_pointer_absolute;
use crate::wire_ei::ei_scroll;
use crate::wire_ei::ei_seat;
use crate::wire_ei::ei_touchscreen;
use std::rc::Rc;

testcase!();

const KEY_A: u32 = 30;
const KEY_LEFTSHIFT: u32 = 42;
const TOUCH: u32 = 4;

async fn bound(
    run: &Rc<TestRun>,
    context: u32,
) -> TestResult<(TestEiClient, TestEiSeat, TestEiDevice)> {
    let mut c = TestEiClient::connect(run, context).await?;
    c.roundtrip().await?;
    let seat = c.expect_seat()?;
    c.bind(&seat, EI_CAP_ALL);
    c.roundtrip().await?;
    let dev = c.expect_device(&seat)?;
    c.none()?;
    Ok((c, seat, dev))
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let wl = run.create_client()?;
    let wl_seat = wl.get_default_seat().await?;
    wl.sync().await;
    tassert_eq!(wl_seat.seat.caps.get() & TOUCH, 0);

    let (mut r, _r_seat, r_dev) = bound(&run, EI_CONTEXT_RECEIVER).await?;
    let (mut s, s_seat, mut s_dev) = bound(&run, EI_CONTEXT_SENDER).await?;

    wl.sync().await;
    tassert_eq!(wl_seat.seat.caps.get() & TOUCH, TOUCH);

    tassert_eq!(s_dev.start_emulating, None);
    tassert!(s_dev.keymap.is_some());
    tassert!(s_dev.modifiers.is_some());

    let r_pointer: EiPointerId = r_dev.get("ei_pointer")?;
    let r_pointer_abs: EiPointerAbsoluteId = r_dev.get("ei_pointer_absolute")?;
    let r_scroll: EiScrollId = r_dev.get("ei_scroll")?;
    let r_button: EiButtonId = r_dev.get("ei_button")?;
    let r_keyboard: EiKeyboardId = r_dev.get("ei_keyboard")?;
    let r_touch: EiTouchscreenId = r_dev.get("ei_touchscreen")?;

    let s_pointer: EiPointerId = s_dev.get("ei_pointer")?;
    let s_pointer_abs: EiPointerAbsoluteId = s_dev.get("ei_pointer_absolute")?;
    let s_scroll: EiScrollId = s_dev.get("ei_scroll")?;
    let s_button: EiButtonId = s_dev.get("ei_button")?;
    let s_keyboard: EiKeyboardId = s_dev.get("ei_keyboard")?;
    let s_touch: EiTouchscreenId = s_dev.get("ei_touchscreen")?;

    let mut timestamp = 1000;
    macro_rules! frame {
        () => {{
            timestamp += 1;
            s.send(ei_device::ClientFrame {
                self_id: s_dev.id,
                last_serial: 0,
                timestamp,
            });
            s.roundtrip().await?;
            r.roundtrip().await?;
        }};
    }
    macro_rules! r_frame {
        () => {{
            let ev = r.next_ev_of::<ei_device::ServerFrame>(r_dev.id, ei_device::SERVER_FRAME)?;
            tassert_eq!(ev.timestamp, timestamp);
        }};
    }

    s.send(ei_device::ClientStartEmulating {
        self_id: s_dev.id,
        last_serial: 0,
        sequence: 1,
    });

    let (x0, y0) = ds.seat.pointer_cursor().position();
    s.send(ei_pointer::ClientMotionRelative {
        self_id: s_pointer,
        x: 3.0,
        y: 4.0,
    });
    frame!();
    tassert_eq!(
        ds.seat.pointer_cursor().position(),
        (x0 + Fixed::from_int(3), y0 + Fixed::from_int(4))
    );
    {
        let ev = r.next_ev_of::<ei_pointer::ServerMotionRelative>(
            r_pointer,
            ei_pointer::SERVER_MOTION_RELATIVE,
        )?;
        tassert_eq!((ev.x, ev.y), (3.0, 4.0));
        r_frame!();
    }
    r.none()?;

    s.send(ei_pointer_absolute::ClientMotionAbsolute {
        self_id: s_pointer_abs,
        x: 50.0,
        y: 60.0,
    });
    frame!();
    tassert_eq!(
        ds.seat.pointer_cursor().position(),
        (Fixed::from_int(50), Fixed::from_int(60))
    );
    {
        let ev = r.next_ev_of::<ei_pointer_absolute::ServerMotionAbsolute>(
            r_pointer_abs,
            ei_pointer_absolute::SERVER_MOTION_ABSOLUTE,
        )?;
        tassert_eq!((ev.x, ev.y), (50.0, 60.0));
        r_frame!();
    }
    r.none()?;

    for state in [1, 0] {
        s.send(ei_button::ClientButton {
            self_id: s_button,
            button: BTN_LEFT,
            state,
        });
        frame!();
        let ev = r.next_ev_of::<ei_button::ServerButton>(r_button, ei_button::SERVER_BUTTON)?;
        tassert_eq!((ev.button, ev.state), (BTN_LEFT, state));
        r_frame!();
        r.none()?;
    }

    for state in [1, 0] {
        s.send(ei_keyboard::ClientKey {
            self_id: s_keyboard,
            key: KEY_A,
            state,
        });
        frame!();
        let ev = r.next_ev_of::<ei_keyboard::ServerKey>(r_keyboard, ei_keyboard::SERVER_KEY)?;
        tassert_eq!((ev.key, ev.state), (KEY_A, state));
        r_frame!();
        r.none()?;
    }
    s.none()?;

    for state in [1, 0] {
        s.send(ei_keyboard::ClientKey {
            self_id: s_keyboard,
            key: KEY_LEFTSHIFT,
            state,
        });
        frame!();
        let ev = r.next_ev_of::<ei_keyboard::ServerKey>(r_keyboard, ei_keyboard::SERVER_KEY)?;
        tassert_eq!((ev.key, ev.state), (KEY_LEFTSHIFT, state));
        r_frame!();
        let ev = r.next_ev_of::<ei_keyboard::Modifiers>(r_keyboard, ei_keyboard::MODIFIERS)?;
        tassert_eq!(ev.depressed, state);
        r.none()?;
        let ev = s.next_ev_of::<ei_keyboard::Modifiers>(s_keyboard, ei_keyboard::MODIFIERS)?;
        tassert_eq!(ev.depressed, state);
        s.none()?;
    }

    s.send(ei_scroll::ClientScroll {
        self_id: s_scroll,
        x: 1.5,
        y: 2.5,
    });
    s.send(ei_scroll::ClientScrollDiscrete {
        self_id: s_scroll,
        x: 120,
        y: -240,
    });
    s.send(ei_scroll::ClientScrollStop {
        self_id: s_scroll,
        x: 1,
        y: 0,
        is_cancel: 0,
    });
    frame!();
    {
        let ev = r.next_ev_of::<ei_scroll::ServerScroll>(r_scroll, ei_scroll::SERVER_SCROLL)?;
        tassert_eq!((ev.x, ev.y), (15.0, -30.0));
        let ev = r.next_ev_of::<ei_scroll::ServerScrollDiscrete>(
            r_scroll,
            ei_scroll::SERVER_SCROLL_DISCRETE,
        )?;
        tassert_eq!((ev.x, ev.y), (120, -240));
        let ev =
            r.next_ev_of::<ei_scroll::ServerScrollStop>(r_scroll, ei_scroll::SERVER_SCROLL_STOP)?;
        tassert_eq!((ev.x, ev.y, ev.is_cancel), (1, 0, 0));
        r_frame!();
    }
    r.none()?;

    s.send(ei_scroll::ClientScroll {
        self_id: s_scroll,
        x: 1.5,
        y: 2.5,
    });
    frame!();
    {
        let ev = r.next_ev_of::<ei_scroll::ServerScroll>(r_scroll, ei_scroll::SERVER_SCROLL)?;
        tassert_eq!((ev.x, ev.y), (1.5, 2.5));
        let ev = r.next_ev_of::<ei_scroll::ServerScrollDiscrete>(
            r_scroll,
            ei_scroll::SERVER_SCROLL_DISCRETE,
        )?;
        tassert_eq!((ev.x, ev.y), (0, 0));
        let ev =
            r.next_ev_of::<ei_scroll::ServerScrollStop>(r_scroll, ei_scroll::SERVER_SCROLL_STOP)?;
        tassert_eq!((ev.x, ev.y), (0, 0));
        r_frame!();
    }
    r.none()?;

    s.send(ei_scroll::ClientScrollStop {
        self_id: s_scroll,
        x: 0,
        y: 0,
        is_cancel: 0,
    });
    frame!();
    r.none()?;

    s.send(ei_touchscreen::ClientDown {
        self_id: s_touch,
        touchid: 1,
        x: 10.0,
        y: 20.0,
    });
    frame!();
    {
        let ev =
            r.next_ev_of::<ei_touchscreen::ServerDown>(r_touch, ei_touchscreen::SERVER_DOWN)?;
        tassert_eq!((ev.touchid, ev.x, ev.y), (1, 10.0, 20.0));
        r_frame!();
    }
    r.none()?;

    for (x, y) in [(11.0, 21.0), (12.0, 22.0)] {
        s.send(ei_touchscreen::ClientMotion {
            self_id: s_touch,
            touchid: 1,
            x,
            y,
        });
    }
    frame!();
    {
        let ev =
            r.next_ev_of::<ei_touchscreen::ServerMotion>(r_touch, ei_touchscreen::SERVER_MOTION)?;
        tassert_eq!((ev.touchid, ev.x, ev.y), (1, 12.0, 22.0));
        r_frame!();
    }
    r.none()?;

    for _ in 0..2 {
        s.send(ei_touchscreen::ClientUp {
            self_id: s_touch,
            touchid: 1,
        });
    }
    frame!();
    {
        let ev = r.next_ev_of::<ei_touchscreen::ServerUp>(r_touch, ei_touchscreen::SERVER_UP)?;
        tassert_eq!(ev.touchid, 1);
        r_frame!();
    }
    r.none()?;

    for (x, y) in [(30.0, 40.0), (31.0, 41.0)] {
        s.send(ei_touchscreen::ClientDown {
            self_id: s_touch,
            touchid: 2,
            x,
            y,
        });
    }
    frame!();
    {
        let ev =
            r.next_ev_of::<ei_touchscreen::ServerDown>(r_touch, ei_touchscreen::SERVER_DOWN)?;
        tassert_eq!((ev.touchid, ev.x, ev.y), (2, 31.0, 41.0));
        r_frame!();
    }
    s.send(ei_touchscreen::ClientUp {
        self_id: s_touch,
        touchid: 2,
    });
    frame!();
    r.next_ev_of::<ei_touchscreen::ServerUp>(r_touch, ei_touchscreen::SERVER_UP)?;
    r_frame!();
    r.none()?;

    s.send(ei_device::ClientStopEmulating {
        self_id: s_dev.id,
        last_serial: 0,
    });
    s.roundtrip().await?;
    s.none()?;

    s.send(ei_pointer::Release { self_id: s_pointer });
    s.send(ei_pointer_absolute::Release {
        self_id: s_pointer_abs,
    });
    s.send(ei_scroll::Release { self_id: s_scroll });
    s.send(ei_button::Release { self_id: s_button });
    s.send(ei_keyboard::Release {
        self_id: s_keyboard,
    });
    s.send(ei_touchscreen::Release { self_id: s_touch });
    s.roundtrip().await?;
    for interface in &s_dev.interfaces {
        s.expect_destroyed(interface.id)?;
    }
    s.none()?;
    for name in [
        "ei_pointer",
        "ei_pointer_absolute",
        "ei_scroll",
        "ei_button",
        "ei_keyboard",
        "ei_touchscreen",
    ] {
        s_dev.forget(name);
    }

    s.send(ei_pointer::ClientMotionRelative {
        self_id: s_pointer,
        x: 1.0,
        y: 1.0,
    });
    s.roundtrip().await?;
    {
        let ev = s.next_ev_of::<ei_connection::InvalidObject>(
            s.connection,
            ei_connection::INVALID_OBJECT,
        )?;
        tassert_eq!(ev.invalid_id, s_pointer.into());
    }
    s.none()?;

    s.send(ei_device::Release { self_id: s_dev.id });
    s.roundtrip().await?;
    s.expect_device_destroyed(&s_dev)?;
    s.none()?;

    s.send(ei_seat::Release { self_id: s_seat.id });
    s.flush().await?;
    for _ in 0..2 {
        let msg = s.recv().await?;
        s.events.push_back(msg);
    }
    s.expect_destroyed(s_seat.id)?;
    s.expect_destroyed(s_dev.id)?;
    let explanation = s.expect_disconnected().await?;
    tassert!(explanation.contains("The object id is unknown"));

    wl.sync().await;
    tassert_eq!(wl_seat.seat.caps.get() & (TOUCH | POINTER), POINTER);

    errors(&run).await?;
    Ok(())
}

async fn errors(run: &Rc<TestRun>) -> TestResult {
    {
        let (mut s, _, dev) = bound(run, EI_CONTEXT_SENDER).await?;
        s.send(ei_button::ClientButton {
            self_id: dev.get("ei_button")?,
            button: BTN_LEFT,
            state: 2,
        });
        s.flush().await?;
        tassert!(
            s.expect_disconnected()
                .await?
                .contains("Invalid button state 2")
        );
    }
    {
        let (mut s, _, dev) = bound(run, EI_CONTEXT_SENDER).await?;
        s.send(ei_keyboard::ClientKey {
            self_id: dev.get("ei_keyboard")?,
            key: KEY_A,
            state: 2,
        });
        s.flush().await?;
        tassert!(
            s.expect_disconnected()
                .await?
                .contains("Invalid key state 2")
        );
    }
    {
        let (mut s, _, dev) = bound(run, EI_CONTEXT_SENDER).await?;
        let touch: EiTouchscreenId = dev.get("ei_touchscreen")?;
        s.send(ei_touchscreen::ClientDown {
            self_id: touch,
            touchid: 3,
            x: 1.0,
            y: 1.0,
        });
        s.send(ei_touchscreen::ClientUp {
            self_id: touch,
            touchid: 3,
        });
        s.flush().await?;
        tassert!(
            s.expect_disconnected()
                .await?
                .contains("Touch frame contains an invalid combination of events")
        );
    }
    {
        let mut s = TestEiClient::connect(run, EI_CONTEXT_SENDER).await?;
        s.roundtrip().await?;
        let seat = s.expect_seat()?;
        s.bind(
            &seat,
            EI_CAP_BUTTON | EI_CAP_KEYBOARD | EI_CAP_TOUCHSCREEN | 1 << 6,
        );
        s.flush().await?;
        tassert!(
            s.expect_disconnected()
                .await?
                .contains("Capabilities 64 are unknown")
        );
    }
    Ok(())
}
