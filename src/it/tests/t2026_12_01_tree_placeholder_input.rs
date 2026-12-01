use crate::evdev::input_event_codes::InputEventCode;
use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::wl_seat::tablet::TabletToolType;
use crate::ifs::wl_seat::tablet::ToolButtonState;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::ToplevelNode;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat_id = ds.seat.id();
    let ws2 = ds.output.create_normal_workspace("2");

    let tablet = run.backend.create_tablet("tablet");
    run.state.idle().await;
    run.cfg.set_input_device_seat(tablet.common.id, seat_id)?;
    run.state.idle().await;
    let tool = tablet.add_tool(TabletToolType::Pen, vec![]);
    run.state.idle().await;

    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let win1 = client.create_window().await?;
    win1.map2().await?;
    let win2 = client.create_window().await?;
    win2.map2().await?;
    client.sync().await;
    let container = win1.tl.container_parent()?;

    win2.tl
        .server
        .clone()
        .tl_set_fullscreen(true, Some(ws2.clone()));
    client.sync().await;
    let placeholder = container.placeholder()?;
    tassert!(placeholder.node_visible(LiveTL));
    let body = placeholder.node_absolute_position(LiveTL);
    let (x, y) = body.center();

    ds.move_to(x, y);
    client.sync().await;
    tassert_eq!(
        ds.seat.pointer_node().map(|n| n.node_id()),
        Some(placeholder.node_id()),
    );

    let buttons = seat.pointer.button.expect()?;
    let axes = seat.pointer.axis.expect()?;
    drop(ds.mouse.click(BTN_LEFT));
    ds.mouse.scroll(1);
    ds.mouse.scroll_px(-10);
    client.sync().await;
    buttons.none()?;
    axes.none()?;
    tassert_eq!(
        ds.seat.pointer_node().map(|n| n.node_id()),
        Some(placeholder.node_id()),
    );
    tassert_eq!(container.child_ids()[1], placeholder.node_id());

    tool.move_to_abs(x as f64, y as f64);
    client.sync().await;
    tassert_eq!(
        run.state.node_at(x, y).node.node_id(),
        placeholder.node_id()
    );
    tool.move_to_abs(x as f64 + 3.0, y as f64 + 3.0);
    client.sync().await;
    let stylus = InputEventCode::BTN_STYLUS.raw();
    tool.button(stylus, ToolButtonState::Pressed);
    tool.button(stylus, ToolButtonState::Released);
    client.sync().await;
    tool.set_down(true);
    client.sync().await;
    tool.move_to_abs(x as f64 + 6.0, y as f64 + 6.0);
    client.sync().await;
    tool.set_down(false);
    client.sync().await;
    tassert_eq!(placeholder.node_absolute_position(LiveTL), body);
    tassert!(!placeholder.is_destroyed());

    Ok(())
}
