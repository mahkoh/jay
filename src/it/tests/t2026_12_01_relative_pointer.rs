use crate::backend::InputDevice;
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

    let client1 = run.create_client()?;
    let seat1 = client1.get_default_seat().await?;
    let rp1 = client1.get_relative_pointer(&seat1.pointer);
    let win1 = client1.create_window().await?;
    win1.map2().await?;

    let client2 = run.create_client()?;
    let seat2 = client2.get_default_seat().await?;
    let rp2 = client2.get_relative_pointer(&seat2.pointer);
    let win2 = client2.create_window().await?;
    win2.map2().await?;

    let (x1, y1) = win1
        .surface
        .server
        .node_absolute_position(LiveTL)
        .position();
    let (x2, y2) = win2
        .surface
        .server
        .node_absolute_position(LiveTL)
        .position();

    ds.move_to(x1 + 50, y1 + 50);
    run.state.idle().await;

    ds.mouse.set_accel_speed(2.0);
    {
        let motion1 = rp1.relative_motion.expect()?;
        let motion2 = rp2.relative_motion.expect()?;
        ds.mouse.rel(3.0, -2.0);
        run.state.idle().await;
        client1.sync().await;
        client2.sync().await;
        let ev = motion1.next()?;
        tassert_eq!(ev.dx, Fixed::from_int(6));
        tassert_eq!(ev.dy, Fixed::from_int(-4));
        tassert_eq!(ev.dx_unaccel, Fixed::from_int(3));
        tassert_eq!(ev.dy_unaccel, Fixed::from_int(-2));
        motion1.none()?;
        motion2.none()?;
    }
    ds.mouse.set_accel_speed(1.0);

    ds.move_to(x2 + 50, y2 + 50);
    run.state.idle().await;

    {
        let motion1 = rp1.relative_motion.expect()?;
        let motion2 = rp2.relative_motion.expect()?;
        ds.mouse.rel(-1.0, 5.0);
        run.state.idle().await;
        client1.sync().await;
        client2.sync().await;
        let ev = motion2.next()?;
        tassert_eq!(ev.dx, Fixed::from_int(-1));
        tassert_eq!(ev.dy, Fixed::from_int(5));
        tassert_eq!(ev.dx_unaccel, Fixed::from_int(-1));
        tassert_eq!(ev.dy_unaccel, Fixed::from_int(5));
        motion1.none()?;
        motion2.none()?;
    }

    rp1.destroy();
    client1.sync().await;

    ds.move_to(x1 + 50, y1 + 50);
    run.state.idle().await;

    {
        let motion1 = rp1.relative_motion.expect()?;
        let motion2 = rp2.relative_motion.expect()?;
        ds.mouse.rel(2.0, 2.0);
        run.state.idle().await;
        client1.sync().await;
        client2.sync().await;
        motion1.none()?;
        motion2.none()?;
    }

    Ok(())
}
