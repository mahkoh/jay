use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::wl_seat::BTN_MIDDLE;
use crate::ifs::wl_seat::BTN_RIGHT;
use crate::ifs::wl_seat::ToplevelSelector;
use crate::ifs::wl_seat::WorkspaceSelector;
use crate::ifs::wl_surface::xdg_surface::xdg_toplevel::ResizeEdges;
use crate::ifs::xdg_positioner::ANCHOR_BOTTOM_RIGHT;
use crate::ifs::xdg_positioner::ANCHOR_TOP_LEFT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::WorkspaceNode;
use crate::utils::clonecell::CloneCell;
use std::rc::Rc;

testcase!();

const KEY_ESC: u32 = 1;

struct TlSel(Rc<CloneCell<Option<Rc<dyn ToplevelNode>>>>);

impl ToplevelSelector for TlSel {
    fn set(&self, toplevel: Rc<dyn ToplevelNode>) {
        self.0.set(Some(toplevel));
    }
}

struct WsSel(Rc<CloneCell<Option<Rc<WorkspaceNode>>>>);

impl WorkspaceSelector for WsSel {
    fn set(&self, ws: Rc<WorkspaceNode>) {
        self.0.set(Some(ws));
    }
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;
    seat.set_focus_follows_mouse(false);

    let client = run.create_client()?;
    let tseat = client.get_default_seat().await?;
    let enters = tseat.kb.enter.expect()?;
    run.cfg.show_workspace(seat.id(), "1")?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    w1.map().await?;
    client.sync().await;
    let kb_serial = enters.next().with_context(|| "kb enter")?.serial;
    drop(enters);
    let dev = client.get_data_device(&tseat.seat);
    let c1 = w1.tl.server.node_absolute_position(LiveTL).center();
    let c2 = w2.tl.server.node_absolute_position(LiveTL).center();

    let positioner = client.create_xdg_positioner();
    positioner.set_size(60, 60);
    positioner.set_anchor_rect(20, 20, 1, 1);
    positioner.set_anchor(ANCHOR_TOP_LEFT);
    positioner.set_gravity(ANCHOR_BOTTOM_RIGHT);
    let psurface = client.create_surface_ext().await?;
    let pxdg = client.create_xdg_surface(psurface.id);
    let popup = pxdg.create_popup(&w1.xdg, &positioner).await?;
    psurface.commit();
    client.sync().await;
    let Some(serial) = pxdg.last_serial.take() else {
        bail!("popup was not configured");
    };
    pxdg.ack_configure(serial);
    psurface.map(60, 60).await?;
    let pcenter = popup.server.node_absolute_position(LiveTL).center();

    let edges = ResizeEdges {
        top: true,
        left: false,
        right: false,
        bottom: false,
    };
    seat.start_popup_move(&popup.server, 0);
    seat.start_popup_resize(&popup.server, edges, 0);
    seat.start_tile_drag(&(w1.tl.server.clone() as Rc<dyn ToplevelNode>));
    if let Some(ws) = ds.output.workspace() {
        seat.start_workspace_drag(&ws);
    }
    seat.remove_dnd_icon();
    seat.cancel_popup_move();
    client.sync().await;
    tassert!(seat.ui_drag_highlight().is_none());

    let selected = Rc::new(CloneCell::new(None));
    seat.select_toplevel(TlSel(selected.clone()));
    ds.move_to(c1.0, c1.1);
    client.sync().await;
    tassert_eq!(w1.tl.server.tl_data().render_highlight.get(), 1);
    ds.move_to(c2.0, c2.1);
    client.sync().await;
    tassert_eq!(w1.tl.server.tl_data().render_highlight.get(), 0);
    tassert_eq!(w2.tl.server.tl_data().render_highlight.get(), 1);
    seat.set_window_management_enabled(true);
    seat.set_window_management_enabled(false);
    client.sync().await;
    let src = client.create_data_source();
    src.offer("text/plain");
    src.set_actions(1);
    let cancelled = src.cancelled.expect()?;
    let click = ds.mouse.click(BTN_MIDDLE);
    client.sync().await;
    tassert!(selected.get().is_none());
    dev.start_drag(&src, &w2.surface, None, kb_serial);
    client.sync().await;
    tassert!(cancelled.next().is_ok());
    drop(click);
    client.sync().await;
    let bar = ds.output.node_state[LiveTL].rects.bar_with_separator.get();
    ds.move_to(bar.x2() - 2, bar.y1() + 1);
    client.sync().await;
    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    tassert!(selected.get().is_none());
    ds.move_to(c1.0, c1.1);
    client.sync().await;
    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    tassert_eq!(
        selected.get().map(|t| t.node_id()),
        Some(w1.tl.server.node_id())
    );
    tassert_eq!(w1.tl.server.tl_data().render_highlight.get(), 0);

