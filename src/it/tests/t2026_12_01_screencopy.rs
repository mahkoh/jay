use crate::format::XRGB8888;
use crate::gfx_api::AcquireSync;
use crate::gfx_api::ReleaseSync;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_screencopy_frame::TestScreencopyBuffer;
use crate::it::test_ifs::test_screencopy_frame::TestScreencopyDamage;
use crate::it::test_ifs::test_screencopy_frame::TestScreencopyLinuxDmabuf;
use crate::it::test_ifs::test_shm_buffer::TestShmBuffer;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::NodeBase;
use crate::tree::OutputNode;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

const GREEN: [u8; 3] = [0, 255, 0];

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let enter = seat.pointer.enter.expect()?;
    let win = client.create_window().await?;
    win.set_color(GREEN[0], GREEN[1], GREEN[2], 255);
    win.map2().await?;
    let win_abs_rect = win.tl.server.node_absolute_position(LiveTL);
    let (x, y) = win_abs_rect.center();
    ds.move_to(x, y);
    client.sync().await;
    seat.pointer
        .set_cursor(enter.last().with_context(|| "enter")?.serial, None, 0, 0);
    let output_pos = ds.output.node_state[LiveTL].pos.get();
    let win_rect = win_abs_rect.move_(-output_pos.x1(), -output_pos.y1());
    let mode = ds.output.global.mode.get();
    let output = client.bind_output(&ds.output, 4).id;

    let frame = client.capture_output(output);
    client.sync().await;
    tassert_eq!(
        frame.buffer.get(),
        Some(TestScreencopyBuffer {
            format: XRGB8888.wl_id.unwrap(),
            width: mode.width as u32,
            height: mode.height as u32,
            stride: mode.width as u32 * 4,
        }),
    );
    tassert_eq!(
        frame.linux_dmabuf.get(),
        Some(TestScreencopyLinuxDmabuf {
            format: XRGB8888.drm,
            width: mode.width as u32,
            height: mode.height as u32,
        }),
    );
    tassert!(frame.buffer_done.get());
    let full = create_xrgb_buffer(&client, mode.width, mode.height)?;
    let connector_data = &ds.output.global.connector;
    connector_data.damaged.set(false);
    frame.copy(&full);
    client.sync().await;
    tassert!(connector_data.damaged.get());
    tassert!(!frame.ready.get());
    present(&run, &ds.output)?;
    client.sync().await;
    tassert!(frame.ready.get());
    tassert!(!frame.failed.get());
    tassert_eq!(frame.damage.get(), None);
    check_color(&full, mode.width, win_rect, GREEN)?;

    let region = Rect::new_sized_saturating(win_rect.x1() + 10, win_rect.y1() - 10, 30, 40);
    let frame = client.capture_output_region(
        output,
        region.x1(),
        region.y1(),
        region.width(),
        region.height(),
    );
    client.sync().await;
    tassert_eq!(
        frame.buffer.get(),
        Some(TestScreencopyBuffer {
            format: XRGB8888.wl_id.unwrap(),
            width: 30,
            height: 40,
            stride: 120,
        }),
    );
    let buffer = create_xrgb_buffer(&client, 30, 40)?;
    frame.copy_with_damage(&buffer);
    client.sync().await;
    present(&run, &ds.output)?;
    client.sync().await;
    tassert!(frame.ready.get());
    tassert!(!frame.failed.get());
    tassert_eq!(
        frame.damage.get(),
        Some(TestScreencopyDamage {
            x: 0,
            y: 0,
            width: output_pos.width() as u32,
            height: output_pos.height() as u32,
        }),
    );
    check_region(&full, mode.width, &buffer, region)?;

    let frame = client.capture_output_region(output, -10, -10, 30, 30);
    client.sync().await;
    tassert_eq!(
        frame.buffer.get(),
        Some(TestScreencopyBuffer {
            format: XRGB8888.wl_id.unwrap(),
            width: 20,
            height: 20,
            stride: 80,
        }),
    );

    let frame = client.capture_output(output);
    let buffer = create_xrgb_buffer(&client, mode.width, mode.height)?;
    frame.copy(&buffer);
    client.send_wl_buffer_destroy(buffer.buffer.id);
    client.sync().await;
    present(&run, &ds.output)?;
    client.sync().await;
    tassert!(frame.failed.get());
    tassert!(!frame.ready.get());

    Ok(())
}

fn create_xrgb_buffer(
    client: &TestClient,
    width: i32,
    height: i32,
) -> TestResult<Rc<TestShmBuffer>> {
    let pool = client.create_shm_pool((width * height * 4) as usize)?;
    pool.create_buffer(0, width, height, width * 4, XRGB8888)
}

fn present(run: &TestRun, output: &Rc<OutputNode>) -> TestResult {
    let Some(ctx) = run.state.render_ctx.get() else {
        bail!("No render context");
    };
    let mode = output.global.mode.get();
    let (fb, tex) =
        ctx.create_read_write_img(&run.state.dma_buf_ids, mode.width, mode.height, XRGB8888)?;
    let cd = run.state.color_manager.srgb_gamma22();
    run.state.present_output(
        output,
        &fb,
        cd,
        AcquireSync::Unnecessary,
        ReleaseSync::None,
        &tex,
        false,
        None,
        cd,
    )?;
    Ok(())
}

fn check_region(
    full: &TestShmBuffer,
    full_width: i32,
    buffer: &TestShmBuffer,
    region: Rect,
) -> TestResult {
    for y in 0..region.height() {
        for x in 0..region.width() {
            let offset = ((y * region.width() + x) * 4) as usize;
            let full_offset = (((region.y1() + y) * full_width + region.x1() + x) * 4) as usize;
            let pixel = [
                buffer[offset].get(),
                buffer[offset + 1].get(),
                buffer[offset + 2].get(),
            ];
            let expected = [
                full[full_offset].get(),
                full[full_offset + 1].get(),
                full[full_offset + 2].get(),
            ];
            if pixel != expected {
                bail!("Region pixel at ({x}, {y}) has BGR {pixel:?} instead of {expected:?}");
            }
        }
    }
    Ok(())
}

fn check_color(buffer: &TestShmBuffer, width: i32, rect: Rect, rgb: [u8; 3]) -> TestResult {
    let [r, g, b] = rgb;
    for y in rect.y1()..rect.y2() {
        for x in rect.x1()..rect.x2() {
            let offset = ((y * width + x) * 4) as usize;
            let pixel = [
                buffer[offset].get(),
                buffer[offset + 1].get(),
                buffer[offset + 2].get(),
            ];
            if pixel != [b, g, r] {
                bail!(
                    "Pixel at ({x}, {y}) has BGR {pixel:?} instead of {:?}",
                    [b, g, r]
                );
            }
        }
    }
    Ok(())
}
