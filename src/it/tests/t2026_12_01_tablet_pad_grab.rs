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

    let client1 = run.create_client()?;
    let seat1 = client1.get_default_seat().await?;
    let ts1 = client1.get_tablet_seat(&seat1.seat);
    let client2 = run.create_client()?;
    let seat2 = client2.get_default_seat().await?;
    let ts2 = client2.get_tablet_seat(&seat2.seat);
    client1.sync().await;

    let tablet = run.backend.create_tablet("tablet");
    run.state.idle().await;
    let pad = run.backend.create_tablet_pad("pad", tablet.init.group);
    client1.sync().await;

    let pad1 = ts1.pads.borrow()[0].clone();
    let pad2 = ts2.pads.borrow()[0].clone();
    let g1 = pad1.group(0);
    let g2 = pad2.group(0);

    let win1 = client1.create_window().await?;
    {
        let enter = pad1.enter.expect()?;
        win1.map2().await?;
        client1.sync().await;
        tassert_eq!(enter.next()?.surface, win1.surface.id);
        enter.none()?;
    }

    let enter1 = pad1.enter.expect()?;
    let leave1 = pad1.leave.expect()?;
    let button1 = pad1.button.expect()?;
    let ring1 = g1.ring(0).frame.expect()?;
    let strip1 = g1.strip(0).frame.expect()?;
    let dial1 = g1.dial(0).frame.expect()?;
    let enter2 = pad2.enter.expect()?;
    let leave2 = pad2.leave.expect()?;
    let button2 = pad2.button.expect()?;
    let ring2 = g2.ring(0).frame.expect()?;
    let strip2 = g2.strip(0).frame.expect()?;
    let dial2 = g2.dial(0).frame.expect()?;

    pad.button(0, PadButtonState::Pressed);
    client1.sync().await;
    tassert_eq!(button1.next()?.state, 1);

    let win2 = client2.create_window().await?;
    win2.map2().await?;
    client2.sync().await;
    enter1.none()?;
    leave1.none()?;
    enter2.none()?;
    leave2.none()?;

    pad.ring(0, Some(TabletRingEventSource::Finger), Some(5.0));
    pad.dial(0, 120);
    pad.strip(0, Some(TabletStripEventSource::Finger), Some(0.5));
    pad.mode_switch(0, 2);
    pad.button(1, PadButtonState::Pressed);
    pad.button(1, PadButtonState::Pressed);
    client1.sync().await;
    ring1.none()?;
    dial1.none()?;
    ring2.next()?;
    ring2.none()?;
    dial2.next()?;
    dial2.none()?;
    strip1.next()?;
    strip1.none()?;
    strip2.none()?;
    let ev = button1.next()?;
    tassert_eq!(ev.button, 1);
    tassert_eq!(ev.state, 1);
    button1.none()?;
    button2.none()?;

    pad.button(0, PadButtonState::Released);
    pad.button(3, PadButtonState::Released);
    client1.sync().await;
    let ev = button1.next()?;
    tassert_eq!(ev.button, 0);
    tassert_eq!(ev.state, 0);
    button1.none()?;
    leave1.none()?;
    enter2.none()?;

    pad.button(1, PadButtonState::Released);
    client1.sync().await;
    let ev = button1.next()?;
    tassert_eq!(ev.button, 1);
    tassert_eq!(ev.state, 0);
    button1.none()?;
    tassert_eq!(leave1.next()?.surface, win1.surface.id);
    leave1.none()?;
    tassert_eq!(enter2.next()?.surface, win2.surface.id);
    enter2.none()?;
    button2.none()?;

    pad.button(2, PadButtonState::Pressed);
    client2.sync().await;
    let ev = button2.next()?;
    tassert_eq!(ev.button, 2);
    tassert_eq!(ev.state, 1);
    button2.none()?;

    tablet.remove();
    client2.sync().await;
    let ev = button2.next()?;
    tassert_eq!(ev.button, 2);
    tassert_eq!(ev.state, 0);
    button2.none()?;
    tassert_eq!(leave2.next()?.surface, win2.surface.id);
    leave2.none()?;

    pad.button(2, PadButtonState::Pressed);
    pad.mode_switch(0, 0);
    pad.ring(0, None, None);
    pad.strip(0, None, None);
    pad.dial(0, 1);
    client2.sync().await;
    button2.none()?;
    ring2.none()?;
    strip2.none()?;
    dial2.none()?;

    pad.remove();
    client2.sync().await;
    tassert!(pad1.removed.get());
    tassert!(pad2.removed.get());

    enter1.none()?;
    leave1.none()?;
    button1.none()?;
    ring1.none()?;
    strip1.none()?;
    dial1.none()?;
    enter2.none()?;
    leave2.none()?;

    Ok(())
}
