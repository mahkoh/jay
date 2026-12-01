use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::NodeId;
use crate::tree::TddType;
use crate::tree::TileDragDestination;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::WorkspaceNodeId;
use std::rc::Rc;

testcase!();

#[derive(Debug, PartialEq)]
enum Dest {
    None,
    Replace(NodeId),
    Split(NodeId),
    Insert(NodeId),
    NewWorkspace,
    NewContainer(WorkspaceNodeId),
    MoveToWorkspace(WorkspaceNodeId),
    MoveToNewWorkspace,
}

fn dest(d: Option<TileDragDestination>) -> Dest {
    let Some(d) = d else {
        return Dest::None;
    };
    match d.ty {
        TddType::Replace(n) => Dest::Replace(n.node_id()),
        TddType::Split { node, .. } => Dest::Split(node.node_id()),
        TddType::Insert { neighbor, .. } => Dest::Insert(neighbor.node_id()),
        TddType::NewWorkspace { .. } => Dest::NewWorkspace,
        TddType::NewContainer { workspace } => Dest::NewContainer(workspace.id),
        TddType::MoveToWorkspace { workspace } => Dest::MoveToWorkspace(workspace.id),
        TddType::MoveToNewWorkspace { .. } => Dest::MoveToNewWorkspace,
    }
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;

    let client = run.create_client()?;
    let win1 = client.create_window().await?;
    win1.map2().await?;
    let win2 = client.create_window().await?;
    win2.map2().await?;
    client.sync().await;

    let Some(ws1) = run.state.workspaces.get("1") else {
        bail!("workspace 1 does not exist");
    };
    let source = win1.tl.server.node_id();
    let output = &ds.output;
    let ns = &output.node_state[LiveTL];
    let at = |x: i32, y: i32| dest(output.tile_drag_destination(source, x, y));

    let bar = ns.rects.bar_with_separator.get();
    let ws_rect = ns.rects.workspace.get();
    let title_x = output.render_data.borrow().titles[0].x1 + 1;
    let (w2x, w2y) = win2.tl.server.node_absolute_position(LiveTL).center();

    tassert_eq!(at(title_x, bar.y1() + 1), Dest::MoveToWorkspace(ws1.id));
    tassert_eq!(at(bar.x2() - 2, bar.y1() + 1), Dest::MoveToNewWorkspace);
    let on_win2 = at(w2x, w2y);
    tassert_ne!(&on_win2, &Dest::None);

    let popup_surface = client.create_surface_ext().await?;
    let popup_xdg = client.create_xdg_surface(popup_surface.id);
    let positioner = client.create_xdg_positioner();
    positioner.set_size(10, 10);
    positioner.set_anchor_rect(0, 0, 1, 1);
    popup_xdg.create_popup(&win2.xdg, &positioner).await?;
    popup_surface.commit();
    client.sync().await;
    let Some(serial) = popup_xdg.last_serial.take() else {
        bail!("popup was not configured");
    };
    popup_xdg.ack_configure(serial);
    popup_surface.map(10, 10).await?;
    client.sync().await;
    tassert!(popup_surface.server.node_visible(LiveTL));
    tassert_eq!(at(w2x, w2y), on_win2);
    tassert_eq!(at(ws_rect.x2() + 100, w2y), Dest::None);

    run.cfg.show_workspace(ds.seat.id(), "2")?;
    client.sync().await;
    let Some(ws2) = ns.workspace.get() else {
        bail!("output has no workspace");
    };
    tassert_eq!(at(w2x, w2y), Dest::NewContainer(ws2.id));

    let win3 = client.create_window().await?;
    win3.map2().await?;
    win3.set_floating(true);
    client.sync().await;
    let float = win3.tl.float_parent()?;
    let (fx, fy) = float.node_absolute_position(LiveTL).center();
    tassert_ne!(at(fx, fy), Dest::NewContainer(ws2.id));
    tassert_eq!(at(title_x, bar.y1() + 1), Dest::MoveToWorkspace(ws1.id));
    tassert_eq!(
        dest(float.tile_drag_destination(source, fx, fy)),
        at(fx, fy),
    );
    win3.set_floating(false);
    client.sync().await;

    ds.seat.focus_node(win3.tl.server.clone());
    run.cfg.set_fullscreen(ds.seat.id(), true)?;
    client.sync().await;
    tassert_eq!(at(w2x, w2y), Dest::None);
    run.cfg.set_fullscreen(ds.seat.id(), false)?;
    client.sync().await;

    let overlay = run.state.create_overlay_workspace("o");
    run.state.show_workspace2(None, output, &overlay);
    client.sync().await;
    tassert_eq!(at(w2x, w2y), Dest::NewContainer(overlay.id));
    tassert_eq!(at(title_x, bar.y1() + 1), Dest::MoveToWorkspace(ws1.id));

    let win4 = client.create_window().await?;
    win4.map2().await?;
    client.sync().await;
    tassert_eq!(win4.workspace_id(), Some(overlay.id));
    win4.set_floating(false);
    client.sync().await;
    tassert!(overlay.node_state[LiveTL].container.is_some());
    let d = at(w2x, w2y);
    tassert_ne!(&d, &Dest::None);
    tassert_ne!(&d, &Dest::NewContainer(overlay.id));

    ds.seat.focus_node(win4.tl.server.clone());
    run.cfg.set_fullscreen(ds.seat.id(), true)?;
    client.sync().await;
    tassert!(overlay.node_state[LiveTL].fullscreen.is_some());
    tassert_eq!(at(w2x, w2y), Dest::None);

    Ok(())
}
