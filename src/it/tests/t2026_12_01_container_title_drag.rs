use crate::ifs::wl_seat::BTN_LEFT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::Axis;
use std::rc::Rc;

testcase!();

/// Test dragging a title of a child that is replaced while the button is held
/// onto the titles of a mono container.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.state.double_click_distance.set(-1);
    let seat_id = ds.seat.id();

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    client.sync().await;
    run.cfg.create_split(seat_id, Axis::Horizontal)?;
    client.sync().await;
    let root = w1.tl.container_parent()?;
    let c = w2.tl.container_parent()?;
    tassert_ne!(root.node_id(), c.node_id());
    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;
    tassert_eq!(w3.tl.container_parent()?.node_id(), c.node_id());
    run.cfg.set_mono(seat_id, true)?;
    client.sync().await;
    tassert!(c.is_mono());

    let rpos = root.node_absolute_position(LiveTL);
    let t1 = root.child_title_rect(&*w1.tl.server)?;
    let x = rpos.x1() + t1.x1() + 5;
    let y = rpos.y1() + t1.y1() + 2;
    ds.mouse.abs(&ds.connector, x as f64, y as f64);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        w1.surface.server.node_id(),
    );

    run.cfg.create_split(seat_id, Axis::Vertical)?;
    client.sync().await;
    let inner = w1.tl.container_parent()?;
    tassert_ne!(inner.node_id(), root.node_id());
    tassert_eq!(root.child_ids(), vec![inner.node_id(), c.node_id()]);

    ds.mouse.abs(&ds.connector, (x + 1) as f64, y as f64);
    client.sync().await;
    ds.mouse.abs(&ds.connector, (x + 10) as f64, y as f64);
    client.sync().await;

    let cpos = c.node_absolute_position(LiveTL);
    let ct2 = c.child_title_rect(&*w2.tl.server)?;
    ds.mouse.abs(
        &ds.connector,
        (cpos.x1() + ct2.x1() + ct2.width() * 3 / 8) as f64,
        (cpos.y1() + ct2.y1() + 2) as f64,
    );
    client.sync().await;
    drop(click);
    client.sync().await;

    tassert_eq!(
        c.child_ids(),
        vec![
            inner.node_id(),
            w2.tl.server.node_id(),
            w3.tl.server.node_id(),
        ],
    );
    tassert_eq!(inner.child_ids(), vec![w1.tl.server.node_id()]);

    Ok(())
}
