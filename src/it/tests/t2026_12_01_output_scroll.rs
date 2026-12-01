use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let mut windows = vec![];
    for name in ["1", "2", "3"] {
        run.cfg.show_workspace(ds.seat.id(), name)?;
        let win = client.create_window().await?;
        win.map2().await?;
        windows.push(win);
    }
    run.cfg.show_workspace(ds.seat.id(), "1")?;
    client.sync().await;

    let ws_name = || {
        ds.output.node_state[LiveTL]
            .workspace
            .get()
            .map(|ws| ws.name.to_string())
    };
    tassert_eq!(ws_name().as_deref(), Some("1"));

    let bar = ds.output.node_state[LiveTL].rects.bar_rel.get();
    ds.mouse
        .abs(&ds.connector, (bar.x2() - 2) as f64, (bar.y1() + 1) as f64);
    client.sync().await;

    ds.mouse.scroll(1);
    client.sync().await;
    tassert_eq!(ws_name().as_deref(), Some("2"));

    ds.mouse.scroll(5);
    client.sync().await;
    tassert_eq!(ws_name().as_deref(), Some("3"));

    ds.mouse.scroll(-1);
    client.sync().await;
    tassert_eq!(ws_name().as_deref(), Some("2"));

    ds.mouse.scroll_px(1);
    client.sync().await;
    tassert_eq!(ws_name().as_deref(), Some("2"));

    Ok(())
}
