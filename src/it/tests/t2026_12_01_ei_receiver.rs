use crate::ei::ei_ifs::ei_seat::EI_CAP_ALL;
use crate::fixed::Fixed;
use crate::ifs::wl_seat::BTN_LEFT;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ei_client::EI_CONTEXT_RECEIVER;
use crate::it::test_utils::test_ei_client::EI_CONTEXT_SENDER;
use crate::it::test_utils::test_ei_client::TestEiClient;
use crate::it::test_utils::test_ei_client::TestEiModifiers;
use crate::it::test_utils::test_ei_client::TestEiRegion;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire_ei::EiButtonId;
use crate::wire_ei::EiKeyboardId;
use crate::wire_ei::EiPointerAbsoluteId;
use crate::wire_ei::EiPointerId;
use crate::wire_ei::EiScrollId;
use crate::wire_ei::EiTouchscreenId;
use crate::wire_ei::ei_button;
use crate::wire_ei::ei_device;
use crate::wire_ei::ei_keyboard;
use crate::wire_ei::ei_pointer;
use crate::wire_ei::ei_pointer_absolute;
use crate::wire_ei::ei_scroll;
use crate::wire_ei::ei_touchscreen;
use std::rc::Rc;

testcase!();

const KEY_A: u32 = 30;
const KEY_LEFTSHIFT: u32 = 42;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let mut s = TestEiClient::connect(&run, EI_CONTEXT_SENDER).await?;
    s.roundtrip().await?;
    let s_seat = s.expect_seat()?;
    s.bind(&s_seat, EI_CAP_ALL);
    s.roundtrip().await?;
    let s_dev = s.expect_device(&s_seat)?;
    s.none()?;
    tassert_eq!(s_dev.start_emulating, None);

    let mut empty = TestEiClient::connect(&run, EI_CONTEXT_RECEIVER).await?;
    empty.roundtrip().await?;
    let empty_seat = empty.expect_seat()?;
    empty.bind(&empty_seat, 0);
    empty.roundtrip().await?;
    let empty_dev = empty.expect_device(&empty_seat)?;
    empty.none()?;
    tassert!(empty_dev.interfaces.is_empty());
    tassert!(empty_dev.keymap.is_none());

    let mut c = TestEiClient::connect(&run, EI_CONTEXT_RECEIVER).await?;
    c.roundtrip().await?;
    let seat = c.expect_seat()?;
    c.none()?;
    c.bind(&seat, EI_CAP_ALL);
    c.roundtrip().await?;
    let dev = c.expect_device(&seat)?;
    c.none()?;

    tassert_eq!(dev.version, 2);
    tassert_eq!(dev.device_type, 1);
    tassert_eq!(
        dev.interface_names(),
        [
            "ei_pointer",
            "ei_pointer_absolute",
            "ei_scroll",
            "ei_button",
            "ei_keyboard",
            "ei_touchscreen",
        ]
    );
    for interface in &dev.interfaces {
        tassert_eq!(interface.version, 1);
    }
    let output_rect = ds.output.node_absolute_position(LiveTL);
    tassert_eq!(
        &dev.regions[..],
        &[TestEiRegion {
            mapping_id: Some(ds.output.global.connector.name.to_string()),
            x: output_rect.x1() as u32,
            y: output_rect.y1() as u32,
            width: output_rect.width() as u32,
            height: output_rect.height() as u32,
            scale: 1.0,
        }]
    );
    let Some(keymap) = &dev.keymap else {
        bail!("Receiver did not get a keymap");
    };
    tassert_eq!(keymap.keymap_type, 1);
    tassert!(keymap.read()?.starts_with("xkb_keymap"));
    tassert_eq!(dev.start_emulating, Some(1));
    tassert_eq!(
        &dev.modifiers,
        &Some(TestEiModifiers {
            depressed: 0,
            locked: 0,
            latched: 0,
            group: 0,
        })
    );

    let pointer: EiPointerId = dev.get("ei_pointer")?;
    let pointer_abs: EiPointerAbsoluteId = dev.get("ei_pointer_absolute")?;
    let scroll: EiScrollId = dev.get("ei_scroll")?;
    let button: EiButtonId = dev.get("ei_button")?;
    let keyboard: EiKeyboardId = dev.get("ei_keyboard")?;
    let touch: EiTouchscreenId = dev.get("ei_touchscreen")?;

    macro_rules! frame {
        () => {{
            let ev = c.next_ev_of::<ei_device::ServerFrame>(dev.id, ei_device::SERVER_FRAME)?;
            ev
        }};
    }

    ds.mouse.rel(5.0, 7.0);
    c.roundtrip().await?;
    {
        let ev = c.next_ev_of::<ei_pointer::ServerMotionRelative>(
            pointer,
            ei_pointer::SERVER_MOTION_RELATIVE,
        )?;
        tassert_eq!((ev.x, ev.y), (5.0, 7.0));
        let f1 = frame!();
        tassert!(f1.timestamp > 0);
    }
    c.none()?;

    ds.mouse.abs(&ds.connector, 100.0, 200.0);
    c.roundtrip().await?;
    {
        let ev = c.next_ev_of::<ei_pointer_absolute::ServerMotionAbsolute>(
            pointer_abs,
            ei_pointer_absolute::SERVER_MOTION_ABSOLUTE,
        )?;
        tassert_eq!(
            (ev.x, ev.y),
            (
                output_rect.x1() as f32 + 100.0,
                output_rect.y1() as f32 + 200.0
            )
        );
        frame!();
    }
    c.none()?;

    let click = ds.mouse.click(BTN_LEFT);
    c.roundtrip().await?;
    {
        let ev = c.next_ev_of::<ei_button::ServerButton>(button, ei_button::SERVER_BUTTON)?;
        tassert_eq!((ev.button, ev.state), (BTN_LEFT, 1));
        frame!();
    }
    c.none()?;
    drop(click);
    c.roundtrip().await?;
    {
        let ev = c.next_ev_of::<ei_button::ServerButton>(button, ei_button::SERVER_BUTTON)?;
        tassert_eq!((ev.button, ev.state), (BTN_LEFT, 0));
        frame!();
    }
    c.none()?;

    ds.mouse.scroll(1);
    c.roundtrip().await?;
    {
        let ev = c.next_ev_of::<ei_scroll::ServerScroll>(scroll, ei_scroll::SERVER_SCROLL)?;
        tassert_eq!((ev.x, ev.y), (0.0, 15.0));
        let ev = c.next_ev_of::<ei_scroll::ServerScrollDiscrete>(
            scroll,
            ei_scroll::SERVER_SCROLL_DISCRETE,
        )?;
        tassert_eq!((ev.x, ev.y), (0, 120));
        let ev =
            c.next_ev_of::<ei_scroll::ServerScrollStop>(scroll, ei_scroll::SERVER_SCROLL_STOP)?;
        tassert_eq!((ev.x, ev.y, ev.is_cancel), (0, 0, 0));
        frame!();
    }
    c.none()?;

    ds.mouse.scroll_px(10);
    c.roundtrip().await?;
    {
        let ev = c.next_ev_of::<ei_scroll::ServerScroll>(scroll, ei_scroll::SERVER_SCROLL)?;
        tassert_eq!((ev.x, ev.y), (0.0, 10.0));
        let ev = c.next_ev_of::<ei_scroll::ServerScrollDiscrete>(
            scroll,
            ei_scroll::SERVER_SCROLL_DISCRETE,
        )?;
        tassert_eq!((ev.x, ev.y), (0, 0));
        c.next_ev_of::<ei_scroll::ServerScrollStop>(scroll, ei_scroll::SERVER_SCROLL_STOP)?;
        frame!();
    }
    c.none()?;

    let key = ds.kb.press(KEY_A);
    c.roundtrip().await?;
    {
        let ev = c.next_ev_of::<ei_keyboard::ServerKey>(keyboard, ei_keyboard::SERVER_KEY)?;
        tassert_eq!((ev.key, ev.state), (KEY_A, 1));
        frame!();
    }
    c.none()?;
    drop(key);
    c.roundtrip().await?;
    {
        let ev = c.next_ev_of::<ei_keyboard::ServerKey>(keyboard, ei_keyboard::SERVER_KEY)?;
        tassert_eq!((ev.key, ev.state), (KEY_A, 0));
        frame!();
    }
    c.none()?;

    let shift = ds.kb.press(KEY_LEFTSHIFT);
    c.roundtrip().await?;
    {
        let ev = c.next_ev_of::<ei_keyboard::ServerKey>(keyboard, ei_keyboard::SERVER_KEY)?;
        tassert_eq!((ev.key, ev.state), (KEY_LEFTSHIFT, 1));
        frame!();
        let ev = c.next_ev_of::<ei_keyboard::Modifiers>(keyboard, ei_keyboard::MODIFIERS)?;
        tassert_eq!(
            (ev.depressed, ev.latched, ev.locked, ev.group),
            (1, 0, 0, 0)
        );
    }
    c.none()?;
    drop(shift);
    c.roundtrip().await?;
    {
        let ev = c.next_ev_of::<ei_keyboard::ServerKey>(keyboard, ei_keyboard::SERVER_KEY)?;
        tassert_eq!((ev.key, ev.state), (KEY_LEFTSHIFT, 0));
        frame!();
        let ev = c.next_ev_of::<ei_keyboard::Modifiers>(keyboard, ei_keyboard::MODIFIERS)?;
        tassert_eq!(
            (ev.depressed, ev.latched, ev.locked, ev.group),
            (0, 0, 0, 0)
        );
    }
    c.none()?;

    let now = run.state.now_usec();
    let (x1, y1) = (Fixed::from_int(10), Fixed::from_int(20));
    let (x2, y2) = (Fixed::from_int(11), Fixed::from_int(21));
    ds.seat.touch_down_at(now, 4, x1, y1);
    ds.seat.touch_frame(now);
    ds.seat.touch_motion_at(now, 4, x2, y2);
    ds.seat.touch_frame(now);
    ds.seat.touch_up(now, 4);
    ds.seat.touch_frame(now);
    ds.seat.touch_down_at(now, 5, x1, y1);
    ds.seat.touch_cancel(now, 5);
    ds.seat.touch_frame(now);
    c.roundtrip().await?;
    {
        let ev = c.next_ev_of::<ei_touchscreen::ServerDown>(touch, ei_touchscreen::SERVER_DOWN)?;
        tassert_eq!((ev.touchid, ev.x, ev.y), (4, 10.0, 20.0));
        tassert_eq!(frame!().timestamp, now);
        let ev =
            c.next_ev_of::<ei_touchscreen::ServerMotion>(touch, ei_touchscreen::SERVER_MOTION)?;
        tassert_eq!((ev.touchid, ev.x, ev.y), (4, 11.0, 21.0));
        frame!();
        let ev = c.next_ev_of::<ei_touchscreen::ServerUp>(touch, ei_touchscreen::SERVER_UP)?;
        tassert_eq!(ev.touchid, 4);
        frame!();
        let ev = c.next_ev_of::<ei_touchscreen::ServerDown>(touch, ei_touchscreen::SERVER_DOWN)?;
        tassert_eq!(ev.touchid, 5);
        let ev = c.next_ev_of::<ei_touchscreen::ServerUp>(touch, ei_touchscreen::SERVER_UP)?;
        tassert_eq!(ev.touchid, 5);
        frame!();
    }
    c.none()?;

    empty.roundtrip().await?;
    empty.none()?;

    s.roundtrip().await?;
    let s_keyboard: EiKeyboardId = s_dev.get("ei_keyboard")?;
    for depressed in [1, 0] {
        let ev = s.next_ev_of::<ei_keyboard::Modifiers>(s_keyboard, ei_keyboard::MODIFIERS)?;
        tassert_eq!(ev.depressed, depressed);
    }
    s.none()?;

    c.send(ei_device::ClientFrame {
        self_id: dev.id,
        last_serial: 0,
        timestamp: 0,
    });
    c.flush().await?;
    let explanation = c.expect_disconnected().await?;
    tassert!(explanation.contains("Client tried to invoke a non-existent method"));

    Ok(())
}
