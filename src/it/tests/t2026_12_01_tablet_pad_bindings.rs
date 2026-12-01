use crate::ifs::wl_seat::tablet::PadButtonState;
use crate::ifs::wl_seat::tablet::TabletRingEventSource;
use crate::ifs::wl_seat::tablet::TabletStripEventSource;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let full = client.get_tablet_seat(&seat.seat);
    let no_tablet = client.get_tablet_seat(&seat.seat);
    let no_pad = client.get_tablet_seat(&seat.seat);
    let partial = client.get_tablet_seat(&seat.seat);
    client.sync().await;

    let tablet = run.backend.create_tablet("tablet");
    run.state.idle().await;
    let pad = run.backend.create_tablet_pad("pad", tablet.init.group);
    client.sync().await;

    for ts in [&full, &no_tablet, &no_pad, &partial] {
        tassert_eq!(ts.tablets.borrow().len(), 1);
        tassert_eq!(ts.pads.borrow().len(), 1);
    }
    let full_pad = full.pads.borrow()[0].clone();
    let no_tablet_pad = no_tablet.pads.borrow()[0].clone();
    let partial_pad = partial.pads.borrow()[0].clone();
    let full_g1 = full_pad.group(1);
    let no_tablet_g1 = no_tablet_pad.group(1);
    let partial_g0 = partial_pad.group(0);
    let partial_g1 = partial_pad.group(1);

    client.send_zwp_tablet_v2_destroy(no_tablet.tablets.borrow()[0].id);
    no_pad.pads.borrow()[0].destroy();
    partial_g0.destroy();
    partial_g1.ring(0).destroy();
    partial_g1.strip(0).destroy();
    partial_g1.dial(0).destroy();
    client.sync().await;

    let win = client.create_window().await?;
    {
        let full_enter = full_pad.enter.expect()?;
        let no_tablet_enter = no_tablet_pad.enter.expect()?;
        let partial_enter = partial_pad.enter.expect()?;
        win.map2().await?;
        client.sync().await;
        tassert_eq!(full_enter.next()?.surface, win.surface.id);
        full_enter.none()?;
        no_tablet_enter.none()?;
        tassert_eq!(partial_enter.next()?.surface, win.surface.id);
        partial_enter.none()?;
    }

    {
        let full_button = full_pad.button.expect()?;
        let no_tablet_button = no_tablet_pad.button.expect()?;
        let partial_button = partial_pad.button.expect()?;
        pad.button(2, PadButtonState::Pressed);
        pad.button(2, PadButtonState::Released);
        client.sync().await;
        for button in [&full_button, &partial_button] {
            let ev = button.next()?;
            tassert_eq!(ev.button, 2);
            tassert_eq!(ev.state, 1);
            let ev = button.next()?;
            tassert_eq!(ev.button, 2);
            tassert_eq!(ev.state, 0);
            button.none()?;
        }
        no_tablet_button.none()?;
    }

    pad.mode_switch(0, 1);
    pad.mode_switch(1, 0);
    client.sync().await;

    {
        let full_ring = full_g1.ring(0).frame.expect()?;
        let full_strip = full_g1.strip(0).frame.expect()?;
        let full_dial = full_g1.dial(0).frame.expect()?;
        let no_tablet_ring = no_tablet_g1.ring(0).frame.expect()?;
        let no_tablet_strip = no_tablet_g1.strip(0).frame.expect()?;
        let no_tablet_dial = no_tablet_g1.dial(0).frame.expect()?;
        let partial_ring0 = partial_g0.ring(0).frame.expect()?;
        let partial_strip0 = partial_g0.strip(0).frame.expect()?;
        let partial_dial0 = partial_g0.dial(0).frame.expect()?;
        pad.ring(1, Some(TabletRingEventSource::Finger), Some(30.0));
        pad.strip(1, Some(TabletStripEventSource::Finger), Some(0.75));
        pad.dial(1, 120);
        pad.ring(0, None, None);
        pad.strip(0, None, None);
        pad.dial(0, -120);
        client.sync().await;
        full_ring.next()?;
        full_ring.none()?;
        full_strip.next()?;
        full_strip.none()?;
        full_dial.next()?;
        full_dial.none()?;
        no_tablet_ring.next()?;
        no_tablet_ring.none()?;
        no_tablet_strip.none()?;
        no_tablet_dial.next()?;
        no_tablet_dial.none()?;
        partial_ring0.next()?;
        partial_ring0.none()?;
        partial_strip0.next()?;
        partial_strip0.none()?;
        partial_dial0.next()?;
        partial_dial0.none()?;
    }

    let win2 = client.create_window().await?;
    {
        let full_leave = full_pad.leave.expect()?;
        let no_tablet_leave = no_tablet_pad.leave.expect()?;
        let partial_leave = partial_pad.leave.expect()?;
        win2.map2().await?;
        client.sync().await;
        tassert_eq!(full_leave.next()?.surface, win.surface.id);
        full_leave.none()?;
        tassert_eq!(partial_leave.next()?.surface, win.surface.id);
        partial_leave.none()?;
        no_tablet_leave.none()?;
    }

    Ok(())
}
