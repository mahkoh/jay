use crate::cursor::KnownCursor;
use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::wl_seat::BTN_RIGHT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::ContainingNode;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

struct Case {
    name: &'static str,
    grab_x: i32,
    grab_y: i32,
    cursor: KnownCursor,
    expected: Rect,
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.state.double_click_distance.set(-1);

    let client = run.create_client()?;
    let win1 = client.create_window().await?;
    win1.map2().await?;
    win1.set_floating(true);
    client.sync().await;

    let float = win1.tl.float_parent()?;
    let theme = &float.node_state[LiveTL].theme;
    let bw = theme.sizes.border_width.get();
    let th = theme.sizes.title_height.get();
    tassert!(bw > 0);
    tassert!(th > 0);

    let move_to = |x: i32, y: i32| ds.mouse.abs(&ds.connector, x as f64, y as f64);
    let cursor = || ds.seat.pointer_cursor().desired_known_cursor();

    let start = Rect::new_sized(200, 150, 300, 200).unwrap();
    let (x1, y1, x2, y2) = (start.x1(), start.y1(), start.x2(), start.y2());
    let (cx, cy) = start.center();
    let title_y = y1 + bw + th / 2;
    let (dx, dy) = (-30, 20);

    float.set_position(start);
    client.sync().await;

    move_to(cx, title_y);
    client.sync().await;
    tassert_eq!(cursor(), Some(KnownCursor::Default));
    let regions = [
        (x1, cy, KnownCursor::EwResize),
        (x2 - 1, cy, KnownCursor::EwResize),
        (cx, y1, KnownCursor::NsResize),
        (cx, y2 - 1, KnownCursor::NsResize),
        (x1, y1, KnownCursor::NwResize),
        (x2 - 1, y1, KnownCursor::NeResize),
        (x1, y2 - 1, KnownCursor::SwResize),
        (x2 - 1, y2 - 1, KnownCursor::SeResize),
        (cx, title_y, KnownCursor::Default),
    ];
    for (x, y, expected) in regions {
        move_to(x, y);
        client.sync().await;
        tassert_eq!(cursor(), Some(expected));
    }

    let cases = [
        Case {
            name: "move",
            grab_x: cx,
            grab_y: title_y,
            cursor: KnownCursor::Default,
            expected: start.move_(dx, dy),
        },
        Case {
            name: "left",
            grab_x: x1,
            grab_y: cy,
            cursor: KnownCursor::EwResize,
            expected: Rect::new(x1 + dx, y1, x2, y2).unwrap(),
        },
        Case {
            name: "right",
            grab_x: x2 - 1,
            grab_y: cy,
            cursor: KnownCursor::EwResize,
            expected: Rect::new(x1, y1, x2 + dx, y2).unwrap(),
        },
        Case {
            name: "top",
            grab_x: cx,
            grab_y: y1,
            cursor: KnownCursor::NsResize,
            expected: Rect::new(x1, y1 + dy, x2, y2).unwrap(),
        },
        Case {
            name: "bottom",
            grab_x: cx,
            grab_y: y2 - 1,
            cursor: KnownCursor::NsResize,
            expected: Rect::new(x1, y1, x2, y2 + dy).unwrap(),
        },
        Case {
            name: "top-left",
            grab_x: x1,
            grab_y: y1,
            cursor: KnownCursor::NwResize,
            expected: Rect::new(x1 + dx, y1 + dy, x2, y2).unwrap(),
        },
        Case {
            name: "top-right",
            grab_x: x2 - 1,
            grab_y: y1,
            cursor: KnownCursor::NeResize,
            expected: Rect::new(x1, y1 + dy, x2 + dx, y2).unwrap(),
        },
        Case {
            name: "bottom-left",
            grab_x: x1,
            grab_y: y2 - 1,
            cursor: KnownCursor::SwResize,
            expected: Rect::new(x1 + dx, y1, x2, y2 + dy).unwrap(),
        },
        Case {
            name: "bottom-right",
            grab_x: x2 - 1,
            grab_y: y2 - 1,
            cursor: KnownCursor::SeResize,
            expected: Rect::new(x1, y1, x2 + dx, y2 + dy).unwrap(),
        },
    ];
    for case in cases {
        float.set_position(start);
        client.sync().await;
        move_to(case.grab_x, case.grab_y);
        client.sync().await;
        tassert_eq!(cursor(), Some(case.cursor));
        let click = ds.mouse.click(BTN_LEFT);
        client.sync().await;
        move_to(case.grab_x + dx, case.grab_y + dy);
        client.sync().await;
        drop(click);
        client.sync().await;
        let pos = float.node_state[LiveTL].position.get();
        if pos != case.expected {
            bail!(
                "{}: expected position {:?} but got {:?}",
                case.name,
                case.expected,
                pos,
            );
        }
    }

    float.set_position(start);
    client.sync().await;
    move_to(x1, cy);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    move_to(x2 + 100, cy);
    client.sync().await;
    drop(click);
    client.sync().await;
    tassert_eq!(
        float.node_state[LiveTL].position.get(),
        Rect::new(x2 - 2 * bw, y1, x2, y2).unwrap(),
    );

    float.set_position(start);
    client.sync().await;
    move_to(cx, title_y);
    client.sync().await;
    tassert!(!float.cnode_pinned());
    drop(ds.mouse.click(BTN_RIGHT));
    client.sync().await;
    tassert!(float.cnode_pinned());
    drop(ds.mouse.click(BTN_RIGHT));
    client.sync().await;
    tassert!(!float.cnode_pinned());
    tassert_eq!(float.node_state[LiveTL].position.get(), start);

    let win2 = client.create_window().await?;
    win2.map2().await?;
    win2.set_floating(true);
    client.sync().await;
    let float2 = win2.tl.float_parent()?;
    float2.set_position(start.move_(100, 100));
    client.sync().await;
    let (ox, oy) = (x2 - 10, y2 - 10);
    tassert_eq!(
        run.state.node_at(ox, oy).node.node_id(),
        win2.surface.server.node_id(),
    );
    move_to(x1 + 50, y2 - 10);
    client.sync().await;
    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    tassert_eq!(
        run.state.node_at(ox, oy).node.node_id(),
        win1.surface.server.node_id(),
    );

    Ok(())
}
