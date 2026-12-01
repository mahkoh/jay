use crate::backend::ButtonState;
use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::wl_seat::BTN_MIDDLE;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::DefaultSetup;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;

    let client = run.create_client()?;
    let win1 = client.create_window().await?;
    win1.map2().await?;

    run.cfg.show_workspace(ds.seat.id(), "2")?;
    let win2 = client.create_window().await?;
    win2.map2().await?;
    client.sync().await;

    let ws_name = || {
        ds.output.node_state[LiveTL]
            .workspace
            .get()
            .map(|ws| ws.name.to_string())
    };
    tassert_eq!(ws_name().as_deref(), Some("2"));

    let ns = &ds.output.node_state[LiveTL];
    let bar = ns.rects.bar_rel.get();
    tassert!(!bar.is_empty());

    click(&run, &ds, bar.x2() - 2, bar.y1() + 1, BTN_LEFT).await;
    tassert_eq!(ws_name().as_deref(), Some("2"));

    let x = ds.output.render_data.borrow().titles[0].x1 + 1;
    click(&run, &ds, x, bar.y1() + 1, BTN_MIDDLE).await;
    tassert_eq!(ws_name().as_deref(), Some("1"));

    let overlay = run.state.create_overlay_workspace("o");
    run.state.show_workspace2(None, &ds.output, &overlay);
    client.sync().await;
    tassert_eq!(ns.overlay.id(), Some(overlay.id));
    let x = {
        let rd = ds.output.render_data.borrow();
        let Some(title) = rd.titles.iter().find(|t| t.icon_x.is_some()) else {
            bail!("overlay workspace has no title");
        };
        title.x1 + 1
    };
    click(&run, &ds, x, bar.y1() + 1, BTN_MIDDLE).await;
    tassert_eq!(ns.overlay.id(), None);
    tassert_eq!(ws_name().as_deref(), Some("1"));

    run.cfg.show_workspace(ds.seat.id(), "3")?;
    client.sync().await;
    tassert_eq!(ws_name().as_deref(), Some("3"));
    let Some(ws3) = ns.workspace.get() else {
        bail!("output has no workspace");
    };
    let ws_rect = ns.rects.workspace.get();
    let (cx, cy) = ws_rect.center();

    let root = run.state.root.node_id();

    ds.seat.focus_node(run.state.root.clone());
    click(&run, &ds, cx, cy, BTN_MIDDLE).await;
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), root);

    click(&run, &ds, cx, cy, BTN_LEFT).await;
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), ws3.node_id());

    run.cfg.set_bar_separator_width(4)?;
    client.sync().await;
    let separator = ns.rects.bar_separator.get();
    tassert_eq!(separator.height(), 4);
    ds.seat.focus_node(run.state.root.clone());
    click(&run, &ds, cx, separator.y1() + 1, BTN_LEFT).await;
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), root);
    tassert_eq!(ws_name().as_deref(), Some("3"));

    run.cfg.set_show_bar(false)?;
    client.sync().await;
    tassert!(ns.rects.bar_with_separator.get().is_empty());
    ds.seat.focus_node(run.state.root.clone());
    click(&run, &ds, cx, 1, BTN_LEFT).await;
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), ws3.node_id());
    run.cfg.set_show_bar(true)?;
    client.sync().await;

    let seat2 = run.state.create_seat("seat2");
    let focus_before = seat2.get_keyboard_node().node_id();
    ds.output
        .clone()
        .node_on_button(&seat2, 0, BTN_LEFT, ButtonState::Pressed, 0);
    client.sync().await;
    tassert_eq!(seat2.get_keyboard_node().node_id(), focus_before);
    tassert_eq!(ws_name().as_deref(), Some("3"));

    Ok(())
}

async fn click(run: &TestRun, ds: &DefaultSetup, x: i32, y: i32, button: u32) {
    ds.mouse.abs(&ds.connector, x as f64, y as f64);
    run.sync().await;
    drop(ds.mouse.click(button));
    run.state.idle().await;
}
