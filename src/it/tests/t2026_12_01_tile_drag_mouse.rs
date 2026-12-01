use crate::ifs::wl_seat::BTN_LEFT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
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
    let pos = root.node_absolute_position(LiveTL);
    let ws1 = w1.workspace_id();

    let t1 = root
        .child_title_rect(&*w1.tl.server)?
        .move_(pos.x1(), pos.y1());
    let b3 = root.child_abs_body(&*w3.tl.server)?;
    ds.move_to(t1.center().0, t1.center().1);
    client.sync().await;
    {
        let _click = ds.mouse.click(BTN_LEFT);
        client.sync().await;
        ds.move_to(t1.center().0 + 5, t1.center().1 + 5);
        client.sync().await;
        ds.move_to(b3.x2() - 1, b3.center().1);
        client.sync().await;
    }
    client.sync().await;
    tassert_eq!(
        root.child_ids(),
        vec![
            w2.tl.server.node_id(),
            w3.tl.server.node_id(),
            w1.tl.server.node_id(),
        ],
    );

    let t2 = root
        .child_title_rect(&*w2.tl.server)?
        .move_(pos.x1(), pos.y1());
    let (x2, y2) = (t2.x1() + 2, t2.y1() + 2);
    tassert!(t2.contains(x2, y2));
    ds.move_to(x2, y2);
    client.sync().await;
    {
        let _click = ds.mouse.click(BTN_LEFT);
        client.sync().await;
        run.cfg.show_workspace(seat, "2")?;
        client.sync().await;
        ds.move_to(x2 + 1, y2 + 1);
        client.sync().await;
    }
    client.sync().await;
    tassert_eq!(w1.workspace_id(), ws1);
    tassert_ne!(w2.workspace_id(), ws1);
    tassert_ne!(w2.tl.container_parent()?.node_id(), root.node_id());
    tassert_eq!(
        root.child_ids(),
        vec![w3.tl.server.node_id(), w1.tl.server.node_id()],
    );

    run.cfg.show_workspace(seat, "")?;
    client.sync().await;
    tassert!(root.node_visible(LiveTL));
    let b3 = root.child_abs_body(&*w3.tl.server)?;
    let b1 = root.child_abs_body(&*w1.tl.server)?;
    tassert!(b3.x2() < b1.x1());
    let (sx, sy) = (b1.x1() - 1, b1.center().1);
    ds.move_to(sx, sy);
    client.sync().await;
    tassert_eq!(
        ds.seat.pointer_node().map(|n| n.node_id()),
        Some(root.node_id())
    );
    {
        let _click = ds.mouse.click(BTN_LEFT);
        client.sync().await;
        run.cfg.show_workspace(seat, "2")?;
        client.sync().await;
        ds.move_to(sx + 1, sy + 1);
        client.sync().await;
    }
    client.sync().await;
    tassert_eq!(w1.workspace_id(), ws1);
    tassert_eq!(w3.workspace_id(), ws1);
    tassert_eq!(
        root.child_ids(),
        vec![w3.tl.server.node_id(), w1.tl.server.node_id()],
    );

    Ok(())
}
