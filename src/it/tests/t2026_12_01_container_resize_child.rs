use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainerSplit;
use crate::tree::ContainingNode;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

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
    let t1 = &*w1.tl.server;
    let t2 = &*w2.tl.server;
    let t3 = &*w3.tl.server;

    let b1 = root.child_abs_body(t1)?;
    let b2 = root.child_abs_body(t2)?;
    let b3 = root.child_abs_body(t3)?;
    root.clone()
        .cnode_resize_child(t2, Some(b2.x1() - 20), None, Some(b2.x2() + 20), None);
    client.sync().await;
    let n1 = root.child_abs_body(t1)?;
    let n2 = root.child_abs_body(t2)?;
    let n3 = root.child_abs_body(t3)?;
    tassert!((n2.x1() - (b2.x1() - 20)).abs() <= 1);
    tassert!((n2.x2() - (b2.x2() + 20)).abs() <= 1);
    tassert!(n1.width() < b1.width());
    tassert!(n3.width() < b3.width());
    tassert_eq!(n1.x1(), b1.x1());
    tassert_eq!(n3.x2(), b3.x2());

    root.clone()
        .cnode_resize_child(t1, Some(n1.x1() - 10), Some(n1.y1() - 10), None, None);
    root.clone()
        .cnode_resize_child(t3, None, None, Some(n3.x2() + 10), Some(n3.y2() + 10));
    root.clone()
        .cnode_resize_child(t2, None, Some(n2.y1() + 10), None, Some(n2.y2() - 10));
    root.clone().cnode_resize_child(t2, None, None, None, None);
    root.clone()
        .cnode_resize_child(&*ds.output, Some(0), Some(0), Some(1), Some(1));
    client.sync().await;
    tassert_eq!(root.node_absolute_position(LiveTL), pos);
    tassert_eq!(root.child_abs_body(t1)?, n1);
    tassert_eq!(root.child_abs_body(t2)?, n2);
    tassert_eq!(root.child_abs_body(t3)?, n3);

    root.clone()
        .cnode_resize_child(t2, Some(n2.x1()), None, Some(n2.x2()), None);
    client.sync().await;
    tassert_eq!(root.child_abs_body(t2)?, n2);

    root.set_split(ContainerSplit::Vertical);
    client.sync().await;
    let b1 = root.child_abs_body(t1)?;
    let b2 = root.child_abs_body(t2)?;
    let b3 = root.child_abs_body(t3)?;
    root.clone()
        .cnode_resize_child(t2, None, Some(b2.y1() - 15), None, Some(b2.y2() + 15));
    client.sync().await;
    let n1 = root.child_abs_body(t1)?;
    let n2 = root.child_abs_body(t2)?;
    let n3 = root.child_abs_body(t3)?;
    tassert!((n2.y1() - (b2.y1() - 15)).abs() <= 1);
    tassert!((n2.y2() - (b2.y2() + 15)).abs() <= 1);
    tassert!(n1.height() < b1.height());
    tassert!(n3.height() < b3.height());
    tassert_eq!(n1.y1(), b1.y1());
    tassert_eq!(n3.y2(), b3.y2());

    root.clone()
        .cnode_resize_child(t1, Some(n1.x1() - 10), Some(n1.y1() - 10), None, None);
    root.clone()
        .cnode_resize_child(t3, None, None, Some(n3.x2() + 10), Some(n3.y2() + 10));
    root.clone()
        .cnode_resize_child(t1, None, None, None, Some(n1.y2()));
    client.sync().await;
    tassert_eq!(root.node_absolute_position(LiveTL), pos);
    tassert_eq!(root.child_abs_body(t1)?, n1);
    tassert_eq!(root.child_abs_body(t3)?, n3);

    root.clone()
        .cnode_resize_child(t2, None, Some(pos.y1()), None, Some(pos.y2()));
    client.sync().await;
    let n1 = root.child_abs_body(t1)?;
    let n2 = root.child_abs_body(t2)?;
    let n3 = root.child_abs_body(t3)?;
    tassert_eq!(n1.height(), 0);
    tassert_eq!(n3.height(), 0);
    tassert!(n2.y1() > n1.y2());
    tassert!(n2.y2() < n3.y1());

    Ok(())
}
