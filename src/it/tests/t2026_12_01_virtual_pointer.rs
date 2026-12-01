use crate::backend::AxisSource;
use crate::backend::ButtonState;
use crate::backend::ScrollAxis;
use crate::fixed::Fixed;
use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::wl_seat::BTN_RIGHT;
use crate::ifs::wl_seat::PX_PER_SCROLL;
use crate::ifs::wl_seat::wl_pointer::HORIZONTAL_SCROLL;
use crate::ifs::wl_seat::wl_pointer::PRESSED;
use crate::ifs::wl_seat::wl_pointer::RELEASED;
use crate::ifs::wl_seat::wl_pointer::VERTICAL_SCROLL;
use crate::ifs::wl_seat::wl_pointer::WHEEL;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let win = client.create_window().await?;
    win.map2().await?;

    let (_vo, vo_node) = run.create_virtual_output("virtual-pointer", 0).await?;
    vo_node.set_position(800, 0);
    client.sync().await;

    let extents = run.state.root.node_state[LiveTL].extents.get();
    tassert_eq!(
        (extents.x1(), extents.y1(), extents.x2(), extents.y2()),
        (0, 0, 1600, 600)
    );

    ds.move_to(100, 100);
    client.sync().await;

    let (sx, sy) = win.surface.server.node_absolute_position(LiveTL).position();
    let surface_pos = |x: i32, y: i32| (Fixed::from_int(x - sx), Fixed::from_int(y - sy));
    let cursor = || ds.seat.pointer_cursor().position();
    let pos = |x: i32, y: i32| (Fixed::from_int(x), Fixed::from_int(y));

    let v_client = run.create_client()?;
    let v_seat = v_client.get_default_seat().await?;
    let output: WlOutputId = v_client.bind_global(ds.output.global.name, WlOutput, 4);
    let vp = v_client.create_virtual_pointer(&v_seat.seat);
    let vp_output = v_client.create_virtual_pointer_with_output(&v_seat.seat, output);
    v_client.sync().await;

    let motion = seat.pointer.motion.expect()?;
    let button = seat.pointer.button.expect()?;
    let axis = seat.pointer.axis.expect()?;
    let axis_source = seat.pointer.axis_source.expect()?;
    let axis_stop = seat.pointer.axis_stop.expect()?;
    let axis_value120 = seat.pointer.axis_value120.expect()?;

    vp.motion_absolute(1000, 400, 300, 1600, 600);
    client.sync().await;
    tassert_eq!(cursor(), pos(100, 100));
    motion.none()?;

    vp.frame();
    client.sync().await;
    tassert_eq!(cursor(), pos(400, 300));
    {
        let ev = motion.next()?;
        tassert_eq!(
            (ev.time, (ev.surface_x, ev.surface_y)),
            (1000, surface_pos(400, 300))
        );
    }
    motion.none()?;

    vp_output.motion_absolute(1100, 400, 300, 1600, 600);
    vp_output.frame();
    client.sync().await;
    tassert_eq!(cursor(), pos(200, 300));
    {
        let ev = motion.next()?;
        tassert_eq!(
            (ev.time, (ev.surface_x, ev.surface_y)),
            (1100, surface_pos(200, 300))
        );
    }
    motion.none()?;

    vp.motion(2000, Fixed::from_int(5), Fixed::from_int(-3));
    vp.motion(2001, Fixed::from_int(10), Fixed::from_int(20));
    vp.frame();
    client.sync().await;
    tassert_eq!(cursor(), pos(215, 317));
    {
        let ev = motion.next()?;
        tassert_eq!(
            (ev.time, (ev.surface_x, ev.surface_y)),
            (2000, surface_pos(205, 297))
        );
        let ev = motion.next()?;
        tassert_eq!(
            (ev.time, (ev.surface_x, ev.surface_y)),
            (2001, surface_pos(215, 317))
        );
    }
    motion.none()?;

    vp.button(3000, BTN_LEFT, ButtonState::Pressed);
    client.sync().await;
    button.none()?;
    vp.frame();
    client.sync().await;
    {
        let ev = button.next()?;
        tassert_eq!((ev.time, ev.button, ev.state), (3000, BTN_LEFT, PRESSED));
    }
    vp.button(3001, BTN_LEFT, ButtonState::Released);
    vp.frame();
    client.sync().await;
    {
        let ev = button.next()?;
        tassert_eq!((ev.time, ev.button, ev.state), (3001, BTN_LEFT, RELEASED));
    }
    button.none()?;

    vp.axis_source(AxisSource::Wheel);
    vp.axis(4000, ScrollAxis::Vertical, Fixed::from_int(7));
    client.sync().await;
    axis.none()?;
    vp.frame();
    client.sync().await;
    tassert_eq!(axis_source.next()?.axis_source, WHEEL);
    {
        let ev = axis.next()?;
        tassert_eq!(
            (ev.time, ev.axis, ev.value),
            (4000, VERTICAL_SCROLL as u32, Fixed::from_int(7))
        );
    }
    axis_value120.none()?;
    axis_stop.none()?;

    vp.axis_discrete(5000, ScrollAxis::Horizontal, Fixed::from_int(3), 2);
    vp.frame();
    client.sync().await;
    {
        let ev = axis_value120.next()?;
        tassert_eq!((ev.axis, ev.value120), (HORIZONTAL_SCROLL as u32, 240));
        let ev = axis.next()?;
        tassert_eq!(
            (ev.time, ev.axis, ev.value),
            (
                5000,
                HORIZONTAL_SCROLL as u32,
                Fixed::from_f64(2.0 * PX_PER_SCROLL)
            )
        );
    }

    vp.axis_stop(6000, ScrollAxis::Vertical);
    vp.frame();
    client.sync().await;
    {
        let ev = axis_stop.next()?;
        tassert_eq!((ev.time, ev.axis), (6000, VERTICAL_SCROLL as u32));
    }
    axis.none()?;
    axis_source.none()?;
    axis_value120.none()?;

    vp.button(7000, BTN_RIGHT, ButtonState::Pressed);
    vp.frame();
    client.sync().await;
    {
        let ev = button.next()?;
        tassert_eq!((ev.time, ev.button, ev.state), (7000, BTN_RIGHT, PRESSED));
    }
    vp.destroy();
    client.sync().await;
    {
        let ev = button.next()?;
        tassert_eq!((ev.button, ev.state), (BTN_RIGHT, RELEASED));
    }
    button.none()?;

    Ok(())
}
