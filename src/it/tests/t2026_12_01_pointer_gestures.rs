use crate::fixed::Fixed;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;

    let win = client.create_window().await?;
    win.map2().await?;

    let (x, y) = win.surface.server.node_absolute_position(LiveTL).position();
    ds.move_to(x + 10, y + 10);
    run.state.idle().await;
    client.sync().await;

    let swipe = client.get_swipe_gesture(&seat.pointer);
    let pinch = client.get_pinch_gesture(&seat.pointer);
    let hold = client.get_hold_gesture(&seat.pointer);
    client.sync().await;

    {
        let begin = swipe.begin.expect()?;
        let update = swipe.update.expect()?;
        let end = swipe.end.expect()?;

        ds.mouse.swipe_begin(3);
        ds.mouse
            .swipe_update(Fixed::from_int(5), Fixed::from_int(-7));
        ds.mouse.swipe_end(false);
        run.state.idle().await;
        client.sync().await;

        let ev = begin.next()?;
        tassert_eq!(ev.surface, win.surface.id);
        tassert_eq!(ev.fingers, 3);
        begin.none()?;

        let ev = update.next()?;
        tassert_eq!(ev.dx, Fixed::from_int(5));
        tassert_eq!(ev.dy, Fixed::from_int(-7));
        update.none()?;

        let ev = end.next()?;
        tassert_eq!(ev.cancelled, 0);
        end.none()?;
    }

    {
        let begin = pinch.begin.expect()?;
        let update = pinch.update.expect()?;
        let end = pinch.end.expect()?;

        ds.mouse.pinch_begin(2);
        ds.mouse.pinch_update(
            Fixed::from_int(1),
            Fixed::from_int(2),
            Fixed::from_f64(1.5),
            Fixed::from_int(30),
        );
        ds.mouse.pinch_end(false);
        run.state.idle().await;
        client.sync().await;

        let ev = begin.next()?;
        tassert_eq!(ev.surface, win.surface.id);
        tassert_eq!(ev.fingers, 2);
        begin.none()?;

        let ev = update.next()?;
        tassert_eq!(ev.dx, Fixed::from_int(1));
        tassert_eq!(ev.dy, Fixed::from_int(2));
        tassert_eq!(ev.scale, Fixed::from_f64(1.5));
        tassert_eq!(ev.rotation, Fixed::from_int(30));
        update.none()?;

        let ev = end.next()?;
        tassert_eq!(ev.cancelled, 0);
        end.none()?;
    }

    {
        let begin = hold.begin.expect()?;
        let end = hold.end.expect()?;

        ds.mouse.hold_begin(4);
        ds.mouse.hold_end(true);
        run.state.idle().await;
        client.sync().await;

        let ev = begin.next()?;
        tassert_eq!(ev.surface, win.surface.id);
        tassert_eq!(ev.fingers, 4);
        begin.none()?;

        let ev = end.next()?;
        tassert_eq!(ev.cancelled, 1);
        end.none()?;
    }

    {
        let swipe_begin = swipe.begin.expect()?;
        let hold_begin = hold.begin.expect()?;

        swipe.destroy();
        client.sync().await;

        ds.mouse.swipe_begin(3);
        ds.mouse.swipe_end(false);
        ds.mouse.hold_begin(3);
        ds.mouse.hold_end(false);
        run.state.idle().await;
        client.sync().await;

        swipe_begin.none()?;
        tassert_eq!(hold_begin.next()?.fingers, 3);
    }

    Ok(())
}
