use crate::globals::Singleton;
use crate::ifs::xdg_session_manager_v1::REASON_LAUNCH;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::scale::Scale;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::WlBufferId;
use crate::wire::ZwlrForeignToplevelManagerV1Id;
use std::rc::Rc;

testcase!();

/// Test that toplevels keep screencasts, image copy sessions, foreign toplevel
/// handles, and sessions up to date.
async fn test(run: Rc<TestRun>) -> TestResult {
    let setup = run.create_session_management_setup().await?;
    let out1 = setup.outputs[0].node.clone();
    let out2 = setup.outputs[1].node.clone();
    let ws1 = out1.create_normal_workspace("1");
    let ws2 = out2.create_normal_workspace("2");

    let client = run.create_client()?;
    let observer = run.create_client()?;

    // Add the toplevel to a session before it is mapped.
    let win = client.create_window().await?;
    let session = client.get_session(REASON_LAUNCH, None);
    session.result_created().await?;
    let _toplevel_session = session.add_toplevel(&win, "win");
    client.sync().await;
    let data = win.tl.server.tl_data();
    tassert!(data.session.is_some());
    tassert!(data.workspace[LiveTL].is_none());
    win.tl.core.set_title("title");
    client.send_xdg_toplevel_set_app_id(win.tl.core.id, "app");
    win.map2().await?;
    tassert_eq!(win.workspace_id(), Some(ws1.id));

    // Foreign toplevel lists and managers created after the toplevel was mapped.
    let list = observer.new_foreign_toplevel_list();
    let _manager: ZwlrForeignToplevelManagerV1Id =
        observer.get_synthetic_singleton(Singleton::ZwlrForeignToplevelManagerV1);
    observer.sync().await;
    let handles = list.toplevels.take();
    tassert_eq!(handles.len(), 1);
    let handle = &handles[0];
    let identifier = data.identifier.get().to_string();
    tassert_eq!(handle.identifier.take().as_deref(), Some(&*identifier));
    tassert_eq!(handle.title.take().as_deref(), Some("title"));
    tassert_eq!(handle.app_id.take().as_deref(), Some("app"));
    tassert_eq!(data.handles.len(), 1);
    tassert_eq!(data.manager_handles.len(), 1);

    // Title and app id changes are sent to the handles.
    win.tl.core.set_title("title2");
    client.send_xdg_toplevel_set_app_id(win.tl.core.id, "app2");
    client.sync().await;
    observer.sync().await;
    tassert_eq!(handle.title.take().as_deref(), Some("title2"));
    tassert_eq!(handle.app_id.take().as_deref(), Some("app2"));
    client.send_xdg_toplevel_set_app_id(win.tl.core.id, "app2");
    client.sync().await;
    observer.sync().await;
    tassert_eq!(handle.app_id.take(), None);
    tassert_eq!(&*data.app_id.borrow(), "app2");

    // Activation and fullscreen changes are sent to the manager handles.
    let seat = run.get_seat("default")?;
    tassert!(!data.active());
    seat.focus_node(win.surface.server.clone());
    tassert!(data.active());
    win.tl.server.clone().tl_set_fullscreen(true, None);
    tassert!(data.is_fullscreen[LiveTL].get());
    win.tl.server.clone().tl_set_fullscreen(false, None);
    tassert!(!data.is_fullscreen[LiveTL].get());

    // Capture the toplevel.
    let _select = observer.send_jay_compositor_get_toplevel(&identifier);
    observer.sync().await;
    tassert_eq!(data.jay_toplevels.len(), 1);
    let jay_toplevel = match data.jay_toplevels.lock().values().next() {
        Some(jtl) => jtl.clone(),
        None => bail!("toplevel has no jay toplevel"),
    };
    let screencast = observer.send_jay_compositor_create_screencast();
    observer.send_jay_screencast_set_toplevel(screencast, jay_toplevel.id);
    observer.send_jay_screencast_configure(screencast);
    let source =
        observer.send_ext_foreign_toplevel_image_capture_source_manager_v1_create_source(handle.id);
    let _copy_session = observer.send_ext_image_copy_capture_manager_v1_create_session(source, 0);
    observer.sync().await;
    tassert_eq!(data.jay_screencasts.len(), 1);
    tassert_eq!(data.ext_copy_sessions.len(), 1);

    // The size of the toplevel changes when another toplevel is mapped next to
    // it.
    let extents = data.desired_extents.get();
    let win2 = client.create_window().await?;
    win2.map2().await?;
    tassert_ne!(data.desired_extents.get().size(), extents.size());
    tassert_eq!(win2.workspace_id(), Some(ws1.id));

    // Changing the scale of the output changes the pixel size of the toplevel.
    let (width, height) = data.desired_extents.get().size();
    tassert_eq!(data.desired_pixel_size(LiveTL), (width, height));
    out1.set_preferred_scale(Scale::from_int(2));
    client.sync().await;
    let (width, height) = data.desired_extents.get().size();
    tassert_eq!(data.desired_pixel_size(LiveTL), (2 * width, 2 * height));

    // Moving the toplevel to a workspace on another output.
    win.set_workspace(&ws2);
    tassert_eq!(win.workspace_id(), Some(ws2.id));
    tassert_eq!(data.output(LiveTL).id, out2.id);
    tassert_eq!(data.output_opt(LiveTL).map(|o| o.id), Some(out2.id));

    // Hiding and showing the workspace of the toplevel.
    let ws3 = out2.create_normal_workspace("3");
    tassert!(data.visible[LiveTL].get());
    run.state.show_workspace2(None, &out2, &ws3);
    tassert!(!data.visible[LiveTL].get());
    run.state.show_workspace2(None, &out2, &ws2);
    tassert!(data.visible[LiveTL].get());
    tassert_eq!(data.jay_screencasts.len(), 1);
    tassert_eq!(data.ext_copy_sessions.len(), 1);

    // Unmapping the toplevel destroys everything attached to it.
    win.surface.attach(WlBufferId::NONE);
    win.surface.commit();
    client.sync().await;
    observer.sync().await;
    tassert!(jay_toplevel.destroyed.get());
    tassert!(data.jay_toplevels.is_empty());
    tassert!(data.jay_screencasts.is_empty());
    tassert!(data.ext_copy_sessions.is_empty());
    tassert!(data.handles.is_empty());
    tassert!(data.manager_handles.is_empty());
    tassert!(handle.closed.get());

    Ok(())
}
