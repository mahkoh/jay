use crate::ifs::color_management::RENDER_INTENT_PERCEPTUAL;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_color_manager::TestColorManager;
use crate::it::test_ifs::test_image_capture_source_colors::TestImageCaptureSourceColors;
use crate::it::testrun::TestRun;
use crate::theme::Color;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn preferred(
    client: &TestClient,
    cm: &TestColorManager,
    colors: &TestImageCaptureSourceColors,
) -> TestResult<u64> {
    let desc = cm.get_image_description(colors.get_preferred());
    client.sync().await;
    desc.identity()
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let client = run.create_client()?;
    let cm = client.get_color_manager();
    let color_manager = &run.state.color_manager;
    let output_cd = || {
        ds.output.node_state[LiveTL]
            .color_description
            .get()
            .id
            .raw()
    };

    let output = client.bind_output(&ds.output, 4);
    let output_source = client.create_output_image_capture_source(output.id);
    let output_colors = client.get_capture_source_colors(output_source);
    let output_changed = output_colors.preferred_changed.expect()?;
    tassert_eq!(preferred(&client, &cm, &output_colors).await?, output_cd());
    output_changed.none()?;

    let old_output_cd = output_cd();
    ds.output.set_brightness(Some(200.0));
    client.sync().await;
    let new_output_cd = output_cd();
    tassert_ne!(old_output_cd, new_output_cd);
    tassert_eq!(output_changed.next()?, new_output_cd);
    output_changed.none()?;
    tassert_eq!(
        preferred(&client, &cm, &output_colors).await?,
        new_output_cd
    );

    let list = client.new_foreign_toplevel_list();
    let win = client.create_window().await?;
    win.map2().await?;
    client.sync().await;
    let handles = list.toplevels.take();
    tassert_eq!(handles.len(), 1);

    let tl_source = client.create_toplevel_image_capture_source(handles[0].id);
    let tl_colors = client.get_capture_source_colors(tl_source);
    let tl_changed = tl_colors.preferred_changed.expect()?;
    let srgb = color_manager.srgb_gamma22().id.raw();
    tassert_eq!(preferred(&client, &cm, &tl_colors).await?, srgb);
    tl_changed.none()?;

    let scrgb = cm.create_windows_scrgb();
    let cm_surface = cm.get_surface(&win.surface);
    cm_surface.set_image_description(&scrgb, RENDER_INTENT_PERCEPTUAL);
    client.sync().await;
    let scrgb_id = scrgb.identity()?;
    tassert_eq!(scrgb_id, color_manager.windows_scrgb().id.raw());
    tl_changed.none()?;

    win.surface.commit();
    client.sync().await;
    tassert_eq!(tl_changed.next()?, scrgb_id);
    tl_changed.none()?;
    tassert_eq!(preferred(&client, &cm, &tl_colors).await?, scrgb_id);

    cm_surface.unset_image_description();
    win.surface.commit();
    client.sync().await;
    tassert_eq!(tl_changed.next()?, srgb);
    tl_changed.none()?;
    tassert_eq!(preferred(&client, &cm, &tl_colors).await?, srgb);
    output_changed.none()?;

    let session = client.create_image_copy_capture_session(output_source);
    let frame = session.create_frame();
    client.set_frame_image_description(&frame, &scrgb);
    let sync = client.display_sync();
    client.sync().await;
    tassert!(sync.done.get());

    let buffer = client.create_single_pixel_buffer(Color::SOLID_BLACK);
    frame.attach_buffer(buffer.id);
    frame.capture();
    client.set_frame_image_description(&frame, &scrgb);
    let sync = client.display_sync();
    client.sync().await;
    tassert!(!sync.done.get());

    Ok(())
}
