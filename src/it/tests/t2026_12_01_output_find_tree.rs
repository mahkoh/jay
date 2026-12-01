use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::wl_seat::WorkspaceSelector;
use crate::ifs::wl_surface::zwlr_layer_surface_v1::ZwlrLayerSurfaceV1;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_layer_surface::TestLayerShellExt;
use crate::it::testrun::DefaultSetup;
use crate::it::testrun::TestRun;
use crate::tree::FindTreeUsecase;
use crate::tree::NodeBase;
use crate::tree::NodeVisitorBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::WorkspaceNode;
use crate::utils::clonecell::CloneCell;
use crate::wire::XdgSurfaceId;
use crate::wire::ZwlrLayerSurfaceV1Id;
use std::rc::Rc;

testcase!();

const LAYER_TOP: u32 = 2;
const ANCHOR_TOP: u32 = 1;
const ANCHOR_LEFT: u32 = 4;

#[derive(Default)]
struct Visitor {
    layer_surfaces: Vec<ZwlrLayerSurfaceV1Id>,
}

impl NodeVisitorBase for Visitor {
    fn visit_layer_surface(&mut self, node: &Rc<ZwlrLayerSurfaceV1>) {
        self.layer_surfaces.push(node.id);
    }
}

struct Selector(CloneCell<Option<Rc<WorkspaceNode>>>);

impl WorkspaceSelector for Rc<Selector> {
    fn set(&self, ws: Rc<WorkspaceNode>) {
        self.0.set(Some(ws));
    }
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;

    let client = run.create_client()?;
    let win1 = client.create_window().await?;
    win1.map2().await?;
    client.sync().await;

    let Some(ws1) = run.state.workspaces.get("1") else {
        bail!("workspace 1 does not exist");
    };
    let (wx, wy) = win1.tl.server.node_absolute_position(LiveTL).center();
    let pointer_at = async |x: i32, y: i32| {
        move_to(&ds, x, y);
        client.sync().await;
        ds.seat.pointer_node().map(|n| n.node_id())
    };
    let w1 = win1.surface.server.node_id();
    tassert_eq!(pointer_at(wx, wy).await, Some(w1));

    let mut tree = vec![];
    ds.output
        .node_find_tree_at(wx, wy, &mut tree, FindTreeUsecase::SelectToplevelOrPopup);
    tassert_eq!(
        tree.last().map(|n| n.node.node_id()),
        Some(win1.tl.server.node_id())
    );

    let selector = Rc::new(Selector(Default::default()));
    ds.seat.select_workspace(selector.clone());
    tassert_eq!(pointer_at(wx + 1, wy).await, Some(ws1.node_id()));
    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    tassert_eq!(selector.0.get().map(|ws| ws.id), Some(ws1.id));
    tassert_eq!(pointer_at(wx, wy).await, Some(w1));

    let overlay = run.state.create_overlay_workspace("o");
    run.state.show_workspace2(None, &ds.output, &overlay);
    client.sync().await;
    tassert_eq!(pointer_at(wx + 1, wy).await, Some(w1));

    let win2 = client.create_window().await?;
    win2.map2().await?;
    tassert_eq!(win2.workspace_id(), Some(overlay.id));
    ds.seat.focus_node(win2.tl.server.clone());
    run.cfg.set_fullscreen(ds.seat.id(), true)?;
    win2.map2().await?;
    client.sync().await;
    tassert!(overlay.node_state[LiveTL].fullscreen.is_some());
    let w2 = win2.surface.server.node_id();
    tassert_eq!(pointer_at(wx, wy).await, Some(w2));
    tassert_eq!(pointer_at(1, 1).await, Some(w2));
    run.cfg.set_fullscreen(ds.seat.id(), false)?;
    ds.output.hide_overlay();
    client.sync().await;
    tassert_eq!(pointer_at(wx, wy).await, Some(w1));

    let surface = client.create_surface_ext().await?;
    let ls = client.create_layer_surface(surface.id, LAYER_TOP, "find-tree");
    ls.set_size(100, 100);
    ls.set_anchor(ANCHOR_TOP | ANCHOR_LEFT);
    surface.commit();
    client.sync().await;
    let Some(configure) = ls.configure.get() else {
        bail!("layer surface was not configured");
    };
    ls.ack_configure(configure.serial);
    surface.map(100, 100).await?;
    client.sync().await;
    tassert_eq!(ds.output.layers[LAYER_TOP as usize].iter().count(), 1);

    let mut visitor = Visitor::default();
    ds.output.node_visit_children(&mut visitor);
    tassert_eq!(visitor.layer_surfaces, [ls.id]);

    let (lx, ly) = surface.server.node_absolute_position(LiveTL).center();
    tassert_eq!(pointer_at(lx, ly).await, Some(surface.server.node_id()));

    let popup_surface = client.create_surface_ext().await?;
    let popup_xdg = client.create_xdg_surface(popup_surface.id);
    let positioner = client.create_xdg_positioner();
    positioner.set_size(50, 50);
    positioner.set_anchor_rect(25, 25, 1, 1);
    let popup = client.send_xdg_surface_get_popup(popup_xdg.id, XdgSurfaceId::NONE, positioner.id);
    client.send_zwlr_layer_surface_v1_get_popup(ls.id, popup);
    popup_surface.commit();
    client.sync().await;
    let Some(serial) = popup_xdg.last_serial.take() else {
        bail!("popup was not configured");
    };
    popup_xdg.ack_configure(serial);
    popup_surface.map(50, 50).await?;
    client.sync().await;
    let popup_pos = popup_surface.server.node_absolute_position(LiveTL);
    tassert!(popup_pos.x1() >= 0 && popup_pos.y1() >= 0);
    let (px, py) = popup_pos.center();
    tassert_eq!(
        pointer_at(px, py).await,
        Some(popup_surface.server.node_id())
    );

    Ok(())
}

fn move_to(ds: &DefaultSetup, x: i32, y: i32) {
    ds.mouse.abs(&ds.connector, x as f64, y as f64);
}
