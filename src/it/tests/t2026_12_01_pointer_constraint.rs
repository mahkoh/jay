use crate::fixed::Fixed;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_pointer_constraints::LIFETIME_ONESHOT;
use crate::it::test_ifs::test_pointer_constraints::LIFETIME_PERSISTENT;
use crate::it::testrun::DefaultSetup;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

fn cursor(ds: &DefaultSetup) -> (Fixed, Fixed) {
    ds.seat.pointer_cursor().position()
}

fn pos(x: i32, y: i32) -> (Fixed, Fixed) {
    (Fixed::from_int(x), Fixed::from_int(y))
}

fn move_abs(ds: &DefaultSetup, x: i32, y: i32) {
    let (ox, oy) = ds.output.node_absolute_position(LiveTL).position();
    ds.mouse
        .abs(&ds.connector, (x - ox) as f64, (y - oy) as f64);
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;

    let win = client.create_window().await?;
    win.map2().await?;

    let rect = win.surface.server.buffer_abs_pos[LiveTL].get();
    let (x1, y1) = rect.position();
    let (cx, cy) = rect.center();
    ds.move_to(cx, cy);
    client.sync().await;
    tassert_eq!(cursor(&ds), pos(cx, cy));

    {
        let lp = client.lock_pointer(&win.surface, &seat.pointer, None, LIFETIME_PERSISTENT);
        let locked = lp.locked.expect()?;
        client.sync().await;
        locked.next()?;

        let motion = seat.pointer.motion.expect()?;
        ds.mouse.rel(10.0, 10.0);
        client.sync().await;
        tassert_eq!(cursor(&ds), pos(cx, cy));
        motion.none()?;
        drop(motion);

        lp.set_cursor_position_hint(Fixed::from_int(5), Fixed::from_int(7));
        lp.destroy();
        client.sync().await;
        tassert_eq!(cursor(&ds), pos(x1 + 5, y1 + 7));
    }

    {
        let region = client.create_region().await?;
        region.add(Rect::new(10, 10, 30, 30).unwrap());
        let cp = client.confine_pointer(
            &win.surface,
            &seat.pointer,
            Some(&region),
            LIFETIME_PERSISTENT,
        );
        let confined = cp.confined.expect()?;
        let unconfined = cp.unconfined.expect()?;
        client.sync().await;
        confined.none()?;

        ds.move_to(x1 + 15, y1 + 15);
        client.sync().await;
        tassert_eq!(cursor(&ds), pos(x1 + 15, y1 + 15));
        confined.next()?;

        ds.mouse.rel(100.0, 100.0);
        client.sync().await;
        let (max_x, max_y) = pos(x1 + 30, y1 + 30);
        tassert_eq!(
            cursor(&ds),
            (max_x - Fixed::EPSILON, max_y - Fixed::EPSILON)
        );

        ds.mouse.rel(-100.0, 0.0);
        client.sync().await;
        tassert_eq!(
            cursor(&ds),
            (Fixed::from_int(x1 + 10), max_y - Fixed::EPSILON)
        );
        unconfined.none()?;

        move_abs(&ds, x1 + 5, y1 + 5);
        client.sync().await;
        tassert_eq!(cursor(&ds), pos(x1 + 5, y1 + 5));
        unconfined.next()?;
        confined.none()?;

        ds.move_to(x1 + 20, y1 + 20);
        client.sync().await;
        tassert_eq!(cursor(&ds), pos(x1 + 20, y1 + 20));
        confined.next()?;

        drop(confined);
        drop(unconfined);
        cp.destroy();
        client.sync().await;
    }

    {
        let lp = client.lock_pointer(&win.surface, &seat.pointer, None, LIFETIME_ONESHOT);
        let locked = lp.locked.expect()?;
        let unlocked = lp.unlocked.expect()?;
        client.sync().await;
        locked.next()?;

        move_abs(&ds, cx, cy);
        client.sync().await;
        tassert_eq!(cursor(&ds), pos(cx, cy));
        unlocked.next()?;

        ds.mouse.rel(10.0, 0.0);
        client.sync().await;
        tassert_eq!(cursor(&ds), pos(cx + 10, cy));
        locked.none()?;

        drop(locked);
        drop(unlocked);
        lp.destroy();
        client.sync().await;
    }

    Ok(())
}
