use crate::fixed::Fixed;
use crate::format::ARGB8888;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_ext_image_copy_capture_frame::FAILURE_REASON_STOPPED;
use crate::it::test_ifs::test_ext_image_copy_capture_frame::TestExtImageCopyCaptureFrame;
use crate::it::test_ifs::test_ext_image_copy_capture_frame::TestFrameResult;
use crate::it::test_ifs::test_ext_image_copy_capture_session::TestExtImageCopyCaptureSession;
use crate::it::test_ifs::test_shm_buffer::TestShmBuffer;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use std::rc::Rc;

testcase!();

const ARGB8888_RED: [u8; 4] = [0, 0, 255, 255];
const ARGB8888_GREEN: [u8; 4] = [0, 255, 0, 255];

async fn test(run: Rc<TestRun>) -> TestResult {
    run.backend.install_render_context(Default::default())?;
    let (_vo, output) = run.create_virtual_output("o", 60_000).await?;
    let ws = output.create_normal_workspace("1");

    let app = run.create_client()?;
    let capturer = run.create_client()?;
    let toplevels = capturer.new_foreign_toplevel_list();

    let win = app.create_window().await?;
    win.set_color(255, 0, 0, 255);
    win.map2().await?;
    tassert_eq!(win.workspace_id(), Some(ws.id));
    for seat in run.state.globals.seats.lock().values() {
        seat.pointer_cursor()
            .set_position(Fixed::from_int(0), Fixed::from_int(0));
    }

    let output_id: WlOutputId = capturer.bind_global(output.global.name, WlOutput, 1);
    let source = capturer.create_output_image_capture_source(output_id);
    let session = capturer.create_image_copy_capture_session(source);
    capturer.sync().await;
    tassert!(session.done.get());
    tassert!(!session.stopped.get());
    let (width, height) = output.pixel_size();
    tassert_eq!(session.width.get() as i32, width);
    tassert_eq!(session.height.get() as i32, height);
    let argb8888 = ARGB8888.wl_id.unwrap_or(ARGB8888.drm);
    tassert!(session.shm_formats.borrow().contains(&argb8888));

    let buffer = capturer.create_shm_buffer(width, height)?;
    let win_rect = win.tl.server.node_absolute_position(LiveTL);
    let sample_x = win_rect.x1() + win_rect.width() / 4;
    let sample_y = win_rect.y1() + win_rect.height() / 4;

    let frame = capture(&session, &buffer, width, height);
    tassert_eq!(frame.result().await, TestFrameResult::Ready);
    tassert_eq!(frame.transform.get(), Some(0));
    tassert_eq!(
        &*frame.damage.borrow(),
        &[Rect::new_sized_saturating(0, 0, width, height)],
    );
    tassert!(frame.presentation_time.get().is_some());
    tassert_eq!(pixel(&buffer, width, sample_x, sample_y), ARGB8888_RED);
    frame.destroy();

    win.set_color(0, 255, 0, 255);
    win.map().await?;

    let frame = capture(&session, &buffer, width, height);
    tassert_eq!(frame.result().await, TestFrameResult::Ready);
    tassert_eq!(pixel(&buffer, width, sample_x, sample_y), ARGB8888_GREEN);
    frame.destroy();

    capturer.sync().await;
    tassert_eq!(toplevels.toplevels.borrow().len(), 1);
    let handle = toplevels.toplevels.borrow()[0].clone();
    let source = capturer.create_toplevel_image_capture_source(handle.id);
    let tl_session = capturer.create_image_copy_capture_session(source);
    capturer.sync().await;
    tassert!(tl_session.done.get());
    tassert!(!tl_session.stopped.get());
    let tl_width = win.tl.core.width.get();
    let tl_height = win.tl.core.height.get();
    tassert_eq!(tl_session.width.get() as i32, tl_width);
    tassert_eq!(tl_session.height.get() as i32, tl_height);

    let tl_buffer = capturer.create_shm_buffer(tl_width, tl_height)?;
    let frame = capture(&tl_session, &tl_buffer, tl_width, tl_height);
    tassert_eq!(frame.result().await, TestFrameResult::Ready);
    tassert_eq!(frame.transform.get(), Some(0));
    tassert!(frame.presentation_time.get().is_some());
    for y in 0..tl_height {
        for x in 0..tl_width {
            tassert_eq!(pixel(&tl_buffer, tl_width, x, y), ARGB8888_GREEN);
        }
    }
    frame.destroy();

    let frame = tl_session.create_frame();
    frame.attach_buffer(tl_buffer.buffer.id);
    win.tl.core.destroy();
    app.sync().await;
    capturer.sync().await;
    tassert!(tl_session.stopped.get());
    tassert!(!session.stopped.get());
    frame.capture();
    tassert_eq!(
        frame.result().await,
        TestFrameResult::Failed {
            reason: FAILURE_REASON_STOPPED,
        },
    );

    Ok(())
}

fn capture(
    session: &TestExtImageCopyCaptureSession,
    buffer: &TestShmBuffer,
    width: i32,
    height: i32,
) -> Rc<TestExtImageCopyCaptureFrame> {
    let frame = session.create_frame();
    frame.attach_buffer(buffer.buffer.id);
    frame.damage_buffer(0, 0, width, height);
    frame.capture();
    frame
}

fn pixel(buffer: &TestShmBuffer, width: i32, x: i32, y: i32) -> [u8; 4] {
    let offset = ((y * width + x) * 4) as usize;
    [0, 1, 2, 3].map(|i| buffer[offset + i].get())
}
