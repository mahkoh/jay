use crate::ifs::wl_seat::BTN_LEFT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestError;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::WorkspaceDisplayOrder;
use crate::tree::WorkspaceNode;
use std::rc::Rc;

testcase!();

#[derive(Debug, PartialEq)]
struct Dest {
    highlight: Rect,
    before: Option<String>,
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let mut windows = vec![];
    for name in ["1", "2"] {
        run.cfg.show_workspace(ds.seat.id(), name)?;
        let win = client.create_window().await?;
        win.map2().await?;
        windows.push(win);
    }
    client.sync().await;

    let Some(ws1) = run.state.workspaces.get("1") else {
        bail!("workspace 1 does not exist");
    };
    let Some(ws2) = run.state.workspaces.get("2") else {
        bail!("workspace 2 does not exist");
    };
    let names = || {
        ds.output
            .workspaces
            .iter_valid(LiveTL)
            .map(|ws| ws.name.to_string())
            .collect::<Vec<_>>()
    };
    tassert_eq!(names(), ["1", "2"]);

    let ns = &ds.output.node_state[LiveTL];
    let bar = ns.rects.bar_with_separator.get();
    let y = bar.y1() + 1;
    let right = bar.x2() - 2;
    tassert_eq!(ds.output.render_data.borrow().titles.len(), 2);
    let t1 = ds.output.render_data.borrow().titles[0].x1;
    let t2 = ds.output.render_data.borrow().titles[1].x1;
    tassert_eq!(t1, 0);
    let c1 = t2 / 2;
    let height = ns.rects.bar_rel.get().height();

    let dest =
        |source: &WorkspaceNode, x: i32, y: i32| ds.output.workspace_drag_destination(source, x, y);
    let before = |source: &WorkspaceNode, x: i32| {
        let Some(d) = dest(source, x, y) else {
            return Ok(None);
        };
        tassert_eq!(d.output.id, ds.output.id);
        Ok::<_, TestError>(Some(Dest {
            highlight: d.highlight,
            before: d.before.map(|ws| ws.name.to_string()),
        }))
    };

    tassert_eq!(
        before(&ws2, 0)?,
        Rect::new_sized(0, ns.rects.bar_rel.get().y1(), c1, height).map(|highlight| Dest {
            highlight,
            before: Some("1".to_string()),
        }),
    );
    tassert_eq!(before(&ws1, 0)?, None);
    tassert_eq!(before(&ws2, right)?, None);
    let Some(Dest {
        highlight,
        before: None,
    }) = before(&ws1, right)?
    else {
        bail!("workspace 1 cannot be dropped at the end of the bar");
    };
    tassert!(highlight.x1() > c1);
    tassert_eq!(highlight.x2(), bar.x2());

    tassert!(dest(&ws1, right, bar.y2() + 10).is_none());

    let o1 = run.state.create_overlay_workspace("o1");
    let o2 = run.state.create_overlay_workspace("o2");
    run.state.show_workspace2(None, &ds.output, &o1);
    client.sync().await;
    tassert_eq!(ds.output.render_data.borrow().titles.len(), 3);
    tassert!(dest(&o1, right, y).is_none());
    let Some(d) = dest(&o2, right, y) else {
        bail!("no destination for overlay workspace");
    };
    tassert_eq!(d.highlight, ns.rects.bar_rel.get());
    tassert!(d.before.is_none());
    let Some(Dest { before: None, .. }) = before(&ws1, right)? else {
        bail!("workspace 1 cannot be dropped at the end of the bar");
    };
    ds.output.hide_overlay();
    client.sync().await;

    run.state
        .set_workspace_display_order(WorkspaceDisplayOrder::Sorted);
    tassert!(dest(&ws2, 0, y).is_none());
    run.state
        .set_workspace_display_order(WorkspaceDisplayOrder::Manual);

    run.cfg.set_show_bar(false)?;
    client.sync().await;
    tassert!(dest(&ws2, 0, 0).is_none());
    run.cfg.set_show_bar(true)?;
    client.sync().await;

    run.state.set_ui_drag_enabled(true);
    run.state.set_ui_drag_threshold(5);
    let drag = async |x1: i32, y1: i32, x2: i32, y2: i32| {
        ds.mouse.abs(&ds.connector, x1 as f64, y1 as f64);
        client.sync().await;
        let click = ds.mouse.click(BTN_LEFT);
        client.sync().await;
        ds.mouse.abs(&ds.connector, x2 as f64, y2 as f64);
        client.sync().await;
        drop(click);
        client.sync().await;
    };

    drag(right, y, right - 20, y).await;
    tassert_eq!(names(), ["1", "2"]);

    run.cfg.set_bar_separator_width(4)?;
    client.sync().await;
    let separator = ns.rects.bar_separator.get();
    tassert_eq!(separator.height(), 4);
    drag(right, separator.y1() + 1, right - 20, separator.y1() + 1).await;
    tassert_eq!(names(), ["1", "2"]);

    ds.mouse.abs(&ds.connector, (t1 + 1) as f64, y as f64);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    ds.mouse.abs(&ds.connector, (right - 10) as f64, y as f64);
    client.sync().await;
    ds.mouse.abs(&ds.connector, right as f64, y as f64);
    client.sync().await;
    drop(click);
    client.sync().await;
    tassert_eq!(names(), ["2", "1"]);

    Ok(())
}
