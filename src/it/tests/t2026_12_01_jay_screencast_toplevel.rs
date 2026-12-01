use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_screencast::TestJayScreencastEvent as E;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::TreeTimeline::RenderTL;
use crate::wire::JayToplevelId;
use crate::wire::WlBufferId;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let gfx = run.backend.replace_render_context(Default::default())?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;
    let ws1 = ds.output.workspace2()?;
    let output = &ds.output;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let data = win.tl.server.tl_data();
    tassert!(data.visible[LiveTL].get());
    let identifier = data.identifier.get().to_string();
    let _select = client.send_jay_compositor_get_toplevel(&identifier);
    client.sync().await;
    let jtl = match data.jay_toplevels.lock().values().next() {
        Some(jtl) => jtl.id,
        None => bail!("toplevel has no jay toplevel"),
    };
    let (width, height) = data.desired_pixel_size(LiveTL);
    let buffer = client.create_dmabuf_buffer(width, height)?;

    let sc = client.create_jay_screencast();
    client.send_jay_screencast_add_buffer(sc.id, buffer.id);
    client.send_jay_screencast_set_toplevel(sc.id, jtl);
    client.send_jay_screencast_set_running(sc.id, true);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    let server = client.lookup(sc.id)?;
    tassert_eq!(data.jay_screencasts.len(), 1);
    tassert_eq!(
        sc.take(),
        [
            E::ConfigSize { width, height },
            E::ConfigAllowAllWorkspaces { allow_all: false },
            E::ConfigUseLinearBuffers { use_linear: false },
            E::ConfigRunning { running: true },
            E::ConfigDone { serial: 1 },
        ]
    );
    client.send_jay_screencast_ack_config(sc.id, 1);

    output.latched(false);
    client.sync().await;
    tassert_eq!(sc.take(), [E::Ready { idx: 0 }]);
    output.latched(false);
    client.sync().await;
    tassert_eq!(sc.take(), [E::MissedFrame]);
    client.send_jay_screencast_release_buffer(sc.id, 0);
    client.sync().await;
    output.latched(false);
    client.sync().await;
    tassert_eq!(sc.take(), [E::Ready { idx: 0 }]);
    client.send_jay_screencast_release_buffer(sc.id, 0);
    client.sync().await;

    gfx.fail_render.set(true);
    output.latched(false);
    client.sync().await;
    gfx.fail_render.set(false);
    tassert_eq!(sc.take(), [E::MissedFrame]);
    output.latched(false);
    client.sync().await;
    tassert_eq!(sc.take(), [E::Ready { idx: 0 }]);
    output.latched(false);
    client.sync().await;
    tassert_eq!(sc.take(), [E::MissedFrame]);

    let ws2 = output.create_normal_workspace("2");
    run.state.show_workspace2(None, output, &ws2);
    tassert!(!data.visible[LiveTL].get());
    client.send_jay_screencast_release_buffer(sc.id, 0);
    client.sync().await;
    output.latched(false);
    client.sync().await;
    tassert!(sc.take().is_empty());

    let sc2 = client.create_jay_screencast();
    client.send_jay_screencast_set_toplevel(sc2.id, jtl);
    client.send_jay_screencast_set_running(sc2.id, true);
    client.send_jay_screencast_configure(sc2.id);
    client.sync().await;
    tassert_eq!(data.jay_screencasts.len(), 2);
    tassert_eq!(sc2.take().last(), Some(&E::ConfigDone { serial: 1 }));
    output.latched(false);
    client.sync().await;
    tassert!(sc2.take().is_empty());
    run.state.show_workspace2(None, output, &ws1);
    tassert!(data.visible[LiveTL].get());
    output.latched(false);
    client.sync().await;
    tassert_eq!(sc.take(), [E::Ready { idx: 0 }]);
    tassert_eq!(sc2.take(), [E::MissedFrame]);
    client.send_jay_screencast_release_buffer(sc.id, 0);

    client.send_jay_screencast_set_running(sc.id, false);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    output.latched(false);
    run.state.pending_toplevel_screencasts.push(server.clone());
    client.sync().await;
    tassert!(sc.take().is_empty());
    tassert_eq!(sc2.take(), [E::MissedFrame]);

    let wl_output: WlOutputId = client.bind_global(output.global.name, WlOutput, 4);
    let jay_output = client.send_jay_compositor_get_output(wl_output);
    client.send_jay_screencast_set_output(sc.id, jay_output);
    client.send_jay_screencast_set_running(sc.id, true);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    tassert_eq!(data.jay_screencasts.len(), 1);
    tassert_eq!(sc.take().last(), Some(&E::ConfigDone { serial: 2 }));
    client.send_jay_screencast_ack_config(sc.id, 2);
    run.state.pending_toplevel_screencasts.push(server.clone());
    client.sync().await;
    tassert!(sc.take().is_empty());

    client.send_jay_screencast_set_toplevel(sc.id, JayToplevelId::NONE);
    client.send_jay_screencast_set_use_linear_buffers(sc.id, true);
    client.send_jay_screencast_configure(sc.id);
    client.sync().await;
    tassert_eq!(sc.take().last(), Some(&E::ConfigDone { serial: 3 }));
    client.send_jay_screencast_ack_config(sc.id, 3);
    server.update_latch_listener();
    run.state.pending_toplevel_screencasts.push(server.clone());
    client.sync().await;
    tassert!(sc.take().is_empty());

    let win2 = client.create_window().await?;
    let data2 = win2.tl.server.tl_data();
    tassert!(data2.output_opt(RenderTL).is_none());
    let identifier2 = data2.identifier.get().to_string();
    let _select2 = client.send_jay_compositor_get_toplevel(&identifier2);
    client.sync().await;
    let jtl2 = match data2.jay_toplevels.lock().values().next() {
        Some(jtl) => jtl.id,
        None => bail!("toplevel has no jay toplevel"),
    };
    let buffer2 = client.create_dmabuf_buffer(1, 1)?;
    let sc4 = client.create_jay_screencast();
    client.send_jay_screencast_add_buffer(sc4.id, buffer2.id);
    client.send_jay_screencast_set_toplevel(sc4.id, jtl2);
    client.send_jay_screencast_set_running(sc4.id, true);
    client.send_jay_screencast_configure(sc4.id);
    client.sync().await;
    tassert_eq!(data2.jay_screencasts.len(), 1);
    tassert!(sc4.take().is_empty());
    run.state
        .pending_toplevel_screencasts
        .push(client.lookup(sc4.id)?);
    client.sync().await;
    tassert_eq!(sc4.take(), [E::Ready { idx: 0 }]);

    client.send_jay_screencast_set_toplevel(sc.id, jtl);
    client.send_jay_screencast_configure(sc.id);
    win.surface.attach(WlBufferId::NONE);
    win.surface.commit();
    client.sync().await;
    tassert!(data.jay_screencasts.is_empty());
    tassert_eq!(sc.take(), [E::Destroyed]);
    tassert_eq!(sc2.take(), [E::Destroyed]);
    run.state.pending_toplevel_screencasts.push(server.clone());
    client.sync().await;
    tassert!(sc.take().is_empty());

    let sc3 = client.create_jay_screencast();
    client.send_jay_screencast_set_toplevel(sc3.id, jtl);
    client.send_jay_screencast_configure(sc3.id);
    client.sync().await;
    tassert_eq!(sc3.take(), [E::Destroyed]);

    Ok(())
}
