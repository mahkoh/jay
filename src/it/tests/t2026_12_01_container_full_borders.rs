use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::theme::Color;
use crate::theme::ContainerBorders;
use crate::tree::ContainerChildType;
use crate::tree::ContainerNode;
use crate::tree::ContainerSplit;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::TreeTimeline::RenderTL;
use jay_config::Axis;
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

fn focused_border(c: &ContainerNode) -> TestResult<Color> {
    match c.children.iter_valid(RenderTL).last() {
        Some(c) => Ok(c.node_state[RenderTL].theme.colors.focused_border.get()),
        None => bail!("container has no children"),
    }
}

/// Test the full borders of split and mono containers.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat_id = ds.seat.id();
    run.cfg.set_container_borders(JcContainerBorders::Full)?;
    run.cfg
        .set_color(FOCUSED_BORDER_COLOR, JcColor::new(255, 0, 0))?;

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    client.sync().await;

    let c = w1.tl.container_parent()?;
    tassert_eq!(c.container_borders(LiveTL), ContainerBorders::Full);
    tassert_eq!(c.child_ty(&*w2.tl.server)?, ContainerChildType::Active,);
    let ns = &c.node_state[RenderTL];
    let bw = ns.theme.sizes.border_width.get();
    let border = ns.theme.colors.border.get();
    let focused = focused_border(&c)?;
    tassert_ne!(border, focused);
    let fw = ns.width.get();
    let fh = ns.height.get();

    let b2 = c.child_body(&*w2.tl.server)?;
    let lo = b2.x1() - bw;
    let focused_rects = rects(&c, focused);
    tassert!(focused_rects.contains(&Rect::new_saturating(lo, 0, fw, bw)));
    tassert!(focused_rects.contains(&Rect::new_saturating(lo, fh - bw, fw, fh)));
    let border_rects = rects(&c, border);
    tassert!(border_rects.contains(&Rect::new_saturating(0, 0, lo, bw)));

    c.set_split(ContainerSplit::Vertical);
    client.sync().await;
    let fw = ns.width.get();
    let fh = ns.height.get();
    let t2 = c.child_title_rect(&*w2.tl.server)?;
    let lo = t2.y1() - bw;
    let focused_rects = rects(&c, focused);
    tassert!(focused_rects.contains(&Rect::new_saturating(0, lo, bw, fh)));
    tassert!(focused_rects.contains(&Rect::new_saturating(fw - bw, lo, fw, fh)));
    let border_rects = rects(&c, border);
    tassert!(border_rects.contains(&Rect::new_saturating(0, 0, bw, lo)));

    run.cfg.create_split(seat_id, Axis::Horizontal)?;
    client.sync().await;
    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;
    let m = w3.tl.container_parent()?;
    tassert_eq!(
        m.child_ids(),
        vec![w2.tl.server.node_id(), w3.tl.server.node_id()],
    );
    run.cfg.set_mono(seat_id, true)?;
    client.sync().await;
    tassert!(m.is_mono());
    w1.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    tassert_eq!(m.child_ty(&*w3.tl.server)?, ContainerChildType::LastActive,);
    let mns = &m.node_state[RenderTL];
    let fw = mns.width.get();
    let fh = mns.height.get();
    let border_rects = rects(&m, mns.theme.colors.border.get());
    tassert!(border_rects.contains(&Rect::new_sized_saturating(0, 0, fw, bw)));
    tassert!(border_rects.contains(&Rect::new_sized_saturating(0, fh - bw, fw, bw)));
    tassert!(rects(&m, focused_border(&m)?).is_empty());

    Ok(())
}
