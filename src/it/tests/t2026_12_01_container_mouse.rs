use crate::cursor::KnownCursor;
use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::wl_seat::BTN_MIDDLE;
use crate::ifs::wl_seat::BTN_RIGHT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::ContainerNode;
use crate::tree::ContainerSplit;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

fn mono_child(c: &ContainerNode) -> Option<crate::tree::NodeId> {
    c.node_state[LiveTL]
        .mono_child
        .get()
        .map(|c| c.node.node_id())
}

/// Test the mouse interactions with container titles and resize handles.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.state.double_click_distance.set(-1);

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    client.sync().await;

    let c = w1.tl.container_parent()?;
    let bw = c.node_state[LiveTL].theme.sizes.border_width.get();
    tassert!(bw > 1);
    let cpos = c.node_absolute_position(LiveTL);
    let cursor = ds.seat.pointer_cursor().clone();
    let move_to = |rect: Rect, dx: i32, dy: i32| {
        ds.mouse.abs(
            &ds.connector,
            (cpos.x1() + rect.x1() + dx) as f64,
            (cpos.y1() + rect.y1() + dy) as f64,
        );
    };

    let t1 = c.child_title_rect(&*w1.tl.server)?;
    move_to(t1, 5, 2);
    client.sync().await;
    tassert_eq!(cursor.desired_known_cursor(), Some(KnownCursor::Default));

    let b1 = c.child_body(&*w1.tl.server)?;
    let b2 = c.child_body(&*w2.tl.server)?;
    let handle = Rect::new_sized_saturating(b1.x2(), b1.y1(), bw, b1.height());
    move_to(handle, bw / 2, handle.height() / 2);
    client.sync().await;
    tassert_eq!(cursor.desired_known_cursor(), Some(KnownCursor::EwResize));

    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    move_to(handle, bw / 2 + 40, handle.height() / 2);
    client.sync().await;
    tassert_eq!(c.child_body(&*w1.tl.server)?.width(), b1.width() + 40);
    tassert_eq!(c.child_body(&*w2.tl.server)?.width(), b2.width() - 40);
    drop(click);
    client.sync().await;

    move_to(t1, 5, 2);
    client.sync().await;
    tassert_eq!(cursor.desired_known_cursor(), Some(KnownCursor::Default));

    let b1 = c.child_body(&*w1.tl.server)?;
    let b2 = c.child_body(&*w2.tl.server)?;
    move_to(b2, b2.width() / 2, b2.height() / 2);
    client.sync().await;
    let handle = Rect::new_sized_saturating(b1.x2(), b1.y1(), bw, b1.height());
    move_to(handle, bw / 2, handle.height() / 2);
    client.sync().await;
    tassert_eq!(cursor.desired_known_cursor(), Some(KnownCursor::EwResize));

    c.set_split(ContainerSplit::Vertical);
    client.sync().await;
    let t1 = c.child_title_rect(&*w1.tl.server)?;
    move_to(t1, 5, 2);
    client.sync().await;
    let b1 = c.child_body(&*w1.tl.server)?;
    let b2 = c.child_body(&*w2.tl.server)?;
    let handle = Rect::new_sized_saturating(b1.x1(), b1.y2(), b1.width(), bw);
    move_to(handle, handle.width() / 2, bw / 2);
    client.sync().await;
    tassert_eq!(cursor.desired_known_cursor(), Some(KnownCursor::NsResize));

    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    move_to(handle, handle.width() / 2, bw / 2 + 30);
    client.sync().await;
    tassert_eq!(c.child_body(&*w1.tl.server)?.height(), b1.height() + 30);
    tassert_eq!(c.child_body(&*w2.tl.server)?.height(), b2.height() - 30);
    drop(click);
    client.sync().await;

    let t1 = c.child_title_rect(&*w1.tl.server)?;
    move_to(t1, 5, 2);
    client.sync().await;
    drop(ds.mouse.click(BTN_MIDDLE));
    client.sync().await;
    tassert!(!c.is_mono());
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        w2.surface.server.node_id(),
    );

    drop(ds.mouse.click(BTN_RIGHT));
    client.sync().await;
    tassert!(c.is_mono());
    tassert_eq!(mono_child(&c), Some(w2.tl.server.node_id()));

    let t1 = c.child_title_rect(&*w1.tl.server)?;
    let t2 = c.child_title_rect(&*w2.tl.server)?;
    tassert_eq!(t1.y1(), t2.y1());
    move_to(t2, 5, 2);
    client.sync().await;
    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    tassert_eq!(mono_child(&c), Some(w2.tl.server.node_id()));

    tassert_eq!(t2.x1() - t1.x2(), bw);
    move_to(t1, t1.width() + bw / 2, 2);
    client.sync().await;
    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    tassert_eq!(mono_child(&c), Some(w2.tl.server.node_id()));

    move_to(t1, 5, 2);
    client.sync().await;
    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    tassert_eq!(mono_child(&c), Some(w1.tl.server.node_id()));
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        w1.surface.server.node_id(),
    );

    drop(ds.mouse.click(BTN_RIGHT));
    client.sync().await;
    tassert!(!c.is_mono());

    Ok(())
}
