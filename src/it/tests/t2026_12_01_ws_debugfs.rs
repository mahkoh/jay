use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_dfs::dfs_read;
use crate::it::test_utils::test_dfs::dfs_readlink;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::object::ObjectDebugfs;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::TreeTimeline::RenderTL;
use crate::tree::WorkspaceNode;
use std::rc::Rc;

testcase!();

fn rect(ws: &WorkspaceNode) -> String {
    let fmt = |tl: TreeTimeline| {
        let r = ws.node_state[tl].position.get();
        format!("[{},{},{},{}]", r.x1(), r.y1(), r.x2(), r.y2())
    };
    format!("live: {}\nrndr: {}\n", fmt(LiveTL), fmt(RenderTL))
}

/// Test the debugfs view of normal and overlay workspaces.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;

    let client = run.create_client()?;
    let win1 = client.create_window().await?;
    win1.map2().await?;

    let ws = ds.output.workspace2()?;
    tassert_eq!(ws.name.as_str(), "1");
    let dir = ws.clone().node_debugfs();
    tassert_eq!(
        dfs_read(&dir, &["node_visible"])?,
        "live: true\nrndr: true\n"
    );
    tassert_eq!(dfs_read(&dir, &["node_absolute_position"])?, rect(&ws));
    tassert_eq!(dfs_readlink(&dir, &["node_output"])?, "outputs/VGA-1");
    tassert_eq!(dfs_readlink(&dir, &["node_workspace"])?, "workspaces/1");
    tassert_eq!(dfs_read(&dir, &["node_layer"])?, "Workspace\n");

    let tl_dir = win1.tl.server.clone().object_debugfs(&client.client);
    tassert_eq!(
        dfs_read(&tl_dir, &["tl_workspace_type"])?,
        "live: \"Normal\"\nrndr: \"Normal\"\n",
    );

    let overlay = run.state.create_overlay_workspace("o");
    run.state.show_workspace2(None, &ds.output, &overlay);
    let win2 = client.create_window().await?;
    win2.map2().await?;

    let dir = overlay.clone().node_debugfs();
    tassert_eq!(dfs_read(&dir, &["node_layer"])?, "Overlay\n");
    tassert_eq!(dfs_readlink(&dir, &["node_workspace"])?, "workspaces/o");
    let tl_dir = win2.tl.server.clone().object_debugfs(&client.client);
    tassert_eq!(
        dfs_read(&tl_dir, &["tl_workspace_type"])?,
        "live: \"Overlay\"\nrndr: \"Overlay\"\n",
    );

    run.cfg.show_workspace(ds.seat.id(), "2")?;
    ds.output.hide_overlay();
    client.sync().await;
    let dir = ws.clone().node_debugfs();
    tassert_eq!(
        dfs_read(&dir, &["node_visible"])?,
        "live: false\nrndr: false\n"
    );
    let dir = overlay.clone().node_debugfs();
    tassert_eq!(
        dfs_read(&dir, &["node_visible"])?,
        "live: false\nrndr: false\n"
    );
    tassert_eq!(dfs_readlink(&dir, &["node_output"])?, "outputs/Dummy");

    Ok(())
}
