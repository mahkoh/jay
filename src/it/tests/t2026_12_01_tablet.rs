use crate::evdev::input_event_codes::InputEventCode;
use crate::fixed::Fixed;
use crate::ifs::wl_seat::tablet::TabletToolCapability;
use crate::ifs::wl_seat::tablet::TabletToolType;
use crate::ifs::wl_seat::tablet::ToolButtonState;
use crate::ifs::wl_seat::tablet::zwp_tablet_tool_v2::BTN_TOOL_PEN;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let tablet = run.backend.create_tablet("test-tablet");
    run.state.idle().await;
    run.cfg
        .set_input_device_seat(tablet.common.id, ds.seat.id())?;
    run.state.idle().await;

    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let tablet_seat = client.get_tablet_seat(&seat.seat);
    client.sync().await;

    tassert_eq!(tablet_seat.tablets.borrow().len(), 1);
    let client_tablet = tablet_seat.tablets.borrow()[0].clone();
    tassert_eq!(
        client_tablet.name.borrow().as_deref(),
        Some(tablet.init.name.as_str())
    );
    tassert_eq!(client_tablet.vid.get(), Some(tablet.init.vid));
    tassert_eq!(client_tablet.pid.get(), Some(tablet.init.pid));
    tassert_eq!(
        client_tablet.path.borrow().as_deref(),
        Some(tablet.init.path.as_str())
    );
    tassert_eq!(client_tablet.bustype.get(), tablet.init.bustype);
    tassert!(client_tablet.done.get());
    tassert!(tablet_seat.tools.borrow().is_empty());

    let win = client.create_window().await?;
    win.map2().await?;

    let tool = tablet.add_tool(
        TabletToolType::Pen,
        vec![TabletToolCapability::Pressure, TabletToolCapability::Tilt],
    );
    client.sync().await;

    tassert_eq!(tablet_seat.tools.borrow().len(), 1);
    let client_tool = tablet_seat.tools.borrow()[0].clone();
    tassert_eq!(client_tool.tool_type.get(), Some(BTN_TOOL_PEN));
    tassert_eq!(
        client_tool.hardware_serial.get(),
        Some(tool.init.hardware_serial)
    );
    tassert_eq!(
        client_tool.hardware_id_wacom.get(),
        Some(tool.init.hardware_id_wacom)
    );
    tassert_eq!(&*client_tool.capabilities.borrow(), &[2, 1]);
    tassert!(client_tool.done.get());

    let extents = run.state.root.node_state[LiveTL].extents.get();
    let win_pos = win.surface.server.node_absolute_position(LiveTL);
    let x_normed = 0.5;
    let y_normed = 0.5;
    let abs_x = Fixed::from_f64(extents.x1() as f64 + extents.width() as f64 * x_normed);
    let abs_y = Fixed::from_f64(extents.y1() as f64 + extents.height() as f64 * y_normed);
    tassert!(win_pos.contains(abs_x.round_down(), abs_y.round_down()));
    let local_x = abs_x - Fixed::from_int(win_pos.x1());
    let local_y = abs_y - Fixed::from_int(win_pos.y1());

    {
        let proximity_in = client_tool.proximity_in.expect()?;
        let motion = client_tool.motion.expect()?;
        let frame = client_tool.frame.expect()?;
        tool.move_to(x_normed, y_normed);
        client.sync().await;
        let ev = proximity_in.next()?;
        tassert_eq!(ev.tablet, client_tablet.id);
        tassert_eq!(ev.surface, win.surface.id);
        proximity_in.none()?;
        let ev = motion.next()?;
        tassert_eq!(ev.x, local_x);
        tassert_eq!(ev.y, local_y);
        motion.none()?;
        frame.next()?;
        frame.none()?;
    }

    {
        let down = client_tool.down.expect()?;
        tool.set_down(true);
        client.sync().await;
        down.next()?;
        down.none()?;
    }

    {
        let button = client_tool.button.expect()?;
        let stylus = InputEventCode::BTN_STYLUS.raw();
        tool.button(stylus, ToolButtonState::Pressed);
        client.sync().await;
        let ev = button.next()?;
        tassert_eq!(ev.button, stylus);
        tassert_eq!(ev.state, 1);
        tool.button(stylus, ToolButtonState::Released);
        client.sync().await;
        let ev = button.next()?;
        tassert_eq!(ev.button, stylus);
        tassert_eq!(ev.state, 0);
        button.none()?;
    }

    {
        let up = client_tool.up.expect()?;
        tool.set_down(false);
        client.sync().await;
        up.next()?;
        up.none()?;
    }

    {
        let proximity_out = client_tool.proximity_out.expect()?;
        tool.remove();
        client.sync().await;
        proximity_out.next()?;
        proximity_out.none()?;
        tassert!(client_tool.removed.get());
    }

    tassert!(!client_tablet.removed.get());
    tablet.remove();
    client.sync().await;
    tassert!(client_tablet.removed.get());

    Ok(())
}
