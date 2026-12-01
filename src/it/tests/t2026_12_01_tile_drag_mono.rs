use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::test_utils::test_tile_drag::TestTdd;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::ContainerMonoStyle;
use crate::tree::ContainerSplit;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::ToplevelNode;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::Axis;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = ds.seat.id();

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;

    let root = w1.tl.container_parent()?;
    root.set_mono(Some(&*w2.tl.server));
    client.sync().await;
    tassert!(root.is_mono());
    tassert_eq!(
        root.node_state[LiveTL].mono_style.get(),
        ContainerMonoStyle::Tabbed
    );

    let r = root.node_id();
    let id1 = w1.tl.server.node_id();
    let id2 = w2.tl.server.node_id();
    let id3 = w3.tl.server.node_id();
    let outside = ds.output.node_id();
    let pos = root.node_absolute_position(LiveTL);
    let title = |tl: &dyn ToplevelNode| -> TestResult<_> {
        Ok(root.child_title_rect(tl)?.move_(pos.x1(), pos.y1()))
    };

    let t1 = title(&*w1.tl.server)?;
    let t2 = title(&*w2.tl.server)?;
    let t3 = title(&*w3.tl.server)?;
    let ty = t1.center().1;
    tassert_eq!(t2.center().1, ty);
    let between = |a: Rect, b: Rect| (a.center().0 + b.center().0) / 2;
    tassert_eq!(
        run.tile_drag_type(outside, t1.x1() + 1, ty),
        TestTdd::Insert {
            container: r,
            neighbor: id1,
            before: true,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, between(t1, t2), ty),
        TestTdd::Insert {
            container: r,
            neighbor: id2,
            before: true,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, between(t2, t3), ty),
        TestTdd::Insert {
            container: r,
            neighbor: id3,
            before: true,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, t3.x2() - 1, ty),
        TestTdd::Insert {
            container: r,
            neighbor: id3,
            before: false,
        },
    );
    tassert_eq!(run.tile_drag_type(id2, between(t2, t3), ty), TestTdd::None);
    tassert_eq!(run.tile_drag_type(id3, t3.x2() - 1, ty), TestTdd::None);
    tassert_eq!(run.tile_drag_type(id1, t1.x1() + 1, ty), TestTdd::None);

    let body = root.node_state[LiveTL]
        .mono_body
        .get()
        .move_(pos.x1(), pos.y1());
    let (bx, by) = body.center();
    let w = body.width();
    let h = body.height();
    tassert_eq!(
        run.tile_drag_type(outside, body.x1() + 1, by),
        TestTdd::Insert {
            container: r,
            neighbor: id2,
            before: true,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, body.x2() - 1, by),
        TestTdd::Insert {
            container: r,
            neighbor: id2,
            before: false,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, body.x1() + w * 3 / 10, by),
        TestTdd::Split {
            node: id2,
            split: ContainerSplit::Horizontal,
            before: true,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, body.x2() - w * 3 / 10, by),
        TestTdd::Split {
            node: id2,
            split: ContainerSplit::Horizontal,
            before: false,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, bx, body.y1() + h / 6),
        TestTdd::Split {
            node: id2,
            split: ContainerSplit::Vertical,
            before: true,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, bx, body.y2() - h / 6),
        TestTdd::Split {
            node: id2,
            split: ContainerSplit::Vertical,
            before: false,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, bx, by),
        TestTdd::Replace { node: id2 },
    );
    let res = run.tile_drag_destination(outside, bx, by);
    let Some(highlight) = res.highlight else {
        bail!("no highlight");
    };
    tassert!(highlight.contains(bx, by));
    tassert!(highlight.width() < w);
    tassert!(highlight.height() < h);
    tassert_eq!(run.tile_drag_type(id2, bx, by), TestTdd::None);
    tassert_eq!(run.tile_drag_type(id2, body.x1() + 1, by), TestTdd::None);

    root.set_mono_style(ContainerMonoStyle::Stacked);
    client.sync().await;
    let t1 = title(&*w1.tl.server)?;
    let t2 = title(&*w2.tl.server)?;
    let t3 = title(&*w3.tl.server)?;
    let tx = t1.center().0;
    tassert!(t1.y2() <= t2.y1());
    tassert!(t2.y2() <= t3.y1());
    tassert_eq!(
        run.tile_drag_type(outside, tx, t1.y1() + 1),
        TestTdd::Insert {
            container: r,
            neighbor: id1,
            before: true,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, tx, (t1.center().1 + t2.center().1) / 2),
        TestTdd::Insert {
            container: r,
            neighbor: id2,
            before: true,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, tx, t3.y2() - 1),
        TestTdd::Insert {
            container: r,
            neighbor: id3,
            before: false,
        },
    );
    let body = root.node_state[LiveTL]
        .mono_body
        .get()
        .move_(pos.x1(), pos.y1());
    tassert!(body.y1() >= t3.y2());
    tassert_eq!(
        run.tile_drag_type(outside, body.center().0, body.center().1),
        TestTdd::Replace { node: id2 },
    );

    root.set_mono_style(ContainerMonoStyle::Tabbed);
    w2.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    run.cfg.create_split(seat, Axis::Horizontal)?;
    client.sync().await;
    let nested = w2.tl.container_parent()?;
    let n = nested.node_id();
    tassert_ne!(n, r);
    let w4 = client.create_window().await?;
    w4.map2().await?;
    client.sync().await;
    tassert_eq!(w4.tl.container_parent()?.node_id(), n);
    tassert_eq!(
        root.node_state[LiveTL]
            .mono_child
            .get()
            .map(|c| c.node.node_id()),
        Some(n),
    );
    let body = root.node_state[LiveTL]
        .mono_body
        .get()
        .move_(pos.x1(), pos.y1());
    let b2 = nested.child_abs_body(&*w2.tl.server)?;
    tassert_eq!(
        run.tile_drag_type(outside, body.x1() + 1, b2.center().1),
        TestTdd::Insert {
            container: n,
            neighbor: id2,
            before: true,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, b2.center().0, b2.center().1),
        TestTdd::Replace { node: id2 },
    );
    tassert_eq!(
        run.tile_drag_type(n, b2.center().0, b2.center().1),
        TestTdd::None
    );

    Ok(())
}
