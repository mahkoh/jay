use crate::backend::InputEvent;
use crate::fixed::Fixed;
use crate::ifs::wl_seat::tablet::PadButtonState;
use crate::ifs::wl_seat::tablet::TabletRingEventSource;
use crate::ifs::wl_seat::tablet::TabletStripEventSource;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::time::usec_to_msec;
use crate::wire::jay_seat_events::*;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat_id = ds.seat.id().raw();

    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let tablet_seat = client.get_tablet_seat(&seat.seat);
    let se = client.seat_events();
    client.sync().await;

    let _other_tablet = run.backend.create_tablet("other-tablet");
    let tablet = run.backend.create_tablet("tablet");
    run.state.idle().await;
    let pad = run.backend.create_tablet_pad("pad", tablet.init.group);
    client.sync().await;
    let dev = pad.common.id.raw();

    tassert_eq!(tablet_seat.tablets.borrow().len(), 2);
    let client_tablet = tablet_seat
        .tablets
        .borrow()
        .iter()
        .find(|t| t.name.borrow().as_deref() == Some("tablet"))
        .cloned()
        .unwrap();

    tassert_eq!(tablet_seat.pads.borrow().len(), 1);
    let client_pad = tablet_seat.pads.borrow()[0].clone();
    tassert!(client_pad.done.get());
    tassert_eq!(
        client_pad.path.borrow().as_deref(),
        Some(pad.init.path.as_str())
    );
    tassert_eq!(client_pad.buttons.get(), Some(pad.init.buttons));
    tassert_eq!(client_pad.groups.borrow().len(), pad.init.groups.len());
    for (idx, init) in pad.init.groups.iter().enumerate() {
        let group = client_pad.group(idx);
        tassert!(group.done.get());
        tassert_eq!(&*group.buttons.borrow(), &init.buttons);
        tassert_eq!(group.modes.get(), Some(init.modes));
        tassert_eq!(group.rings.borrow().len(), init.rings.len());
        tassert_eq!(group.strips.borrow().len(), init.strips.len());
        tassert_eq!(group.dials.borrow().len(), init.dials.len());
    }
    let g0 = client_pad.group(0);
    let g1 = client_pad.group(1);

    let win = client.create_window().await?;
    {
        let enter = client_pad.enter.expect()?;
        win.map2().await?;
        client.sync().await;
        let ev = enter.next()?;
        tassert_eq!(ev.tablet, client_tablet.id);
        tassert_eq!(ev.surface, win.surface.id);
        enter.none()?;
    }

    {
        let button = client_pad.button.expect()?;
        se.none()?;
        pad.button(1, PadButtonState::Pressed);
        client.sync().await;
        let ev = button.next()?;
        tassert_eq!(ev.button, 1);
        tassert_eq!(ev.state, 1);
        button.none()?;
        let sev = se.next::<TabletPadButton>()?;
        tassert_eq!(sev.seat, seat_id);
        tassert_eq!(sev.input_device, dev);
        tassert_eq!(sev.button, 1);
        tassert_eq!(sev.state, 1);
        tassert_eq!(ev.time, usec_to_msec(sev.time_usec));
        se.none()?;
        pad.button(1, PadButtonState::Released);
        client.sync().await;
        let ev = button.next()?;
        tassert_eq!(ev.button, 1);
        tassert_eq!(ev.state, 0);
        button.none()?;
        let sev = se.next::<TabletPadButton>()?;
        tassert_eq!(sev.button, 1);
        tassert_eq!(sev.state, 0);
        se.none()?;
    }

    {
        pad.mode_switch(0, 2);
        client.sync().await;
        let sev = se.next::<TabletPadModeSwitch>()?;
        tassert_eq!(sev.seat, seat_id);
        tassert_eq!(sev.input_device, dev);
        tassert_eq!(sev.group, 0);
        tassert_eq!(sev.mode, 2);
        se.none()?;

        pad.mode_switch(0, 2);
        client.sync().await;
        se.none()?;

        pad.mode_switch(9, 1);
        client.sync().await;
        se.none()?;

        pad.mode_switch(1, 0);
        client.sync().await;
        let sev = se.next::<TabletPadModeSwitch>()?;
        tassert_eq!(sev.group, 1);
        tassert_eq!(sev.mode, 0);
        se.none()?;
    }

    {
        let r0 = g0.ring(0);
        let r1 = g1.ring(0);
        let source0 = r0.source.expect()?;
        let angle0 = r0.angle.expect()?;
        let stop0 = r0.stop.expect()?;
        let frame0 = r0.frame.expect()?;
        let source1 = r1.source.expect()?;
        let angle1 = r1.angle.expect()?;
        let stop1 = r1.stop.expect()?;
        let frame1 = r1.frame.expect()?;

        pad.ring(0, Some(TabletRingEventSource::Finger), Some(90.5));
        client.sync().await;
        tassert_eq!(source0.next()?.source, 1);
        tassert_eq!(angle0.next()?.degrees, Fixed::from_f64(90.5));
        stop0.none()?;
        let ev = frame0.next()?;
        tassert_eq!(se.next::<TabletPadRingSource>()?.source, 0);
        tassert_eq!(se.next::<TabletPadRingAngle>()?.degrees, 90.5);
        let sev = se.next::<TabletPadRingFrame>()?;
        tassert_eq!(sev.seat, seat_id);
        tassert_eq!(sev.input_device, dev);
        tassert_eq!(sev.ring, 0);
        tassert_eq!(ev.time, usec_to_msec(sev.time_usec));

        pad.ring(1, None, None);
        client.sync().await;
        source1.none()?;
        angle1.none()?;
        stop1.next()?;
        frame1.next()?;
        se.next::<TabletPadRingStop>()?;
        tassert_eq!(se.next::<TabletPadRingFrame>()?.ring, 1);

        pad.ring(5, None, Some(1.0));
        client.sync().await;
        tassert_eq!(se.next::<TabletPadRingAngle>()?.degrees, 1.0);
        tassert_eq!(se.next::<TabletPadRingFrame>()?.ring, 5);

        for e in [&source0, &source1] {
            e.none()?;
        }
        for e in [&angle0, &angle1] {
            e.none()?;
        }
        for e in [&stop0, &stop1] {
            e.none()?;
        }
        for e in [&frame0, &frame1] {
            e.none()?;
        }
        se.none()?;
    }

    {
        let s0 = g0.strip(0);
        let s1 = g1.strip(0);
        let source0 = s0.source.expect()?;
        let position0 = s0.position.expect()?;
        let stop0 = s0.stop.expect()?;
        let frame0 = s0.frame.expect()?;
        let source1 = s1.source.expect()?;
        let position1 = s1.position.expect()?;
        let stop1 = s1.stop.expect()?;
        let frame1 = s1.frame.expect()?;

        pad.strip(0, Some(TabletStripEventSource::Finger), Some(0.25));
        client.sync().await;
        tassert_eq!(source0.next()?.source, 1);
        tassert_eq!(position0.next()?.position, 16383);
        stop0.none()?;
        let ev = frame0.next()?;
        tassert_eq!(se.next::<TabletPadStripSource>()?.source, 0);
        tassert_eq!(se.next::<TabletPadStripPosition>()?.position, 0.25);
        let sev = se.next::<TabletPadStripFrame>()?;
        tassert_eq!(sev.seat, seat_id);
        tassert_eq!(sev.input_device, dev);
        tassert_eq!(sev.strip, 0);
        tassert_eq!(ev.time, usec_to_msec(sev.time_usec));

        pad.strip(1, None, None);
        client.sync().await;
        source1.none()?;
        position1.none()?;
        stop1.next()?;
        frame1.next()?;
        se.next::<TabletPadStripStop>()?;
        tassert_eq!(se.next::<TabletPadStripFrame>()?.strip, 1);

        pad.strip(5, None, Some(1.0));
        client.sync().await;
        tassert_eq!(se.next::<TabletPadStripPosition>()?.position, 1.0);
        tassert_eq!(se.next::<TabletPadStripFrame>()?.strip, 5);

        for e in [&source0, &source1] {
            e.none()?;
        }
        for e in [&position0, &position1] {
            e.none()?;
        }
        for e in [&stop0, &stop1] {
            e.none()?;
        }
        for e in [&frame0, &frame1] {
            e.none()?;
        }
        se.none()?;
    }

    {
        let d0 = g0.dial(0);
        let d1 = g1.dial(0);
        let delta0 = d0.delta.expect()?;
        let frame0 = d0.frame.expect()?;
        let delta1 = d1.delta.expect()?;
        let frame1 = d1.frame.expect()?;

        pad.dial(0, 120);
        client.sync().await;
        tassert_eq!(delta0.next()?.value120, 120);
        let ev = frame0.next()?;
        tassert_eq!(se.next::<TabletPadDialDelta>()?.value120, 120);
        let sev = se.next::<TabletPadDialFrame>()?;
        tassert_eq!(sev.seat, seat_id);
        tassert_eq!(sev.input_device, dev);
        tassert_eq!(sev.dial, 0);
        tassert_eq!(ev.time, usec_to_msec(sev.time_usec));

        pad.dial(1, -240);
        client.sync().await;
        tassert_eq!(delta1.next()?.value120, -240);
        frame1.next()?;
        tassert_eq!(se.next::<TabletPadDialDelta>()?.value120, -240);
        tassert_eq!(se.next::<TabletPadDialFrame>()?.dial, 1);

        pad.dial(5, 1);
        client.sync().await;
        tassert_eq!(se.next::<TabletPadDialDelta>()?.value120, 1);
        tassert_eq!(se.next::<TabletPadDialFrame>()?.dial, 5);

        delta0.none()?;
        frame0.none()?;
        delta1.none()?;
        frame1.none()?;
        se.none()?;
    }

    {
        let unknown = run.state.tablet_pad_ids.next();
        let button = client_pad.button.expect()?;
        let ring = g0.ring(0).frame.expect()?;
        let strip = g0.strip(0).frame.expect()?;
        let dial = g0.dial(0).frame.expect()?;
        let time_usec = pad.now_usec();
        pad.event(InputEvent::TabletPadButton {
            time_usec,
            id: unknown,
            button: 0,
            state: PadButtonState::Pressed,
        });
        pad.event(InputEvent::TabletPadModeSwitch {
            time_usec,
            pad: unknown,
            group: 0,
            mode: 1,
        });
        pad.event(InputEvent::TabletPadRing {
            time_usec,
            pad: unknown,
            ring: 0,
            source: None,
            angle: Some(1.0),
        });
        pad.event(InputEvent::TabletPadStrip {
            time_usec,
            pad: unknown,
            strip: 0,
            source: None,
            position: Some(1.0),
        });
        pad.event(InputEvent::TabletPadDial {
            time_usec,
            pad: unknown,
            dial: 0,
            value120: 1,
        });
        client.sync().await;
        button.none()?;
        ring.none()?;
        strip.none()?;
        dial.none()?;
        se.none()?;
    }

    let win2 = client.create_window().await?;
    {
        let leave = client_pad.leave.expect()?;
        let enter = client_pad.enter.expect()?;
        win2.map2().await?;
        client.sync().await;
        tassert_eq!(leave.next()?.surface, win.surface.id);
        leave.none()?;
        let ev = enter.next()?;
        tassert_eq!(ev.tablet, client_tablet.id);
        tassert_eq!(ev.surface, win2.surface.id);
        enter.none()?;
    }

    {
        let leave = client_pad.leave.expect()?;
        tassert!(!client_pad.removed.get());
        pad.remove();
        client.sync().await;
        tassert_eq!(leave.next()?.surface, win2.surface.id);
        leave.none()?;
        tassert!(client_pad.removed.get());
        tassert!(!client_tablet.removed.get());
    }

    Ok(())
}
