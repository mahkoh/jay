use crate::ifs::wl_seat::tablet::TabletToolType;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    for name in ["1", "2"] {
        run.cfg.show_workspace(ds.seat.id(), name)?;
        let win = client.create_window().await?;
        win.map2().await?;
    }
    client.sync().await;

    let ns = &ds.output.node_state[LiveTL];
    let ws_name = || ns.workspace.get().map(|ws| ws.name.to_string());
    tassert_eq!(ws_name().as_deref(), Some("2"));

    let tablet = run.backend.create_tablet("tablet");
    client.sync().await;
    let tool = tablet.add_tool(TabletToolType::Pen, vec![]);
    client.sync().await;

    let output_rect = ns.pos.get();
    let bar = ns.rects.bar_rel.get();
    let title_x = ds.output.render_data.borrow().titles[0].x1 + 1;
    let nx = title_x as f64 / output_rect.width() as f64;
    let ny = (bar.y1() + 1) as f64 / output_rect.height() as f64;

    tool.move_to(nx, ny);
    client.sync().await;

    tool.move_to(nx + 0.001, ny);
    client.sync().await;
    tassert_eq!(ws_name().as_deref(), Some("2"));

    tool.set_down(true);
    client.sync().await;
    tassert_eq!(ws_name().as_deref(), Some("1"));
    tool.set_down(false);
    client.sync().await;

    run.cfg.show_workspace(ds.seat.id(), "3")?;
    client.sync().await;
    let Some(ws3) = ns.workspace.get() else {
        bail!("output has no workspace");
    };
    ds.seat.focus_node(run.state.root.clone());
    tool.move_to(0.5, 0.5);
    client.sync().await;
    tool.set_down(true);
    client.sync().await;
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), ws3.node_id());
    tool.set_down(false);
    client.sync().await;

    tool.remove();
    client.sync().await;

    Ok(())
}
