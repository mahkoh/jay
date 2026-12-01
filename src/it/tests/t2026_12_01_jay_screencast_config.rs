use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_screencast::TestJayScreencastEvent as E;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::test_utils::test_workspace_node_ext::TestWorkspaceNodeExt;
use crate::it::testrun::TestRun;
use crate::theme::Color;
use crate::tree::OutputNode;
use crate::wire::JayOutputId;
use crate::wire::JayToplevelId;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;
    let ws1 = ds.output.workspace2()?;
    let (width, height) = ds.output.pixel_size();
    let output_id = ds.output.id.raw();

    let client = run.create_client()?;
    let jay_output = get_jay_output(&client, &ds.output);
    let _watcher = client.watch_workspaces();
    client.sync().await;
    let jw1 = ws1.first_jay_workspace()?;

    let sc = client.create_jay_screencast();
    client.send_jay_screencast_set_output(sc.id, jay_output);
    client.send_jay_screencast_allow_workspace(sc.id, jw1);
    client.send_jay_screencast_set_use_linear_buffers(sc.id, true);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    tassert_eq!(ds.output.screencasts.len(), 1);
    tassert!(ws1.has_capture.get());
    tassert_eq!(
        sc.take(),
        [
            E::ConfigSize { width, height },
            E::ConfigOutput {
                linear_id: output_id
            },
            E::ConfigAllowAllWorkspaces { allow_all: false },
            E::ConfigAllowWorkspace {
                linear_id: ws1.id.raw()
            },
            E::ConfigUseLinearBuffers { use_linear: true },
            E::ConfigRunning { running: false },
            E::ConfigDone { serial: 1 },
        ]
    );

    client.send_jay_screencast_set_use_linear_buffers(sc.id, false);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    tassert!(sc.take().is_empty());
    client.send_jay_screencast_ack_config(sc.id, 0);
    client.sync().await;
    tassert!(sc.take().is_empty());
    client.send_jay_screencast_ack_config(sc.id, 1);
    client.sync().await;
    tassert_eq!(
        sc.take(),
        [
            E::ConfigSize { width, height },
            E::ConfigOutput {
                linear_id: output_id
            },
            E::ConfigAllowAllWorkspaces { allow_all: false },
            E::ConfigAllowWorkspace {
                linear_id: ws1.id.raw()
            },
            E::ConfigUseLinearBuffers { use_linear: false },
            E::ConfigRunning { running: false },
            E::ConfigDone { serial: 2 },
        ]
    );
    client.send_jay_screencast_ack_config(sc.id, 2);
    client.sync().await;
    tassert!(sc.take().is_empty());

    client.send_jay_screencast_set_output(sc.id, JayOutputId::NONE);
    client.send_jay_screencast_set_use_linear_buffers(sc.id, true);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    tassert_eq!(ds.output.screencasts.len(), 0);
    tassert!(!ws1.has_capture.get());
    tassert_eq!(
        sc.take(),
        [
            E::ConfigAllowAllWorkspaces { allow_all: false },
            E::ConfigAllowWorkspace {
                linear_id: ws1.id.raw()
            },
            E::ConfigUseLinearBuffers { use_linear: true },
            E::ConfigRunning { running: false },
            E::ConfigDone { serial: 3 },
        ]
    );
    client.send_jay_screencast_ack_config(sc.id, 3);

    client.send_jay_screencast_set_output(sc.id, jay_output);
    client.send_jay_screencast_touch_allowed_workspaces(sc.id);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    tassert_eq!(ds.output.screencasts.len(), 1);
    tassert!(!ws1.has_capture.get());
    tassert_eq!(
        sc.take(),
        [
            E::ConfigSize { width, height },
            E::ConfigOutput {
                linear_id: output_id
            },
            E::ConfigAllowAllWorkspaces { allow_all: false },
            E::ConfigUseLinearBuffers { use_linear: true },
            E::ConfigRunning { running: false },
            E::ConfigDone { serial: 4 },
        ]
    );
    client.send_jay_screencast_ack_config(sc.id, 4);

    client.send_jay_screencast_set_use_linear_buffers(sc.id, false);
    client.send_jay_screencast_configure(sc.id);
    client.send_jay_screencast_set_use_linear_buffers(sc.id, true);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    tassert_eq!(
        sc.take(),
        [
            E::ConfigSize { width, height },
            E::ConfigOutput {
                linear_id: output_id
            },
            E::ConfigAllowAllWorkspaces { allow_all: false },
            E::ConfigUseLinearBuffers { use_linear: true },
            E::ConfigRunning { running: false },
            E::ConfigDone { serial: 5 },
        ]
    );
    client.send_jay_screencast_ack_config(sc.id, 5);

    run.cfg.show_workspace(ds.seat.id(), "2")?;
    client.sync().await;
    let ws2 = ds.output.workspace2()?;
    tassert_ne!(ws2.id, ws1.id);
    tassert!(!run.state.workspaces.contains("1"));
    client.send_jay_screencast_allow_workspace(sc.id, jw1);
    client.send_jay_screencast_set_use_linear_buffers(sc.id, false);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    tassert!(!ws2.has_capture.get());
    tassert_eq!(
        sc.take(),
        [
            E::ConfigSize { width, height },
            E::ConfigOutput {
                linear_id: output_id
            },
            E::ConfigAllowAllWorkspaces { allow_all: false },
            E::ConfigUseLinearBuffers { use_linear: false },
            E::ConfigRunning { running: false },
            E::ConfigDone { serial: 6 },
        ]
    );
    client.send_jay_screencast_ack_config(sc.id, 6);

    let ws3 = ds.output.create_normal_workspace("3");
    let jw2 = ws2.first_jay_workspace()?;
    client.send_jay_screencast_allow_workspace(sc.id, jw2);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    tassert!(ws2.has_capture.get());
    tassert!(!ws3.has_capture.get());
    tassert!(sc.take().is_empty());

    client.send_jay_screencast_destroy(sc.id);
    client.sync().await;
    tassert_eq!(ds.output.screencasts.len(), 0);
    tassert!(!ws2.has_capture.get());

    let second = run.create_second_output().await?;
    let jay_output2 = get_jay_output(&client, &second);
    let sc2 = client.create_jay_screencast();
    client.send_jay_screencast_set_output(sc2.id, jay_output2);
    client.send_jay_screencast_configure(sc2.id);
    client.sync().await;
    tassert_eq!(second.screencasts.len(), 1);
    tassert_eq!(sc2.take().last(), Some(&E::ConfigDone { serial: 1 }));
    run.state
        .virtual_outputs
        .remove_output(&run.state, "second");
    client.sync().await;
    tassert_eq!(sc2.take(), [E::Destroyed]);

    let sc3 = client.create_jay_screencast();
    client.send_jay_screencast_set_output(sc3.id, jay_output2);
    client.send_jay_screencast_configure(sc3.id);
    client.sync().await;
    tassert_eq!(sc3.take(), [E::Destroyed]);

    let buffer = client.create_dmabuf_buffer(width, height)?;
    client.send_jay_screencast_set_output(sc2.id, jay_output);
    client.send_jay_screencast_set_allow_all_workspaces(sc2.id, true);
    client.send_jay_screencast_allow_workspace(sc2.id, jw2);
    client.send_jay_screencast_touch_allowed_workspaces(sc2.id);
    client.send_jay_screencast_set_use_linear_buffers(sc2.id, true);
    client.send_jay_screencast_set_running(sc2.id, true);
    client.send_jay_screencast_set_toplevel(sc2.id, JayToplevelId::NONE);
    client.send_jay_screencast_clear_buffers(sc2.id);
    client.send_jay_screencast_add_buffer(sc2.id, buffer.id);
    client.send_jay_screencast_ack_config(sc2.id, 1);
    client.send_jay_screencast_ack_buffers(sc2.id, 0);
    client.send_jay_screencast_release_buffer(sc2.id, 100);
    client.send_jay_screencast_configure(sc2.id);
    client.sync().await;
    tassert!(sc2.take().is_empty());
    tassert_eq!(ds.output.screencasts.len(), 0);
    tassert!(run.state.clients.get(client.id).is_ok());
    client.send_jay_screencast_destroy(sc2.id);
    client.send_jay_screencast_destroy(sc3.id);

    let sc4 = client.create_jay_screencast();
    client.send_jay_screencast_set_output(sc4.id, jay_output);
    client.send_jay_screencast_configure(sc4.id);
    client.sync().await;
    tassert_eq!(ds.output.screencasts.len(), 1);
    tassert_eq!(sc4.take().last(), Some(&E::ConfigDone { serial: 1 }));
    let ctx = run.state.render_ctx.get();
    client.lookup(sc4.id)?.schedule_realloc_or_reconfigure();
    run.state.set_render_ctx(None);
    client.sync().await;
    tassert_eq!(ds.output.screencasts.len(), 0);
    let events = sc4.take();
    tassert!(!events.is_empty());
    tassert!(events.iter().all(|e| *e == E::Destroyed));

    let sc5 = client.create_jay_screencast();
    client.send_jay_screencast_add_buffer(sc5.id, buffer.id);
    client.sync().await;
    tassert_eq!(sc5.take(), [E::Destroyed]);
    client.send_jay_screencast_destroy(sc4.id);
    client.send_jay_screencast_destroy(sc5.id);
    client.sync().await;
    run.state.set_render_ctx(ctx);

    let gfx = run.backend.replace_render_context(Default::default())?;
    gfx.fail_dmabuf_fb.set(true);
    let sc6 = client.create_jay_screencast();
    client.send_jay_screencast_add_buffer(sc6.id, buffer.id);
    client.sync().await;
    gfx.fail_dmabuf_fb.set(false);
    tassert_eq!(sc6.take(), [E::Destroyed]);
    tassert!(run.state.clients.get(client.id).is_ok());

    let errors: [fn(&TestClient); _] = [
        |client| {
            let sc = client.create_jay_screencast();
            client.send_jay_screencast_set_output(sc.id, client.new_synthetic_id());
        },
        |client| {
            let sc = client.create_jay_screencast();
            client.send_jay_screencast_allow_workspace(sc.id, client.new_synthetic_id());
        },
        |client| {
            let sc = client.create_jay_screencast();
            client.send_jay_screencast_set_toplevel(sc.id, client.new_synthetic_id());
        },
        |client| {
            let sc = client.create_jay_screencast();
            client.send_jay_screencast_add_buffer(sc.id, client.new_synthetic_id());
        },
        |client| {
            let sc = client.create_jay_screencast();
            let buffer = client.create_single_pixel_buffer(Color::SOLID_BLACK);
            client.send_jay_screencast_add_buffer(sc.id, buffer.id);
        },
        |client| {
            let sc = client.create_jay_screencast();
            client.send_jay_screencast_release_buffer(sc.id, 0);
        },
    ];
    for error in errors {
        let client = run.create_client()?;
        error(&client);
        client.sync().await;
        tassert!(run.state.clients.get(client.id).is_err());
    }

    Ok(())
}

fn get_jay_output(client: &TestClient, output: &OutputNode) -> JayOutputId {
    let wl_output: WlOutputId = client.bind_global(output.global.name, WlOutput, 4);
    client.send_jay_compositor_get_output(wl_output)
}
