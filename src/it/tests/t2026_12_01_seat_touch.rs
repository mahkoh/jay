use crate::backend::InputDeviceCapability;
use crate::backend::InputEvent;
use crate::fixed::Fixed;
use crate::it::test_backend::TestBackendInputDevice;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_seat_events::TestSeatEventsExt;
use crate::it::testrun::TestRun;
use crate::state::DeviceHandlerData;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

const POINTER: u32 = 1;
const KEYBOARD: u32 = 2;
const TOUCH: u32 = 4;

fn handler_data(run: &TestRun, dev: &TestBackendInputDevice) -> TestResult<Rc<DeviceHandlerData>> {
    match run.state.input_device_handlers.borrow().get(&dev.common.id) {
        Some(d) => Ok(d.data.clone()),
        None => bail!("input device has no handler"),
    }
}

fn exact((x, y): (i32, i32)) -> (i32, i32) {
    (x - x % 25, y - y % 75)
}

fn down(dev: &TestBackendInputDevice, id: i32, x: f64, y: f64) {
    dev.send(InputEvent::TouchDown {
        time_usec: dev.now(),
        id,
        x_normed: Fixed::from_f64(x / 800.0),
        y_normed: Fixed::from_f64(y / 600.0),
    });
}

fn motion(dev: &TestBackendInputDevice, id: i32, x: f64, y: f64) {
    dev.send(InputEvent::TouchMotion {
        time_usec: dev.now(),
        id,
        x_normed: Fixed::from_f64(x / 800.0),
        y_normed: Fixed::from_f64(y / 600.0),
    });
}

fn up(dev: &TestBackendInputDevice, id: i32) {
    dev.send(InputEvent::TouchUp {
        time_usec: dev.now(),
        id,
    });
}

fn frame(dev: &TestBackendInputDevice) {
    dev.send(InputEvent::TouchFrame {
        time_usec: dev.now(),
    });
}

