use crate::ifs::wl_seat::BTN_LEFT;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_xdg_popup::TestXdgPopup;
use crate::it::test_ifs::test_xdg_surface::TestXdgSurface;
use crate::it::test_utils::test_surface_ext::TestSurfaceExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::NodeId;
use crate::tree::NodesStack;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

fn contains(stack: &NodesStack, id: NodeId) -> bool {
    stack.stacked.iter().any(|n| n.node_id() == id)
}

fn last(stack: &NodesStack) -> Option<NodeId> {
    stack.stacked.last().map(|n| n.node_id())
}

async fn create_popup(
    client: &TestClient,
    parent: &TestXdgSurface,
) -> TestResult<(TestSurfaceExt, Rc<TestXdgSurface>, Rc<TestXdgPopup>)> {
    let positioner = client.create_xdg_positioner();
    positioner.set_size(20, 20);
    positioner.set_anchor_rect(0, 0, 1, 1);
    let surface = client.create_surface_ext().await?;
    let xdg = client.create_xdg_surface(surface.id);
    let popup = xdg.create_popup(parent, &positioner).await?;
    surface.commit();
    client.sync().await;
    Ok((surface, xdg, popup))
}

async fn map_popup(
    client: &TestClient,
    surface: &TestSurfaceExt,
    xdg: &TestXdgSurface,
) -> TestResult {
    let Some(serial) = xdg.last_serial.take() else {
        bail!("The popup was not configured");
    };
    xdg.ack_configure(serial);
    surface.map(20, 20).await?;
    client.sync().await;
    Ok(())
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat_id = ds.seat.id();
    let stacked = &run.state.root.stacked;

    let client = run.create_client()?;
    let a = client.create_window().await?;
    a.map2().await?;
    a.set_floating(true);
    let b = client.create_window().await?;
    b.map2().await?;
    b.set_floating(true);
    client.sync().await;
    let fa = a.tl.float_parent()?;
    let fb = b.tl.float_parent()?;
    fa.set_position(fa.node_state[LiveTL].position.get().at_point(10, 40));
    client.sync().await;
    let (x, y) = a.tl.server.node_absolute_position(LiveTL).center();
    fb.set_position(
        fb.node_state[LiveTL]
            .position
            .get()
            .at_point(x + 10, y + 10),
    );
    client.sync().await;

    let (_popup_surface, _popup_xdg, popup) = create_popup(&client, &a.xdg).await?;
    tassert!(!contains(stacked, popup.server.node_id()));
    tassert_eq!(last(stacked), Some(fb.node_id()));

    ds.move_to(x, y);
    client.sync().await;
    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    tassert_eq!(last(stacked), Some(fa.node_id()));
    tassert!(!contains(stacked, popup.server.node_id()));

    run.cfg.show_workspace(seat_id, "other")?;
    client.sync().await;
    tassert!(!a.tl.server.node_visible(LiveTL));
    run.cfg.show_workspace(seat_id, "")?;
    client.sync().await;
    tassert!(a.tl.server.node_visible(LiveTL));
    tassert!(!contains(stacked, popup.server.node_id()));

    let overlay = run.state.create_overlay_workspace("overlay");
    run.state.show_workspace2(None, &ds.output, &overlay);
    let c = client.create_window().await?;
    c.map2().await?;
    let fc = c.tl.float_parent()?;
    let (c_popup_surface, c_popup_xdg, c_popup) = create_popup(&client, &c.xdg).await?;
    map_popup(&client, &c_popup_surface, &c_popup_xdg).await?;
    let in_overlay = &run.state.root.stacked_in_overlay;
    tassert!(contains(in_overlay, fc.node_id()));
    tassert!(contains(in_overlay, c_popup.server.node_id()));
    tassert!(!contains(stacked, fc.node_id()));

    let window = run.cfg.get_keyboard_window(seat_id)?;
    run.cfg.set_window_float_pinned(window, true)?;
    client.sync().await;
    tassert!(run.cfg.get_window_float_pinned(window)?);

    ds.output.hide_overlay();
    client.sync().await;
    tassert!(!contains(in_overlay, fc.node_id()));
    tassert!(!contains(in_overlay, c_popup.server.node_id()));
    tassert!(contains(stacked, fc.node_id()));
    tassert!(contains(stacked, c_popup.server.node_id()));

    Ok(())
}
