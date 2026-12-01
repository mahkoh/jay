use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::wl_seat::BTN_MIDDLE;
use crate::ifs::wl_seat::BTN_RIGHT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::test_utils::test_tile_drag::TestTdd;
use crate::it::test_utils::test_window::TestWindow;
use crate::it::testrun::DefaultSetup;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::WorkspaceNodeId;
use std::rc::Rc;

testcase!();

const KEY_ESC: u32 = 1;

fn title_center(win: &TestWindow) -> TestResult<(i32, i32)> {
    let c = win.tl.container_parent()?;
    let pos = c.node_absolute_position(LiveTL);
    let t = c
        .child_title_rect(&*win.tl.server)?
        .move_(pos.x1(), pos.y1());
    Ok(t.center())
}

async fn drag(run: &TestRun, ds: &DefaultSetup, win: &TestWindow, x: i32, y: i32) -> TestResult {
    let (tx, ty) = title_center(win)?;
    ds.move_to(tx, ty);
    run.state.idle().await;
    let click = ds.mouse.click(BTN_LEFT);
    run.state.idle().await;
    ds.move_to(tx + 5, ty + 5);
    run.state.idle().await;
    ds.move_to(x, y);
    run.state.idle().await;
    tassert!(ds.seat.ui_drag_highlight().is_some());
    drop(click);
    run.state.idle().await;
    tassert!(ds.seat.ui_drag_highlight().is_none());
    Ok(())
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;
    seat.set_focus_follows_mouse(false);

    let client = run.create_client()?;
    run.cfg.show_workspace(seat.id(), "2")?;
    let w0 = client.create_window().await?;
    w0.map2().await?;
    run.cfg.show_workspace(seat.id(), "1")?;
    let mut windows = vec![];
    for _ in 0..5 {
        let w = client.create_window().await?;
        w.map2().await?;
        windows.push(w);
    }
    client.sync().await;
    let ws1 = windows[0].workspace_id();
    let ws2 = w0.workspace_id();
    tassert_ne!(ws1, ws2);

    let ns = &ds.output.node_state[LiveTL];
    let bar = ns.rects.bar_with_separator.get();
    let bar_y = bar.y1() + 1;
    let xs: Vec<i32> = ds
        .output
        .render_data
        .borrow()
        .titles
        .iter()
        .map(|t| t.x1)
        .collect();
    let ids: Vec<WorkspaceNodeId> = ds
        .output
        .workspaces
        .iter_valid(LiveTL)
        .map(|w| w.id)
        .collect();
    tassert_eq!(xs.len(), ids.len());
    let title_x = |id: Option<WorkspaceNodeId>| -> TestResult<i32> {
        let Some(idx) = ids.iter().position(|i| Some(*i) == id) else {
            bail!("workspace has no title");
        };
        Ok(bar.x1() + xs[idx] + 3)
    };
    let ws2_x = title_x(ws2)?;
    let ws1_x = title_x(ws1)?;

    drag(&run, &ds, &windows[0], ws2_x, bar_y).await?;
    tassert_eq!(windows[0].workspace_id(), ws2);

    drag(&run, &ds, &windows[1], bar.x2() - 2, bar_y).await?;
    let new_ws = windows[1].workspace_id();
    tassert_ne!(new_ws, ws1);
    tassert_ne!(new_ws, ws2);
    run.cfg.show_workspace(seat.id(), "1")?;
    client.sync().await;

    let src = windows[2].tl.server.node_id();
    let target = windows[3]
        .tl
        .container_parent()?
        .child_abs_body(&*windows[3].tl.server)?;
    let mut split_point = None;
    'outer: for dy in [1, 3, 5, 10, 20] {
        for x in [target.center().0, target.x1() + 20] {
            let y = target.y1() + dy;
            if let TestTdd::Split { before: true, .. } = run.tile_drag_type(src, x, y) {
                split_point = Some((x, y));
                break 'outer;
            }
        }
    }
    let Some((sx, sy)) = split_point else {
        bail!("no split-before destination found");
    };
    let before = windows[3].tl.container_parent()?.node_id();
    drag(&run, &ds, &windows[2], sx, sy).await?;
    tassert_ne!(windows[3].tl.container_parent()?.node_id(), before);
    tassert_eq!(
        windows[2].tl.container_parent()?.node_id(),
        windows[3].tl.container_parent()?.node_id()
    );

    for end in [Some(BTN_MIDDLE), Some(BTN_RIGHT), None] {
        let (cx, cy) = windows[4].tl.server.node_absolute_position(LiveTL).center();
        ds.move_to(cx, cy);
        client.sync().await;
        let click = ds.mouse.click(BTN_LEFT);
        client.sync().await;
        seat.start_tile_drag(&(windows[4].tl.server.clone() as Rc<dyn ToplevelNode>));
        for w in [&windows[2], &windows[3]] {
            let (bx, by) = w.tl.server.node_absolute_position(LiveTL).center();
            ds.move_to(bx, by);
            client.sync().await;
            if seat.ui_drag_highlight().is_some() {
                break;
            }
        }
        tassert!(seat.ui_drag_highlight().is_some());
        match end {
            Some(button) => drop(ds.mouse.click(button)),
            None => drop(ds.kb.press(KEY_ESC)),
        }
        client.sync().await;
        if end == Some(BTN_MIDDLE) {
            tassert!(seat.ui_drag_highlight().is_some());
            seat.prepare_for_lock();
        }
        tassert!(seat.ui_drag_highlight().is_none());
        drop(click);
        client.sync().await;
    }

    let ws_before = windows[4].workspace_id();
    let (tx, ty) = title_center(&windows[4])?;
    let body = windows[4]
        .tl
        .container_parent()
        .with_context(|| "body")?
        .child_abs_body(&*windows[4].tl.server)?;
    ds.move_to(tx, ty);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    ds.move_to(body.center().0, body.center().1);
    client.sync().await;
    drop(click);
    client.sync().await;
    tassert_eq!(windows[4].workspace_id(), ws_before);

    let doomed = client.create_window().await?;
    doomed.map2().await?;
    client.sync().await;
    let (dx, dy) = doomed.tl.server.node_absolute_position(LiveTL).center();
    ds.move_to(dx, dy);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    seat.start_tile_drag(&(doomed.tl.server.clone() as Rc<dyn ToplevelNode>));
    for w in [&windows[2], &windows[3]] {
        let (bx, by) = w.tl.server.node_absolute_position(LiveTL).center();
        ds.move_to(bx, by);
        client.sync().await;
        if seat.ui_drag_highlight().is_some() {
            break;
        }
    }
    tassert!(seat.ui_drag_highlight().is_some());
    doomed.tl.core.destroy();
    client.sync().await;
    tassert!(seat.ui_drag_highlight().is_none());
    drop(click);
    client.sync().await;

    let Some(root) = ds
        .output
        .workspace()
        .and_then(|ws| ws.node_state[LiveTL].container.get())
    else {
        bail!("workspace has no container");
    };
    tassert!(root.tl_data().is_root_container[LiveTL].get());
    let (rx, ry) = windows[3].tl.server.node_absolute_position(LiveTL).center();
    ds.move_to(rx, ry);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    seat.start_tile_drag(&(root.clone() as Rc<dyn ToplevelNode>));
    ds.move_to(rx + 30, ry);
    client.sync().await;
    tassert!(seat.ui_drag_highlight().is_none());
    drop(click);
    client.sync().await;
    run.state.ui_drag_enabled.set(false);
    seat.start_tile_drag(&(root.clone() as Rc<dyn ToplevelNode>));
    if let Some(ws) = ds.output.workspace() {
        seat.start_workspace_drag(&ws);
    }
    run.state.ui_drag_enabled.set(true);

    let w5 = client.create_window().await?;
    w5.map2().await?;
    let w6 = client.create_window().await?;
    w6.map2().await?;
    client.sync().await;
    let second = run.create_second_output().await?;
    tassert!(second.workspace().is_none());
    let sp = second.node_absolute_position(LiveTL);
    drag(&run, &ds, &w5, sp.x1() + 100, sp.y1() + 100).await?;
    let ws = w5.tl.server.tl_data().workspace[LiveTL].get();
    tassert_eq!(
        ws.map(|w| w.node_state[LiveTL].output.get().id),
        Some(second.id)
    );

    ds.move_to(ws1_x, bar_y);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    ds.move_to(ws1_x + 5, bar_y + 2);
    client.sync().await;
    ds.move_to(300, 400);
    client.sync().await;
    tassert!(seat.ui_drag_highlight().is_none());
    drop(click);
    client.sync().await;

    Ok(())
}
