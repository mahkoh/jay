use crate::ifs::wl_seat::BTN_RIGHT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_icon_surface::TestIconSurfaceFactoryExt;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainingNode;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::WlOutputId;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat_id = ds.seat.id();

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    client.sync().await;

    let ws = ds.output.workspace2()?;
    let root = w1.tl.container_parent()?;
    tassert!(root.tl_data().is_root_container[LiveTL].get());
    tassert_eq!(
        root.tl_data().parent.get().map(|p| p.node_id()),
        Some(ws.node_id()),
    );
    let root_pos = root.node_absolute_position(LiveTL);
    let w1_pos = w1.tl.server.node_absolute_position(LiveTL);
    tassert!(w1_pos.y1() > 5);

    run.cfg.set_window_management_enabled(seat_id, true)?;
    client.sync().await;
    ds.move_to(w1_pos.x1() + 10, w1_pos.y1() + 10);
    client.sync().await;
    let click = ds.mouse.click(BTN_RIGHT);
    client.sync().await;
    ds.move_to(w1_pos.x1() + 10, w1_pos.y1() + 5);
    client.sync().await;
    drop(click);
    client.sync().await;
    run.cfg.set_window_management_enabled(seat_id, false)?;
    client.sync().await;
    tassert_eq!(root.node_absolute_position(LiveTL), root_pos);
    tassert_eq!(w1.tl.server.node_absolute_position(LiveTL), w1_pos);

    root.clone()
        .cnode_set_child_position(&*w1.tl.server, root_pos.x1() + 7, root_pos.y1() + 9);
    client.sync().await;
    tassert_eq!(root.node_absolute_position(LiveTL), root_pos);
    tassert_eq!(w1.tl.server.node_absolute_position(LiveTL), w1_pos);

    let window = run.cfg.get_keyboard_window(seat_id)?;
    let container = run.cfg.get_window_parent(window)?;
    tassert!(!run.cfg.get_window_float_pinned(container)?);
    run.cfg.set_window_float_pinned(container, true)?;
    client.sync().await;
    tassert!(!run.cfg.get_window_float_pinned(container)?);
    tassert!(!root.cnode_pinned());

    client.send_xdg_toplevel_set_fullscreen(w2.tl.core.id, WlOutputId::NONE);
    client.sync().await;
    tassert!(w2.tl.server.tl_data().is_fullscreen[LiveTL].get());
    tassert_eq!(
        w2.tl.server.tl_data().parent.get().map(|p| p.node_id()),
        Some(ws.node_id()),
    );
    tassert!(!w2.tl.server.has_icon_factory());
    let _factory = client.create_icon_surface_factory(w2.tl.core.id);
    client.sync().await;
    tassert!(w2.tl.server.has_icon_factory());

    Ok(())
}
