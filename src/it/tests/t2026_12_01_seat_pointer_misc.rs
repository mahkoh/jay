use crate::backend::AxisSource;
use crate::backend::InputDeviceCapability;
use crate::backend::InputEvent;
use crate::backend::ScrollAxis;
use crate::fixed::Fixed;
use crate::ifs::wl_seat::CursorPositionType;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_pointer_constraints::LIFETIME_ONESHOT;
use crate::it::test_ifs::test_pointer_constraints::LIFETIME_PERSISTENT;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::input::JcWarpTarget;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;

    let client = run.create_client()?;
    let v5 = client.get_default_seat2(5).await?;
    let v11 = client.get_default_seat2(11).await?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    w1.map().await?;
    client.sync().await;

    let r1 = w1.surface.server.buffer_abs_pos[LiveTL].get();
    let r2 = w2.surface.server.buffer_abs_pos[LiveTL].get();
    let (cx1, cy1) = r1.center();
    let (cx2, cy2) = r2.center();
    ds.move_to(cx1, cy1);
    client.sync().await;

    let dev = run
        .backend
        .create_input_device("hires", &[InputDeviceCapability::Pointer], None);
    client.sync().await;
    dev.send(InputEvent::ConnectorPosition {
        time_usec: dev.now(),
        connector: run.state.connector_ids.next(),
        x: Fixed::from_int(1),
        y: Fixed::from_int(1),
    });
    client.sync().await;
    tassert_eq!(seat.pointer_cursor().position_int(), (cx1, cy1));
    let hires5 = v5.pointer.axis.expect()?;
    dev.send(InputEvent::AxisSource {
        source: AxisSource::Wheel,
    });
    dev.send(InputEvent::Axis120 {
        dist: 60,
        axis: ScrollAxis::Vertical,
        inverted: false,
    });
    dev.send(InputEvent::AxisFrame {
        time_usec: dev.now(),
    });
    client.sync().await;
    tassert!(hires5.next().is_ok());
    drop(hires5);
    dev.remove();
    client.sync().await;

    let axis5 = v5.pointer.axis.expect()?;
    let axis11 = v11.pointer.axis_value120.expect()?;
    ds.mouse.scroll(1);
    client.sync().await;
    tassert!(axis5.next().is_ok());
    tassert_eq!(axis11.next()?.value120, 120);

    seat.set_focus_follows_mouse(false);
    seat.focus_toplevel(w2.tl.server.clone());
    client.sync().await;
    let motions = v11.pointer.motion.expect()?;
    run.cfg
        .warp_mouse_to_focus_target(seat.id(), JcWarpTarget::Output)?;
    run.cfg
        .warp_mouse_to_focus_target(seat.id(), JcWarpTarget::Window)?;
    client.sync().await;
    tassert_eq!(
        seat.pointer_cursor().position_int(),
        w2.tl.server.node_absolute_position(LiveTL).center()
    );
    let warps = v11.pointer.warp.expect()?;
    let (wx, wy) = w2.tl.server.node_absolute_position(LiveTL).center();
    run.cfg
        .warp_mouse_to_focus_target(seat.id(), JcWarpTarget::Window)?;
    seat.motion_event_abs(
        run.state.now_usec(),
        Fixed::from_int(wx + 3),
        Fixed::from_int(wy + 4),
        CursorPositionType::Warp,
    );
    client.sync().await;
    let ev = warps.next()?;
    tassert_eq!(
        (ev.surface_x.round_down(), ev.surface_y.round_down()),
        (wx + 3 - r2.x1(), wy + 4 - r2.y1())
    );
    tassert!(motions.next().is_err());
    drop(warps);
    drop(motions);

    ds.move_to(cx1, cy1);
    client.sync().await;
    let lp = client.lock_pointer(&w1.surface, &v11.pointer, None, LIFETIME_PERSISTENT);
    let locked = lp.locked.expect()?;
    let unlocked = lp.unlocked.expect()?;
    client.sync().await;
    locked.next().with_context(|| "initial lock")?;
    seat.disable_pointer_constraint();
    client.sync().await;
    unlocked.next().with_context(|| "unlock after disable")?;
    seat.disable_pointer_constraint();
    ds.mouse.rel(5.0, 5.0);
    client.sync().await;
    locked.none()?;
    ds.move_to(cx2, cy2);
    client.sync().await;
    ds.move_to(cx1, cy1);
    client.sync().await;
    locked.next().with_context(|| "relock after enter")?;
    ds.move_to(cx2, cy2);
    client.sync().await;
    tassert_eq!(seat.pointer_cursor().position_int(), (cx1, cy1));
    seat.disable_pointer_constraint();
    client.sync().await;
    unlocked.next()?;
    ds.move_to(cx2, cy2);
    client.sync().await;
    tassert_eq!(seat.pointer_cursor().position_int(), (cx2, cy2));
    lp.destroy();
    client.sync().await;

    ds.move_to(cx1, cy1);
    client.sync().await;
    let lp = client.lock_pointer(&w1.surface, &v11.pointer, None, LIFETIME_ONESHOT);
    let locked = lp.locked.expect()?;
    client.sync().await;
    locked.next().with_context(|| "oneshot lock")?;
    seat.disable_pointer_constraint();
    client.sync().await;
    ds.move_to(cx2, cy2);
    ds.move_to(cx1, cy1);
    client.sync().await;
    tassert!(locked.next().is_err());
    lp.destroy();
    drop(locked);
    ds.move_to(2, 2);
    client.sync().await;
    let lp = client.lock_pointer(&w1.surface, &v11.pointer, None, LIFETIME_PERSISTENT);
    let locked = lp.locked.expect()?;
    client.sync().await;
    tassert!(locked.next().is_err());
    lp.destroy();
    client.sync().await;

    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;
    let (x3, y3) = w3.tl.server.node_absolute_position(LiveTL).center();
    ds.move_to(x3, y3);
    client.sync().await;
    let swipe = client.get_swipe_gesture(&v11.pointer);
    client.sync().await;
    let begins = swipe.begin.expect()?;
    ds.mouse.swipe_begin(3);
    client.sync().await;
    tassert_eq!(begins.next()?.surface, w3.surface.id);
    w3.tl.core.destroy();
    client.sync().await;
    ds.mouse
        .swipe_update(Fixed::from_int(1), Fixed::from_int(1));
    ds.mouse.swipe_end(false);
    client.sync().await;

    Ok(())
}