fn cancel(dev: &TestBackendInputDevice, id: i32) {
    dev.send(InputEvent::TouchCancel {
        time_usec: dev.now(),
        id,
    });
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let released_seat = client.get_default_seat().await?;
    tassert_eq!(seat.seat.caps.get(), POINTER | KEYBOARD);
    released_seat.seat.release();
    client.sync().await;

    let tester = client.create_seat_events();
    let touch = seat.seat.get_touch();

    let dev = run
        .backend
        .create_input_device("touchscreen", &[InputDeviceCapability::Touch], None);
    client.sync().await;
    tassert_eq!(seat.seat.caps.get(), POINTER | KEYBOARD | TOUCH);
    tassert_eq!(released_seat.seat.caps.get(), POINTER | KEYBOARD);

    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    client.sync().await;
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        w2.surface.server.node_id()
    );

    let s1 = w1.surface.server.buffer_abs_pos[LiveTL].get();
    let (cx, cy) = exact(w1.tl.server.node_absolute_position(LiveTL).center());

    let downs = touch.down.expect()?;
    let ups = touch.up.expect()?;
    let motions = touch.motion.expect()?;
    let frames = touch.frame.expect()?;
    let cancels = touch.cancel.expect()?;
    let tester_downs = tester.touch_down.expect()?;
    let tester_ups = tester.touch_up.expect()?;
    let tester_motions = tester.touch_motion.expect()?;
    let tester_cancels = tester.touch_cancel.expect()?;

    down(&dev, 3, cx as f64, cy as f64);
    frame(&dev);
    client.sync().await;
    let ev = downs.next()?;
    tassert_eq!(ev.surface, w1.surface.id);
    tassert_eq!(ev.id, 3);
    tassert_eq!(ev.x.round_down(), cx - s1.x1());
    tassert_eq!(ev.y.round_down(), cy - s1.y1());
    tassert!(frames.next().is_ok());
    let ev = tester_downs.next()?;
    tassert_eq!(ev.seat, ds.seat.id().raw());
    tassert_eq!(ev.id, 3);
    tassert_eq!(ev.x.round_down(), cx);
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        w1.surface.server.node_id()
    );

    down(&dev, 3, cx as f64, cy as f64);
    motion(&dev, 4, cx as f64 + 25.0, cy as f64);
    motion(&dev, 3, cx as f64 + 25.0, cy as f64 + 75.0);
    frame(&dev);
    client.sync().await;
    tassert!(downs.next().is_err());
    let ev = motions.next()?;
    tassert!(motions.next().is_err());
    tassert_eq!(ev.id, 3);
    tassert_eq!(ev.x.round_down(), cx + 25 - s1.x1());
    tassert_eq!(ev.y.round_down(), cy + 75 - s1.y1());
    tassert_eq!(tester_motions.next()?.id, 4);
    tassert_eq!(tester_motions.next()?.id, 3);

    up(&dev, 4);
    up(&dev, 3);
    frame(&dev);
    client.sync().await;
    tassert_eq!(ups.next()?.id, 3);
    tassert!(ups.next().is_err());
    tassert_eq!(tester_ups.next()?.id, 4);
    tassert_eq!(tester_ups.next()?.id, 3);

    motion(&dev, 3, cx as f64, cy as f64);
    up(&dev, 3);
    cancel(&dev, 3);
    frame(&dev);
    client.sync().await;
    tassert!(motions.next().is_err());
    tassert!(ups.next().is_err());
    tassert!(cancels.next().is_err());
    tassert_eq!(tester_cancels.next()?.id, 3);

    down(&dev, 5, cx as f64, cy as f64);
    frame(&dev);
    client.sync().await;
    tassert_eq!(downs.next()?.id, 5);
    cancel(&dev, 5);
    client.sync().await;
    tassert!(cancels.next().is_ok());
    motion(&dev, 5, cx as f64, cy as f64);
    client.sync().await;
    tassert!(motions.next().is_err());

    let (cx2, cy2) = exact(w2.tl.server.node_absolute_position(LiveTL).center());
    down(&dev, 6, cx2 as f64, cy2 as f64);
    frame(&dev);
    client.sync().await;
    tassert_eq!(downs.next()?.surface, w2.surface.id);
    w2.tl.core.destroy();
    client.sync().await;
    tassert!(cancels.next().is_ok());
    down(&dev, 7, cx as f64, cy as f64);
    frame(&dev);
    client.sync().await;
    tassert_eq!(downs.next()?.surface, w1.surface.id);
    up(&dev, 7);
    frame(&dev);
    client.sync().await;

    let data = handler_data(&run, &dev)?;
    let second = run.create_second_output().await?;
    data.set_output(&run.state, Some(&second.global));
    dev.send(InputEvent::TouchDown {
        time_usec: dev.now(),
        id: 8,
        x_normed: Fixed::from_f64(0.5),
        y_normed: Fixed::from_f64(0.5),
    });
    up(&dev, 8);
    frame(&dev);
    client.sync().await;
    let ev = tester_downs.last()?;
    let pos = second.node_absolute_position(LiveTL);
    tassert_eq!(ev.x.round_down(), pos.x1() + pos.width() / 2);
    tassert_eq!(ev.y.round_down(), pos.y1() + pos.height() / 2);
    data.set_output(&run.state, None);
    dev.send(InputEvent::TouchDown {
        time_usec: dev.now(),
        id: 9,
        x_normed: Fixed::from_f64(0.25),
        y_normed: Fixed::from_f64(0.5),
    });
    up(&dev, 9);
    frame(&dev);
    client.sync().await;
    let extents = run.state.root.node_state[LiveTL].extents.get();
    let ev = tester_downs.last()?;
    tassert_eq!(ev.x.round_down(), extents.x1() + extents.width() / 4);

    let other = run.get_seat("touch-other")?;
    run.cfg.set_input_device_seat(dev.common.id, other.id())?;
    client.sync().await;
    tassert_eq!(seat.seat.caps.get(), POINTER | KEYBOARD);
    run.cfg.set_input_device_seat(dev.common.id, ds.seat.id())?;
    client.sync().await;
    tassert_eq!(seat.seat.caps.get(), POINTER | KEYBOARD | TOUCH);

    touch.release();
    dev.remove();
    client.sync().await;
    tassert_eq!(seat.seat.caps.get(), POINTER | KEYBOARD);

    Ok(())
}
