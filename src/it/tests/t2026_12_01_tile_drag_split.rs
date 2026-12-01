use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::test_utils::test_tile_drag::TestTdd;
use crate::it::testrun::TestRun;
use crate::tree::ContainerSplit;
use crate::tree::NodeBase;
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
    run.cfg.create_split(seat, Axis::Vertical)?;
    client.sync().await;
    let w4 = client.create_window().await?;
    w4.map2().await?;
    client.sync().await;

    let root = w1.tl.container_parent()?;
    let nested = w3.tl.container_parent()?;
    tassert_eq!(w4.tl.container_parent()?.node_id(), nested.node_id());
    tassert_eq!(
        root.child_ids(),
        vec![
            w1.tl.server.node_id(),
            w2.tl.server.node_id(),
            nested.node_id(),
        ],
    );
    tassert_eq!(
        root.node_state[LiveTL].split.get(),
        ContainerSplit::Horizontal
    );

    let r = root.node_id();
    let n = nested.node_id();
    let id1 = w1.tl.server.node_id();
    let id2 = w2.tl.server.node_id();
    let id3 = w3.tl.server.node_id();
    let id4 = w4.tl.server.node_id();
    let outside = ds.output.node_id();

    let b1 = root.child_abs_body(&*w1.tl.server)?;
    let b2 = root.child_abs_body(&*w2.tl.server)?;
    let bn = root.child_abs_body(&*nested)?;
    let b3 = nested.child_abs_body(&*w3.tl.server)?;
    let b4 = nested.child_abs_body(&*w4.tl.server)?;
    let (cx1, cy1) = b1.center();

    tassert_eq!(
        run.tile_drag_type(outside, b1.x1() + 1, cy1),
        TestTdd::Insert {
            container: r,
            neighbor: id1,
            before: true,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, cx1, cy1),
        TestTdd::Replace { node: id1 },
    );
    tassert_eq!(
        run.tile_drag_type(outside, cx1, b1.y1() + 2),
        TestTdd::Split {
            node: id1,
            split: ContainerSplit::Vertical,
            before: true,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, cx1, b1.y2() - 2),
        TestTdd::Split {
            node: id1,
            split: ContainerSplit::Vertical,
            before: false,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, b1.x2() - 1, cy1),
        TestTdd::Insert {
            container: r,
            neighbor: id2,
            before: true,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, bn.x2() - 1, cy1),
        TestTdd::Insert {
            container: r,
            neighbor: n,
            before: false,
        },
    );

    let (cx3, cy3) = b3.center();
    let (_, cy4) = b4.center();
    tassert_eq!(
        run.tile_drag_type(outside, cx3, b3.y1() + 1),
        TestTdd::Insert {
            container: n,
            neighbor: id3,
            before: true,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, b3.x1() + b3.width() * 3 / 10, cy3),
        TestTdd::Split {
            node: id3,
            split: ContainerSplit::Horizontal,
            before: true,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, b3.x2() - b3.width() * 3 / 10, cy3),
        TestTdd::Split {
            node: id3,
            split: ContainerSplit::Horizontal,
            before: false,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, cx3, cy3),
        TestTdd::Replace { node: id3 },
    );
    tassert_eq!(
        run.tile_drag_type(outside, cx3, b3.y2() - 1),
        TestTdd::Insert {
            container: n,
            neighbor: id4,
            before: true,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, cx3, b4.y2() - 1),
        TestTdd::Insert {
            container: n,
            neighbor: id4,
            before: false,
        },
    );

    tassert_eq!(run.tile_drag_type(r, cx1, cy1), TestTdd::None);
    tassert_eq!(run.tile_drag_type(n, cx3, cy3), TestTdd::None);
    tassert_eq!(run.tile_drag_type(id1, cx1, cy1), TestTdd::None);
    tassert_eq!(run.tile_drag_type(id1, b2.x1() + 1, cy1), TestTdd::None);
    tassert_eq!(run.tile_drag_type(id4, cx3, cy4), TestTdd::None);
    tassert_eq!(
        run.tile_drag_type(id4, cx3, b3.y1() + 1),
        TestTdd::Insert {
            container: n,
            neighbor: id3,
            before: true,
        },
    );

    nested.set_split(ContainerSplit::Horizontal);
    client.sync().await;
    let bn = root.child_abs_body(&*nested)?;
    let b3 = nested.child_abs_body(&*w3.tl.server)?;
    let b4 = nested.child_abs_body(&*w4.tl.server)?;
    let (_, cyn) = bn.center();
    tassert_eq!(
        run.tile_drag_type(outside, bn.x1() + 1, cyn),
        TestTdd::Insert {
            container: r,
            neighbor: n,
            before: true,
        },
    );
    tassert_eq!(
        run.tile_drag_type(outside, b3.center().0, cyn),
        TestTdd::Replace { node: id3 },
    );
    tassert_eq!(
        run.tile_drag_type(outside, b4.x2() - 1, cyn),
        TestTdd::Insert {
            container: r,
            neighbor: n,
            before: false,
        },
    );

    Ok(())
}
