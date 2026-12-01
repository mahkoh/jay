use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainingNode;
use crate::tree::OutputNode;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::workspace::WorkspaceDisplayOrder;
use std::rc::Rc;

testcase!();

fn names(output: &OutputNode) -> Vec<String> {
    output
        .workspaces
        .iter_valid(LiveTL)
        .map(|w| w.name.to_string())
        .collect()
}

/// Test moving workspaces between outputs.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let a = ds.output.clone();
    let stale = a.workspace2()?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;
    let ws1 = a.workspace2()?;
    tassert!(stale.opt.get().is_none());
    let b = run.create_second_output().await?;
    tassert!(b.node_state[LiveTL].workspace.is_none());

    run.state.move_ws_to_output(&stale, &b);
    tassert_eq!(names(&b), Vec::<String>::new());

    let ws2 = a.create_normal_workspace("2");
    tassert_eq!(a.workspace2()?.id, ws1.id);
    tassert!(a.cursor_users.is_not_empty());
    run.state.move_ws_to_output(&ws1, &b);
    run.sync().await;
    tassert_eq!(a.workspace2()?.id, ws2.id);
    tassert_eq!(b.workspace2()?.id, ws1.id);
    tassert!(ws1.node_state[LiveTL].visible.get());
    tassert!(ws2.node_state[LiveTL].visible.get());

    let overlay = run.state.create_overlay_workspace("o");
    run.state.show_workspace2(None, &a, &overlay);
    run.state.move_ws_to_output(&ws2, &b);
    run.sync().await;
    tassert!(a.node_state[LiveTL].workspace.is_none());
    tassert_eq!(
        a.node_state[LiveTL].overlay.get().map(|w| w.id),
        Some(overlay.id),
    );
    tassert_eq!(b.workspace2()?.id, ws1.id);
    tassert!(!ws2.node_state[LiveTL].visible.get());
    tassert_eq!(names(&b), ["1", "2"]);
    a.hide_overlay();

    run.cfg.show_workspace(ds.seat.id(), "p")?;
    let wsp = a.workspace2()?;
    tassert_eq!(wsp.name.as_str(), "p");
    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    win.set_floating(true);
    client.sync().await;
    let float = win.tl.float_parent()?;
    float.clone().cnode_set_pinned(true);
    client.sync().await;
    tassert_eq!(win.workspace_id(), Some(wsp.id));
    run.state.move_ws_to_output(&wsp, &b);
    client.sync().await;
    let generated = a.workspace2()?;
    tassert_ne!(generated.id, wsp.id);
    tassert_eq!(win.workspace_id(), Some(generated.id));
    tassert_eq!(names(&b), ["1", "2", "p"]);

    run.cfg
        .set_workspace_display_order(WorkspaceDisplayOrder::Sorted)?;
    let ws0 = a.create_normal_workspace("0");
    run.state.move_ws_to_output(&ws0, &b);
    tassert_eq!(names(&b), ["0", "1", "2", "p"]);

    run.state.set_backend_idle(true);
    run.state.move_ws_to_output(&ws0, &a);
    run.state.set_backend_idle(false);
    tassert_eq!(names(&b), ["1", "2", "p"]);
    tassert_eq!(ws0.node_state[LiveTL].output.get().id, a.id);

    Ok(())
}
