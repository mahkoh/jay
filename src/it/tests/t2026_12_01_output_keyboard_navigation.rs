use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::Direction;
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
    let win2 = client.create_window().await?;
    win2.map2().await?;
    client.sync().await;

    let focus = || ds.seat.get_keyboard_node().node_id();
    let take = |direction: Direction| {
        ds.seat.focus_node(run.state.root.clone());
        ds.output
            .take_keyboard_navigation_focus(&ds.seat, direction);
        focus()
    };
    let root = run.state.root.node_id();
    let take_invisible = |direction: Direction| {
        run.state.set_backend_idle(true);
        let res = take(direction);
        run.state.set_backend_idle(false);
        res
    };

    tassert_eq!(take(Direction::Right), win1.surface.server.node_id());
    tassert_eq!(take(Direction::Left), win2.surface.server.node_id());
    tassert_eq!(take_invisible(Direction::Right), root);

    ds.seat.focus_node(win2.tl.server.clone());
    run.cfg.set_fullscreen(ds.seat.id(), true)?;
    client.sync().await;
    tassert_eq!(take(Direction::Right), win2.surface.server.node_id());
    tassert_eq!(take_invisible(Direction::Right), root);
    ds.seat.focus_node(win2.tl.server.clone());
    run.cfg.set_fullscreen(ds.seat.id(), false)?;
    client.sync().await;

    let overlay = run.state.create_overlay_workspace("o");
    run.state.show_workspace2(None, &ds.output, &overlay);
    client.sync().await;
    tassert_eq!(take(Direction::Right), win1.surface.server.node_id());

    let win3 = client.create_window().await?;
    win3.map2().await?;
    win3.set_floating(false);
    client.sync().await;
    tassert!(overlay.node_state[LiveTL].container.is_some());
    tassert_eq!(take(Direction::Right), win3.surface.server.node_id());
    ds.output.hide_overlay();
    client.sync().await;

    run.cfg.show_workspace(ds.seat.id(), "2")?;
    client.sync().await;
    let Some(ws2) = ds.output.node_state[LiveTL].workspace.get() else {
        bail!("output has no workspace");
    };
    tassert_eq!(take(Direction::Right), ws2.node_id());
    tassert_eq!(take_invisible(Direction::Right), root);

    Ok(())
}
