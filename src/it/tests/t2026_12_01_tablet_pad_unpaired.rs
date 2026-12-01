use crate::ifs::wl_seat::tablet::PadButtonState;
use crate::ifs::wl_seat::tablet::TabletRingEventSource;
use crate::ifs::wl_seat::tablet::TabletStripEventSource;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::wire::jay_seat_events::*;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let tablet_seat = client.get_tablet_seat(&seat.seat);
    let se = client.seat_events();
    client.sync().await;

    let win = client.create_window().await?;
    win.map2().await?;

    let _tablet = run.backend.create_tablet("tablet");
    run.state.idle().await;
    let group = run.state.input_device_group_ids.next();
    let pad = run.backend.create_tablet_pad("pad", group);
    client.sync().await;

    tassert_eq!(tablet_seat.pads.borrow().len(), 1);
    let client_pad = tablet_seat.pads.borrow()[0].clone();
    let g0 = client_pad.group(0);

    let enter = client_pad.enter.expect()?;
    let leave = client_pad.leave.expect()?;
    let button = client_pad.button.expect()?;
    let ring = g0.ring(0).frame.expect()?;
    let strip = g0.strip(0).frame.expect()?;
    let dial = g0.dial(0).frame.expect()?;

    let win2 = client.create_window().await?;
    win2.map2().await?;
    client.sync().await;
    se.none()?;

    pad.button(0, PadButtonState::Pressed);
    pad.mode_switch(0, 1);
    pad.ring(0, Some(TabletRingEventSource::Finger), Some(10.0));
    pad.strip(0, Some(TabletStripEventSource::Finger), Some(0.5));
    pad.dial(0, 120);
    pad.button(0, PadButtonState::Released);
    client.sync().await;

    tassert_eq!(se.next::<TabletPadButton>()?.state, 1);
    tassert_eq!(se.next::<TabletPadModeSwitch>()?.mode, 1);
    se.next::<TabletPadRingSource>()?;
    se.next::<TabletPadRingAngle>()?;
    tassert_eq!(se.next::<TabletPadRingFrame>()?.ring, 0);
    se.next::<TabletPadStripSource>()?;
    se.next::<TabletPadStripPosition>()?;
    tassert_eq!(se.next::<TabletPadStripFrame>()?.strip, 0);
    se.next::<TabletPadDialDelta>()?;
    tassert_eq!(se.next::<TabletPadDialFrame>()?.dial, 0);
    tassert_eq!(se.next::<TabletPadButton>()?.state, 0);
    se.none()?;

    pad.mode_switch(0, 1);
    client.sync().await;
    se.none()?;

    tassert!(!client_pad.removed.get());
    pad.remove();
    client.sync().await;
    tassert!(client_pad.removed.get());

    enter.none()?;
    leave.none()?;
    button.none()?;
    ring.none()?;
    strip.none()?;
    dial.none()?;

    Ok(())
}
