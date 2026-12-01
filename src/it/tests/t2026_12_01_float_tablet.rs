use crate::ifs::wl_seat::tablet::TabletToolType;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.state.double_click_distance.set(-1);

    let tablet = run.backend.create_tablet("tablet");
    run.state.idle().await;
    run.cfg
        .set_input_device_seat(tablet.common.id, ds.seat.id())?;
    run.state.idle().await;
    let tool = tablet.add_tool(TabletToolType::Pen, vec![]);
    run.state.idle().await;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    win.set_floating(true);
    client.sync().await;

    let float = win.tl.float_parent()?;
    let theme = &float.node_state[LiveTL].theme;
    let bw = theme.sizes.border_width.get();
    let th = theme.sizes.title_height.get();

    let start = Rect::new_sized(200, 150, 300, 200).unwrap();
    let (x1, y1, x2, y2) = (start.x1(), start.y1(), start.x2(), start.y2());
    let (cx, cy) = start.center();
    let title_y = y1 + bw + th / 2;
    let (dx, dy) = (-30, 20);
    let tool_move = |x: i32, y: i32| tool.move_to_abs(x as f64, y as f64);

    float.set_position(start);
    client.sync().await;

    tool_move(cx, title_y);
    client.sync().await;
    tool_move(x1, cy);
    client.sync().await;
    tool.set_down(true);
    client.sync().await;
    tool_move(x1 + dx, cy);
    client.sync().await;
    tool.set_down(true);
    client.sync().await;
    tool.set_down(false);
    client.sync().await;
    tassert_eq!(
        float.node_state[LiveTL].position.get(),
        Rect::new(x1 + dx, y1, x2, y2).unwrap(),
    );

    float.set_position(start);
    client.sync().await;
    tool_move(cx, title_y);
    client.sync().await;
    tool.set_down(true);
    client.sync().await;
    tool_move(cx + dx, title_y + dy);
    client.sync().await;
    tool.set_down(false);
    client.sync().await;
    tassert_eq!(float.node_state[LiveTL].position.get(), start.move_(dx, dy));

    let pos = float.node_state[LiveTL].position.get();
    let (px, py) = pos.center();
    tool_move(px, py);
    client.sync().await;
    tassert_eq!(
        run.state.node_at(px, py).node.node_id(),
        win.surface.server.node_id(),
    );
    tool_move(pos.x2() - 1, pos.y2() - 1);
    client.sync().await;
    tool.remove();
    client.sync().await;
    tassert_eq!(float.node_state[LiveTL].position.get(), pos);

    Ok(())
}
