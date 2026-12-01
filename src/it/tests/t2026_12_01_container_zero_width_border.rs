use crate::ifs::wl_seat::BTN_LEFT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::theme::Color;
use crate::tree::ContainerChildType;
use crate::tree::ContainerNode;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::TreeTimeline::RenderTL;
use jay_config::theme::Color as JcColor;
use jay_config::theme::JcContainerBorders;
use jay_config::theme::colors::FOCUSED_BORDER_COLOR;
use std::rc::Rc;

testcase!();

fn rects(c: &ContainerNode, color: Color) -> Vec<Rect> {
    c.render_data
        .borrow()
        .color_rects
        .iter()
        .filter(|(k, _)| *k == color)
        .flat_map(|(_, v)| v.iter().copied())
        .collect()
}

/// Test the full borders of a container whose child after the active child is
/// resized to a width of zero.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.state.double_click_distance.set(-1);
    run.cfg.set_container_borders(JcContainerBorders::Full)?;
    run.cfg
        .set_color(FOCUSED_BORDER_COLOR, JcColor::new(255, 0, 0))?;

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;
    w1.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;

    let c = w1.tl.container_parent()?;
    tassert_eq!(c.child_ty(&*w1.tl.server)?, ContainerChildType::Active);
    let bw = c.node_state[LiveTL].theme.sizes.border_width.get();
    let cpos = c.node_absolute_position(LiveTL);
    let move_to = |x: i32, y: i32| {
        ds.mouse.abs(
            &ds.connector,
            (cpos.x1() + x) as f64,
            (cpos.y1() + y) as f64,
        );
    };

    let t1 = c.child_title_rect(&*w1.tl.server)?;
    move_to(t1.x1() + 5, t1.y1() + 2);
    client.sync().await;
    let b2 = c.child_body(&*w2.tl.server)?;
    let hx = b2.x2() + bw / 2;
    let hy = b2.y1() + b2.height() / 2;
    move_to(hx, hy);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    move_to(b2.x1() - 50, hy);
    client.sync().await;
    drop(click);
    client.sync().await;

    let b2 = c.child_body(&*w2.tl.server)?;
    tassert_eq!(b2.width(), 0);
    tassert_eq!(c.child_body(&*w3.tl.server)?.x1(), b2.x1() + bw);

    let ns = &c.node_state[RenderTL];
    let fw = ns.width.get();
    let focused = c.children.iter_valid(RenderTL).next().unwrap().node_state[RenderTL]
        .theme
        .colors
        .focused_border
        .get();
    let border = ns.theme.colors.border.get();
    tassert_ne!(focused, border);
    tassert!(rects(&c, focused).contains(&Rect::new_saturating(0, 0, b2.x1(), bw)));
    tassert!(rects(&c, border).contains(&Rect::new_saturating(b2.x1(), 0, fw, bw)));

    Ok(())
}
