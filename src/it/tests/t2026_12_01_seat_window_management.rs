use crate::cursor::KnownCursor;
use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::wl_seat::BTN_MIDDLE;
use crate::ifs::wl_seat::BTN_RIGHT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

const KEY_ESC: u32 = 1;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;
    seat.set_focus_follows_mouse(false);
    let cursor = seat.pointer_cursor().clone();

    let client = run.create_client()?;
    let tiled1 = client.create_window().await?;
    tiled1.map2().await?;
    let tiled2 = client.create_window().await?;
    tiled2.map2().await?;
    let float = client.create_window().await?;
    float.map2().await?;
    float.set_floating(true);
    client.sync().await;
    float.map().await?;
    client.sync().await;

    seat.set_window_management_enabled(true);
    seat.set_window_management_enabled(true);
    client.sync().await;

    let tl = float.tl.server.clone();
    let rect = || tl.node_absolute_position(LiveTL);
    let start = rect();
    let (cx, cy) = start.center();
    ds.move_to(cx, cy);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    tassert_eq!(cursor.desired_known_cursor(), Some(KnownCursor::Move));
    ds.move_to(cx + 30, cy + 20);
    client.sync().await;
    tassert_eq!(rect().position(), (start.x1() + 30, start.y1() + 20));
    drop(click);
    client.sync().await;
    tassert_eq!(cursor.desired_known_cursor(), Some(KnownCursor::Default));
    ds.move_to(cx + 60, cy + 40);
    client.sync().await;
    tassert_eq!(rect().position(), (start.x1() + 30, start.y1() + 20));

    let corners: [(bool, bool, KnownCursor); 4] = [
        (false, false, KnownCursor::NwResize),
        (true, false, KnownCursor::NeResize),
        (false, true, KnownCursor::SwResize),
        (true, true, KnownCursor::SeResize),
    ];
    for (right, bottom, shape) in corners {
        let before: Rect = rect();
        let x = match right {
            true => before.x2() - 5,
            false => before.x1() + 5,
        };
        let y = match bottom {
            true => before.y2() - 5,
            false => before.y1() + 5,
        };
        ds.move_to(x, y);
        client.sync().await;
        let click = ds.mouse.click(BTN_RIGHT);
        client.sync().await;
        tassert_eq!(cursor.desired_known_cursor(), Some(shape));
        let dx = if right { 20 } else { -20 };
        let dy = if bottom { 10 } else { -10 };
        ds.move_to(x + dx, y + dy);
        client.sync().await;
        float.map().await?;
        client.sync().await;
        let after = rect();
        tassert_eq!(after.width(), before.width() + 20);
        tassert_eq!(after.height(), before.height() + 10);
        if right {
            tassert_eq!(after.x1(), before.x1());
        } else {
            tassert_eq!(after.x2(), before.x2());
        }
        if bottom {
            tassert_eq!(after.y1(), before.y1());
        } else {
            tassert_eq!(after.y2(), before.y2());
        }
        drop(ds.mouse.click(BTN_LEFT));
        drop(click);
        client.sync().await;
        tassert_eq!(cursor.desired_known_cursor(), Some(KnownCursor::Default));
    }

    let before = rect();
    let (cx, cy) = before.center();
    ds.move_to(cx, cy);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    ds.move_to(cx + 10, cy + 10);
    client.sync().await;
    tassert_eq!(rect().position(), (before.x1() + 10, before.y1() + 10));
    ds.kb.press(KEY_ESC);
    client.sync().await;
    ds.move_to(cx + 50, cy + 50);
    client.sync().await;
    tassert_eq!(rect().position(), (before.x1() + 10, before.y1() + 10));
    drop(click);
    client.sync().await;
    seat.set_window_management_enabled(true);
    client.sync().await;

    let before = rect();
    let (cx, cy) = before.center();
    ds.move_to(cx, cy);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    seat.set_window_management_enabled(false);
    client.sync().await;
    ds.move_to(cx + 25, cy + 25);
    client.sync().await;
    tassert_eq!(rect().position(), before.position());
    drop(click);
    client.sync().await;

    seat.set_window_management_enabled(true);
    client.sync().await;
    let t1 = tiled1.tl.server.node_absolute_position(LiveTL);
    let c = tiled1.tl.container_parent()?;
    let crect = c.node_absolute_position(LiveTL);
    ds.move_to(t1.x1() + 2, crect.y1() + 1);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    ds.move_to(t1.x1() + 40, crect.y1() + 1);
    client.sync().await;
    drop(click);
    client.sync().await;
    tassert_eq!(tiled1.tl.server.node_absolute_position(LiveTL), t1);

    let (tx, ty) = t1.center();
    ds.move_to(tx, ty);
    client.sync().await;
    let click = ds.mouse.click(BTN_MIDDLE);
    client.sync().await;
    ds.move_to(tx + 15, ty + 15);
    client.sync().await;
    tassert_eq!(tiled1.tl.server.node_absolute_position(LiveTL), t1);
    drop(click);
    client.sync().await;

    let click = ds.mouse.click(BTN_RIGHT);
    client.sync().await;
    seat.set_window_management_enabled(false);
    client.sync().await;
    drop(click);
    client.sync().await;

    let second = run.create_second_output().await?;
    seat.set_window_management_enabled(true);
    seat.focus_toplevel(tiled2.tl.server.clone());
    seat.set_fullscreen(true);
    client.sync().await;
    tiled2.map().await?;
    client.sync().await;
    tassert!(tiled2.tl.server.tl_data().is_fullscreen[LiveTL].get());
    let (fx, fy) = tiled2.tl.server.node_absolute_position(LiveTL).center();
    ds.move_to(fx, fy);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    tassert_eq!(cursor.desired_known_cursor(), Some(KnownCursor::Move));
    let sp = second.node_absolute_position(LiveTL);
    ds.move_to(sp.x1() + 100, sp.y1() + 100);
    client.sync().await;
    drop(click);
    client.sync().await;
    let ws = tiled2.tl.server.tl_data().workspace[LiveTL].get();
    tassert_eq!(
        ws.map(|w| w.node_state[LiveTL].output.get().id),
        Some(second.id)
    );

    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    seat.set_fullscreen(false);
    client.sync().await;
    ds.move_to(100, 100);
    drop(click);
    client.sync().await;

    seat.set_window_management_enabled(false);
    client.sync().await;

    Ok(())
}
