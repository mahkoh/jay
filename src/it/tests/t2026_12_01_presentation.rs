use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_presentation_feedback::TestPresentationResult;
use crate::it::test_ifs::test_presentation_feedback::TestPresented;
use crate::it::testrun::TestRun;
use crate::theme::Color;
use crate::tree::OutputNode;
use crate::tree::PF_HW_CLOCK;
use crate::tree::PF_HW_COMPLETION;
use crate::tree::PF_VRR;
use crate::tree::PF_VSYNC;
use crate::tree::PF_ZERO_COPY;
use crate::tree::PresentFlags;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use std::rc::Rc;
use uapi::c;

testcase!();

const KIND_VSYNC: u32 = 0x1;
const KIND_HW_CLOCK: u32 = 0x2;
const KIND_HW_COMPLETION: u32 = 0x4;
const KIND_ZERO_COPY: u32 = 0x8;
const KIND_FIXED_RATE: u32 = 0x10;

const REFRESH: u32 = 16_666_666;

fn present(output: &OutputNode, seq: u64, flags: PresentFlags) -> TestPresented {
    let tv_sec = 1000 + seq;
    let tv_nsec = 500 + seq as u32;
    output.presented(tv_sec, tv_nsec, REFRESH, seq, flags, u64::MAX);
    TestPresented {
        tv_sec,
        tv_nsec,
        refresh: REFRESH,
        seq,
        flags: 0,
    }
}

async fn test(run: Rc<TestRun>) -> TestResult {
    run.backend.install_default().await?;
    let client = run.create_client()?;
    let connector_id = run.backend.default_connector.id;
    let Some(output) = run.state.root.outputs.get(&connector_id) else {
        bail!("Default output does not exist");
    };

    let presentation = client.bind_presentation(3);
    let output_id: WlOutputId = client.bind_global(output.global.name, WlOutput, 4);
    client.sync().await;
    tassert_eq!(presentation.clock_id.get(), Some(c::CLOCK_MONOTONIC as u32));

    let window = client.create_window().await?;
    window.map2().await?;
    let surface = &window.surface.surface;

    let fb = presentation.feedback(surface);
    surface.commit();
    client.sync().await;
    tassert_eq!(fb.result.get(), None);
    run.state.latch(connector_id);
    client.sync().await;
    tassert_eq!(fb.result.get(), None);
    let expected = present(
        &output,
        1,
        PF_VSYNC | PF_HW_CLOCK | PF_HW_COMPLETION | PF_ZERO_COPY,
    );
    client.sync().await;
    tassert_eq!(
        fb.result.get(),
        Some(TestPresentationResult::Presented(TestPresented {
            flags: KIND_VSYNC
                | KIND_HW_CLOCK
                | KIND_HW_COMPLETION
                | KIND_ZERO_COPY
                | KIND_FIXED_RATE,
            ..expected
        })),
    );
    tassert_eq!(&*fb.sync_outputs.borrow(), &[output_id]);

    let fb = presentation.feedback(surface);
    surface.commit();
    client.sync().await;
    present(&output, 2, PF_VSYNC);
    client.sync().await;
    tassert_eq!(fb.result.get(), None);
    run.state.latch(connector_id);
    let expected = present(&output, 3, PF_VSYNC);
    client.sync().await;
    tassert_eq!(
        fb.result.get(),
        Some(TestPresentationResult::Presented(TestPresented {
            flags: KIND_VSYNC | KIND_FIXED_RATE,
            ..expected
        })),
    );

    let fb1 = presentation.feedback(surface);
    surface.commit();
    let fb2 = presentation.feedback(surface);
    surface.commit();
    client.sync().await;
    tassert_eq!(fb1.result.get(), Some(TestPresentationResult::Discarded));
    tassert_eq!(fb2.result.get(), None);
    run.state.latch(connector_id);
    let expected = present(&output, 4, PF_VSYNC);
    client.sync().await;
    tassert_eq!(
        fb2.result.get(),
        Some(TestPresentationResult::Presented(TestPresented {
            flags: KIND_VSYNC | KIND_FIXED_RATE,
            ..expected
        })),
    );

    let fb1 = presentation.feedback(surface);
    surface.commit();
    client.sync().await;
    run.state.latch(connector_id);
    let fb2 = presentation.feedback(surface);
    surface.commit();
    client.sync().await;
    let expected1 = present(&output, 5, PF_VSYNC);
    client.sync().await;
    tassert_eq!(
        fb1.result.get(),
        Some(TestPresentationResult::Presented(TestPresented {
            flags: KIND_VSYNC | KIND_FIXED_RATE,
            ..expected1
        })),
    );
    tassert_eq!(fb2.result.get(), None);
    run.state.latch(connector_id);
    let expected2 = present(&output, 6, PF_VSYNC);
    client.sync().await;
    tassert_eq!(
        fb2.result.get(),
        Some(TestPresentationResult::Presented(TestPresented {
            flags: KIND_VSYNC | KIND_FIXED_RATE,
            ..expected2
        })),
    );

    let fb = presentation.feedback(surface);
    surface.commit();
    client.sync().await;
    run.state.latch(connector_id);
    let expected = present(&output, 7, PF_VSYNC | PF_VRR);
    client.sync().await;
    tassert_eq!(
        fb.result.get(),
        Some(TestPresentationResult::Presented(TestPresented {
            flags: KIND_VSYNC,
            ..expected
        })),
    );

    let presentation_v1 = client.bind_presentation(1);
    let fb = presentation_v1.feedback(surface);
    surface.commit();
    client.sync().await;
    run.state.latch(connector_id);
    let expected = present(&output, 8, PF_VSYNC);
    client.sync().await;
    tassert_eq!(
        fb.result.get(),
        Some(TestPresentationResult::Presented(TestPresented {
            flags: KIND_VSYNC,
            ..expected
        })),
    );
    let fb = presentation_v1.feedback(surface);
    surface.commit();
    client.sync().await;
    run.state.latch(connector_id);
    let expected = present(&output, 9, PF_VSYNC | PF_VRR);
    client.sync().await;
    tassert_eq!(
        fb.result.get(),
        Some(TestPresentationResult::Presented(TestPresented {
            refresh: 0,
            flags: KIND_VSYNC,
            ..expected
        })),
    );

    let invisible = client.create_surface().await?;
    let buffer = client.create_single_pixel_buffer(Color::from_srgb(255, 0, 0));
    invisible.attach(buffer.id);
    let fb = presentation.feedback(&invisible);
    invisible.commit();
    client.sync().await;
    run.state.latch(connector_id);
    present(&output, 10, PF_VSYNC);
    client.sync().await;
    tassert_eq!(fb.result.get(), None);
    invisible.commit();
    client.sync().await;
    tassert_eq!(fb.result.get(), Some(TestPresentationResult::Discarded));

    Ok(())
}
