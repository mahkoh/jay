use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::wl_surface::WlSurface;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_icon_surface::TestIconSurfaceFactoryExt;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::theme::Color;
use crate::tree::ContainingNode;
use crate::tree::NodeBase;
use crate::tree::NodeLayerLink;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::WorkspaceType;
use crate::wire::XdgToplevelId;
use std::rc::Rc;

testcase!();

async fn create_icon(client: &TestClient, tl: XdgToplevelId) -> TestResult<Rc<WlSurface>> {
    let factory = client.create_icon_surface_factory(tl);
    client.sync().await;
    tassert_eq!(factory.surfaces.borrow().len(), 1);
    let icon = factory.surfaces.borrow()[0].clone();
    let buffer = client.create_single_pixel_buffer(Color::from_srgb(255, 0, 0));
    client.send_wl_surface_attach(icon.wl_surface, buffer.id, 0, 0);
    client.send_wl_surface_commit(icon.wl_surface);
    client.sync().await;
    Ok(client.client.lookup(icon.wl_surface)?)
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.state.double_click_distance.set(-1);
    run.cfg.show_workspace(ds.seat.id(), "1")?;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    win.set_floating(true);
    client.sync().await;

    let float = win.tl.float_parent()?;
    let icon = create_icon(&client, win.tl.core.id).await?;
    tassert!(float.node_state[LiveTL].toplevel_icon.is_some());

    let theme = &float.node_state[LiveTL].theme;
    let bw = theme.sizes.border_width.get();
    let th = theme.sizes.title_height.get();
    let start = Rect::new_sized(200, 150, 300, 200).unwrap();
    float.set_position(start);
    client.sync().await;

    let ws_name = || float.node_workspace().map(|w| w.name.to_string());
    let icon_ws = || icon.node_workspace().map(|w| w.id);

    ds.mouse.abs(
        &ds.connector,
        (start.x1() + 150) as f64,
        (start.y1() + bw + th / 2) as f64,
    );
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;

    run.cfg.show_workspace(ds.seat.id(), "2")?;
    client.sync().await;
    tassert_eq!(ws_name(), Some("2".to_string()));
    tassert_eq!(icon_ws(), float.node_workspace().map(|w| w.id));
    tassert!(float.node_visible(LiveTL));

    float.clone().cnode_set_pinned(true);
    client.sync().await;
    run.cfg.show_workspace(ds.seat.id(), "3")?;
    client.sync().await;
    tassert_eq!(ws_name(), Some("3".to_string()));
    tassert!(float.cnode_pinned());

    let overlay = run.state.create_overlay_workspace("o1");
    run.state.show_workspace2(None, &ds.output, &overlay);
    client.sync().await;
    tassert_eq!(ws_name(), Some("o1".to_string()));
    tassert_eq!(
        float.node_state[LiveTL].workspace_ty.get(),
        WorkspaceType::Overlay,
    );
    tassert!(matches!(
        float.node_layer(),
        NodeLayerLink::OverlayStacked(_)
    ));
    tassert_eq!(icon_ws(), Some(overlay.id));

    drop(click);
    client.sync().await;
    tassert_eq!(ws_name(), Some("o1".to_string()));
    tassert!(float.node_visible(LiveTL));

    ds.output.hide_overlay();
    client.sync().await;
    tassert_eq!(ws_name(), Some("3".to_string()));
    tassert_eq!(
        float.node_state[LiveTL].workspace_ty.get(),
        WorkspaceType::Normal,
    );
    tassert!(matches!(float.node_layer(), NodeLayerLink::Stacked(_)));
    tassert!(float.cnode_pinned());
    tassert!(float.node_visible(LiveTL));

    win.set_floating(false);
    client.sync().await;
    tassert!(win.tl.float_parent().is_err());
    win.set_floating(true);
    client.sync().await;
    let float = win.tl.float_parent()?;
    tassert!(float.cnode_pinned());
    tassert!(float.node_state[LiveTL].pinned.get());

    Ok(())
}
