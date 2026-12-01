use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

/// Test that jay_compositor requests referencing unknown objects are fatal.
async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;
    let alive = |client: &TestClient| run.state.clients.get(client.id).is_ok();

    let requests: [(&str, fn(&TestClient)); 7] = [
        ("get_output", |c| {
            c.send_jay_compositor_get_output(c.new_synthetic_id());
        }),
        ("get_pointer", |c| {
            c.send_jay_compositor_get_pointer(c.new_synthetic_id());
        }),
        ("select_toplevel", |c| {
            c.send_jay_compositor_select_toplevel(c.new_synthetic_id());
        }),
        ("select_workspace", |c| {
            c.send_jay_compositor_select_workspace(c.new_synthetic_id());
        }),
        ("get_sync_file_surface", |c| {
            c.send_jay_compositor_get_sync_file_surface(c.new_synthetic_id());
        }),
        ("kill_matched_clients", |c| {
            c.send_jay_compositor_kill_matched_clients(c.new_synthetic_id());
        }),
        ("trace_clients", |c| {
            c.send_jay_compositor_trace_clients(c.new_synthetic_id());
        }),
    ];
    for (name, request) in requests {
        let client = run.create_client()?;
        client.sync().await;
        tassert!(alive(&client));
        request(&client);
        client.sync().await;
        if alive(&client) {
            bail!("Client survived {} with an unknown object", name);
        }
    }

    Ok(())
}
