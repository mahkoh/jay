use crate::ifs::wl_seat::BTN_LEFT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::OutputNode;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

fn workspace_names(output: &OutputNode) -> Vec<String> {
    output
        .workspaces
        .iter_valid(LiveTL)
        .map(|ws| ws.name.to_string())
        .collect()
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat_id = ds.seat.id();

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    client.sync().await;
    let root = w1.tl.container_parent()?;
    let w1_id = w1.tl.server.node_id();
    let w2_id = w2.tl.server.node_id();
    tassert_eq!(root.child_ids(), vec![w1_id, w2_id]);

    run.cfg.set_window_management_enabled(seat_id, true)?;
    client.sync().await;
    let (x, y) = w1.tl.server.node_absolute_position(LiveTL).center();
    ds.move_to(x, y);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    let w2_pos = w2.tl.server.node_absolute_position(LiveTL);
    ds.move_to(w2_pos.x2() - 5, w2_pos.center().1);
    client.sync().await;
    tassert!(ds.seat.ui_drag_highlight().is_some());
    drop(click);
    client.sync().await;
    tassert!(ds.seat.ui_drag_highlight().is_none());
    tassert_eq!(root.child_ids(), vec![w2_id, w1_id]);
    run.cfg.set_window_management_enabled(seat_id, false)?;
    client.sync().await;

    tassert!(
        run.state
            .root
            .tile_drag_destination(w1_id, -100, -100)
            .is_none()
    );

    run.cfg.show_workspace(seat_id, "1")?;
    let w3 = client.create_window().await?;
    w3.map2().await?;
    run.cfg.show_workspace(seat_id, "2")?;
    let w4 = client.create_window().await?;
    w4.map2().await?;
    client.sync().await;
    tassert_eq!(workspace_names(&ds.output), ["", "1", "2"]);

    let (title_x, next_title_x) = {
        let rd = ds.output.render_data.borrow();
        tassert_eq!(rd.titles.len(), 2);
        (rd.titles[0].x1, rd.titles[1].x1)
    };
    let bar = ds.output.node_state[LiveTL].rects.bar_rel.get();
    let pos = ds.output.node_state[LiveTL].pos.get();
    let bar_y = pos.y1() + bar.y1() + bar.height() / 2;
    ds.move_to(pos.x1() + title_x + 1, bar_y);
    client.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    ds.move_to(pos.x1() + next_title_x + 20, bar_y);
    client.sync().await;
    tassert!(ds.seat.ui_drag_highlight().is_some());
    drop(click);
    client.sync().await;
    tassert!(ds.seat.ui_drag_highlight().is_none());
    tassert_eq!(workspace_names(&ds.output), ["", "2", "1"]);

    let Some(ws) = run.state.workspaces.get("1") else {
        bail!("Workspace 1 does not exist");
    };
    tassert!(
        run.state
            .root
            .workspace_drag_destination(&ws, -100, -100)
            .is_none()
    );

    Ok(())
}
