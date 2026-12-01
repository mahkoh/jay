use crate::cursor::KnownCursor;
use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::wl_seat::BTN_RIGHT;
use crate::ifs::xdg_positioner::ANCHOR_BOTTOM_RIGHT;
use crate::ifs::xdg_positioner::ANCHOR_TOP_LEFT;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_xdg_popup::TestXdgPopup;
use crate::it::test_utils::test_surface_ext::TestSurfaceExt;
use crate::it::test_utils::test_window::TestWindow;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn create_popup(
    client: &TestClient,
    win: &TestWindow,
) -> TestResult<(TestSurfaceExt, Rc<TestXdgPopup>)> {
    let positioner = client.create_xdg_positioner();
    positioner.set_size(100, 100);
    positioner.set_anchor_rect(50, 50, 1, 1);
    positioner.set_anchor(ANCHOR_TOP_LEFT);
    positioner.set_gravity(ANCHOR_BOTTOM_RIGHT);
    let surface = client.create_surface_ext().await?;
    let xdg = client.create_xdg_surface(surface.id);
    let popup = xdg.create_popup(&win.xdg, &positioner).await?;
    surface.commit();
    client.sync().await;
    let Some(serial) = xdg.last_serial.take() else {
        bail!("The popup was not configured");
    };
    xdg.ack_configure(serial);
    surface.map(100, 100).await?;
    Ok((surface, popup))
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;
    let cursor = seat.pointer_cursor().clone();
    let client = run.create_client()?;
    let tseat = client.get_default_seat().await?;
    let enters = tseat.kb.enter.expect()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let other_serial = enters.next().with_context(|| "keyboard enter")?.serial;
    drop(enters);
    let (_surface, popup) = create_popup(&client, &win).await?;
    let ext = client.get_jay_popup_ext(&popup);
    client.sync().await;
    let rect = || popup.server.node_absolute_position(LiveTL);

    let edges: [(u32, KnownCursor, i32, i32, i32, i32); 8] = [
        (1, KnownCursor::NsResize, 0, -10, 0, 0),
        (2, KnownCursor::NsResize, 0, 0, 0, 10),
        (4, KnownCursor::EwResize, -10, 0, 0, 0),
        (8, KnownCursor::EwResize, 0, 0, 10, 0),
        (5, KnownCursor::NwseResize, -10, -10, 0, 0),
        (10, KnownCursor::NwseResize, 0, 0, 10, 10),
        (6, KnownCursor::NeswResize, -10, 0, 0, 10),
        (9, KnownCursor::NeswResize, 0, -10, 10, 0),
    ];
    for (edge, shape, dx1, dy1, dx2, dy2) in edges {
        let before = rect();
        let (x, y) = before.center();
        ds.move_to(x, y);
        client.sync().await;
        let button = tseat.pointer.button.expect()?;
        let click = ds.mouse.click(BTN_LEFT);
        client.sync().await;
        let serial = button.next().with_context(|| "resize button")?.serial;
        ext.resize(&tseat.seat, other_serial, edge);
        ext.resize(&tseat.seat, serial, edge);
        client.sync().await;
        tassert_eq!(cursor.desired_known_cursor(), Some(shape));
        let mx = if dx1 != 0 { dx1 } else { dx2 };
        let my = if dy1 != 0 { dy1 } else { dy2 };
        ds.move_to(x + mx, y + my);
        client.sync().await;
        let after = rect();
        tassert_eq!(
            Some(after),
            Rect::new(
                before.x1() + dx1,
                before.y1() + dy1,
                before.x2() + dx2,
                before.y2() + dy2,
            )
        );
        drop(ds.mouse.click(BTN_RIGHT));
        drop(click);
        client.sync().await;
        ds.move_to(x + 2 * mx, y + 2 * my);
        client.sync().await;
        tassert_eq!(rect(), after);
    }

    let before = rect();
    let (x, y) = before.center();
    ds.move_to(x, y);
    client.sync().await;
    let button = tseat.pointer.button.expect()?;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    let serial = button.next()?.serial;
    ext.resize(&tseat.seat, serial, 0);
    ext.move_(&tseat.seat, other_serial);
    client.sync().await;
    ds.move_to(x + 10, y + 10);
    client.sync().await;
    tassert_eq!(rect(), before);
    ext.move_(&tseat.seat, serial);
    client.sync().await;
    ds.move_to(x + 20, y + 10);
    client.sync().await;
    tassert_eq!(rect().position(), (before.x1() + 10, before.y1()));
    let positioner = client.create_xdg_positioner();
    positioner.set_size(100, 100);
    positioner.set_anchor_rect(50, 50, 1, 1);
    positioner.set_anchor(ANCHOR_TOP_LEFT);
    positioner.set_gravity(ANCHOR_BOTTOM_RIGHT);
    client.send_xdg_popup_reposition(popup.core.id, positioner.id, 1);
    client.sync().await;
    let repositioned = rect();
    ds.move_to(x + 40, y + 40);
    client.sync().await;
    tassert_eq!(rect(), repositioned);
    drop(click);
    client.sync().await;

    seat.set_window_management_enabled(true);
    client.sync().await;
    let before = rect();
    let (x, y) = before.center();
    ds.move_to(x, y);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    tassert_eq!(cursor.desired_known_cursor(), Some(KnownCursor::Move));
    ds.move_to(x + 15, y + 5);
    client.sync().await;
    tassert_eq!(rect().position(), (before.x1() + 15, before.y1() + 5));
    drop(ds.mouse.click(BTN_RIGHT));
    drop(click);
    client.sync().await;
    tassert_eq!(cursor.desired_known_cursor(), Some(KnownCursor::Default));

    let quadrants: [(bool, bool, KnownCursor); 4] = [
        (false, false, KnownCursor::NwResize),
        (true, false, KnownCursor::NeResize),
        (false, true, KnownCursor::SwResize),
        (true, true, KnownCursor::SeResize),
    ];
    for (right, bottom, shape) in quadrants {
        let before = rect();
        let x = match right {
            true => before.x1() + before.width() / 2 + 5,
            false => before.x1() + 10,
        };
        let y = match bottom {
            true => before.y1() + before.height() / 2 + 5,
            false => before.y1() + 10,
        };
        ds.move_to(x, y);
        client.sync().await;
        let click = ds.mouse.click(BTN_RIGHT);
        client.sync().await;
        tassert_eq!(cursor.desired_known_cursor(), Some(shape));
        let dx = if right { 5 } else { -5 };
        let dy = if bottom { 5 } else { -5 };
        ds.move_to(x + dx, y + dy);
        client.sync().await;
        let after = rect();
        tassert_eq!(after.width(), before.width() + 5);
        tassert_eq!(after.height(), before.height() + 5);
        drop(click);
        client.sync().await;
    }

    let (x, y) = rect().center();
    ds.move_to(x, y);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    seat.set_window_management_enabled(false);
    client.sync().await;
    let before = rect();
    ds.move_to(x + 10, y + 10);
    client.sync().await;
    tassert_eq!(rect(), before);
    drop(click);
    client.sync().await;

    seat.set_window_management_enabled(true);
    client.sync().await;
    let (x, y) = rect().center();
    ds.move_to(x, y);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    let before = rect();
    client.send_xdg_popup_reposition(popup.core.id, positioner.id, 2);
    client.sync().await;
    let repositioned = rect();
    ds.move_to(x + 10, y + 10);
    client.sync().await;
    tassert_eq!(rect(), repositioned);
    tassert_ne!(repositioned, before);
    drop(click);
    seat.set_window_management_enabled(false);
    client.sync().await;

    ext.destroy();
    popup.destroy();
    client.sync().await;

    Ok(())
}