    seat.select_toplevel(TlSel(selected.clone()));
    ds.move_to(c2.0, c2.1);
    client.sync().await;
    tassert_eq!(w2.tl.server.tl_data().render_highlight.get(), 1);
    ds.kb.press(KEY_ESC);
    client.sync().await;
    tassert_eq!(w2.tl.server.tl_data().render_highlight.get(), 0);

    let ws_selected = Rc::new(CloneCell::new(None));
    seat.select_workspace(WsSel(ws_selected.clone()));
    client.sync().await;
    let Some(ws) = ds.output.workspace() else {
        bail!("no workspace");
    };
    tassert_eq!(ws.render_highlight.get(), 1);
    ds.move_to(bar.x2() - 2, bar.y1() + 1);
    client.sync().await;
    tassert_eq!(ws.render_highlight.get(), 0);
    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    tassert!(ws_selected.get().is_none());
    ds.move_to(c2.0, c2.1);
    client.sync().await;
    tassert_eq!(ws.render_highlight.get(), 1);
    seat.select_workspace(WsSel(ws_selected.clone()));
    client.sync().await;
    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    tassert_eq!(ws_selected.get().map(|w| w.id), Some(ws.id));
    tassert_eq!(ws.render_highlight.get(), 0);

    seat.set_window_management_enabled(true);
    client.sync().await;
    ds.move_to(pcenter.0, pcenter.1);
    client.sync().await;
    let s = run.state.serial.get();
    let click = ds.mouse.click(BTN_MIDDLE);
    client.sync().await;
    let before = popup.server.node_absolute_position(LiveTL);
    seat.start_popup_move(&popup.server, s);
    seat.start_popup_resize(&popup.server, edges, s);
    ds.move_to(pcenter.0 + 10, pcenter.1 + 10);
    client.sync().await;
    tassert_eq!(popup.server.node_absolute_position(LiveTL), before);
    drop(click);
    client.sync().await;

    let ws_x = bar.x1() + 3;
    ds.move_to(ws_x, bar.y1() + 1);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    ds.move_to(ws_x + 30, bar.y1() + 2);
    client.sync().await;
    ds.move_to(ws_x + 60, bar.y1() + 2);
    client.sync().await;
    tassert!(seat.ui_drag_highlight().is_none());
    drop(click);
    client.sync().await;

    let s = run.state.serial.get();
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    seat.start_popup_move(&popup.server, s);
    seat.set_window_management_enabled(true);
    drop(click);
    client.sync().await;

    run.cfg.show_workspace(seat.id(), "empty")?;
    client.sync().await;
    ds.move_to(400, 300);
    client.sync().await;
    drop(ds.mouse.click(BTN_LEFT));
    drop(ds.mouse.click(BTN_RIGHT));
    client.sync().await;
    seat.set_window_management_enabled(false);
    run.cfg.show_workspace(seat.id(), "1")?;
    client.sync().await;

    ds.move_to(c2.0, c2.1);
    client.sync().await;
    let src = client.create_data_source();
    src.offer("text/plain");
    src.set_actions(1);
    let icon = client.create_surface_ext().await?;
    let buttons = tseat.pointer.button.expect()?;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    let serial = buttons.last()?.serial;
    dev.start_drag(&src, &w2.surface, Some(&icon), serial);
    client.sync().await;
    icon.map(5, 5).await?;
    tassert!(seat.dnd_icon().is_some());
    seat.set_window_management_enabled(true);
    seat.set_window_management_enabled(false);
    seat.start_popup_move(&popup.server, serial as u64);
    ds.kb.press(KEY_ESC);
    client.sync().await;
    tassert!(seat.dnd_icon().is_none());
    drop(click);
    client.sync().await;
    client.send_wl_surface_destroy(icon.id);
    client.sync().await;

    dev.start_drag_without_source(&w2.surface, None, kb_serial);
    client.sync().await;
    tassert!(seat.dnd_icon().is_none());

    seat.select_toplevel(TlSel(selected.clone()));
    let click = ds.mouse.click(BTN_MIDDLE);
    client.sync().await;
    dev.start_drag_without_source(&w2.surface, None, kb_serial);
    client.sync().await;
    drop(click);
    ds.kb.press(KEY_ESC);
    client.sync().await;

    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    let serial = buttons.last()?.serial;
    let enters = dev.enter.expect()?;
    dev.start_drag_without_source(&w2.surface, None, serial);
    client.sync().await;
    tassert!(enters.next().is_ok());
    let leaves = dev.leave.expect()?;
    ds.kb.press(KEY_ESC);
    client.sync().await;
    tassert!(leaves.next().is_ok());
    drop(click);
    client.sync().await;

    Ok(())
}
