use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::WorkspaceEventListener;
use crate::utils::event_listener::EventListener;
use std::rc::Rc;

testcase!();

struct NoopListener;

impl WorkspaceEventListener for NoopListener {}

/// Test the jay_workspace events sent when a workspace moves between outputs.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;
    let ws1 = ds.output.workspace2()?;
    let second = run.create_second_output().await?;
    let ws2 = second.create_normal_workspace("2");
    tassert_eq!(second.workspace2()?.id, ws2.id);

    let client = run.create_client()?;
    let watcher = client.watch_workspaces();
    client.sync().await;

    let jw1 = watcher.get("1")?;
    let jw2 = watcher.get("2")?;
    tassert_eq!(jw1.linear_id.get(), ws1.id.raw() as u32);
    tassert_eq!(jw1.output.get(), ds.output.global.name.raw());
    tassert!(jw1.visible.get());
    tassert_eq!(jw1.num_done.get(), 1);
    tassert_eq!(jw2.output.get(), second.global.name.raw());
    tassert!(jw2.visible.get());

    let listener: Rc<dyn WorkspaceEventListener> = Rc::new(NoopListener);
    let _listener = EventListener::attached(Rc::downgrade(&listener), &ws1.listeners);
    run.state.move_ws_to_output(&ws1, &second);
    client.sync().await;
    tassert_eq!(jw1.output.get(), second.global.name.raw());
    tassert!(!jw1.visible.get());
    tassert!(jw1.num_done.get() > 1);
    tassert!(jw2.visible.get());

    let num_done = jw1.num_done.get();
    run.state.show_workspace2(None, &second, &ws1);
    client.sync().await;
    tassert!(jw1.visible.get());
    tassert!(jw1.num_done.get() > num_done);
    tassert!(jw2.destroyed.get());

    Ok(())
}
