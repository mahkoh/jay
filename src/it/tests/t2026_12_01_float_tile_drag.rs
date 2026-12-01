use crate::ifs::wl_seat::BTN_LEFT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::FlattenContainer;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let tiled1 = client.create_window().await?;
    tiled1.map2().await?;
    let tiled2 = client.create_window().await?;
    tiled2.map2().await?;
    let win = client.create_window().await?;
    win.map2().await?;
    win.set_floating(true);
    client.sync().await;

    let float = win.tl.float_parent()?;
    let float_child = || float.node_state[LiveTL].child.get().map(|c| c.node_id());
    let container = tiled1.tl.container_parent()?;
    let cpos = container.node_absolute_position(LiveTL);
    let title = container.child_title_rect(&*tiled1.tl.server)?;
    let (tx, ty) = title.move_(cpos.x1(), cpos.y1()).center();
    let fpos = float.node_state[LiveTL].position.get();
    tassert!(!fpos.contains(tx, ty));

    let bw = float.node_state[LiveTL].theme.sizes.border_width.get();
    let (dx, dy) = (fpos.x2() - bw - 5, fpos.center().1);

    ds.mouse.abs(&ds.connector, tx as f64, ty as f64);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    ds.mouse.abs(&ds.connector, (dx - 1) as f64, dy as f64);
    client.sync().await;
    ds.mouse.abs(&ds.connector, dx as f64, dy as f64);
    client.sync().await;
    drop(click);
    client.sync().await;

    let inner = win.tl.container_parent()?;
    tassert_eq!(float_child(), Some(inner.node_id()));
    tassert_eq!(
        inner.child_ids(),
        vec![win.tl.server.node_id(), tiled1.tl.server.node_id()],
    );
    tassert_eq!(
        tiled2.tl.container_parent()?.child_ids(),
        vec![tiled2.tl.server.node_id()],
    );

    run.state.set_flatten_container(FlattenContainer::OnRemove);
    tiled1.tl.core.destroy();
    client.sync().await;
    tassert_eq!(float_child(), Some(win.tl.server.node_id()));
    tassert!(win.tl.float_parent().is_ok());

    Ok(())
}
