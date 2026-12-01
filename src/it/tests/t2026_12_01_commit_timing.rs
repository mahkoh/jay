use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::theme::Color;
use std::rc::Rc;

testcase!();

const HOUR_NSEC: u64 = 3_600_000_000_000;

async fn test(run: Rc<TestRun>) -> TestResult {
    run.backend.install_default().await?;
    let client = run.create_client()?;

    let window = client.create_window().await?;
    window.map().await?;
    client.sync().await;

    let surface = &window.surface.surface;
    let Some(output) = run
        .state
        .root
        .outputs
        .get(&run.backend.default_connector.id)
    else {
        bail!("The default output does not exist");
    };

    let timer = client.get_commit_timer(surface);
    client.sync().await;

    let buffer1 = client.create_single_pixel_buffer(Color::from_srgb(255, 0, 0));
    surface.attach(buffer1.id);
    surface.commit();
    client.sync().await;
    buffer1.released.set(false);

    let buffer2 = client.create_single_pixel_buffer(Color::from_srgb(0, 255, 0));
    timer.set_timestamp(run.state.now_nsec());
    surface.attach(buffer2.id);
    surface.commit();
    client.sync().await;
    tassert!(buffer1.released.get());
    buffer2.released.set(false);

    let present = run.state.now_nsec() + HOUR_NSEC;
    let buffer3 = client.create_single_pixel_buffer(Color::from_srgb(0, 0, 255));
    buffer3.released.set(false);
    timer.set_timestamp(present);
    surface.attach(buffer3.id);
    surface.commit();
    let buffer4 = client.create_single_pixel_buffer(Color::from_srgb(255, 255, 0));
    surface.attach(buffer4.id);
    surface.commit();
    client.sync().await;
    tassert!(!buffer2.released.get());
    tassert!(!buffer3.released.get());

    output.before_latch(present - 1).await;
    client.sync().await;
    tassert!(!buffer2.released.get());
    tassert!(!buffer3.released.get());

    output.before_latch(present).await;
    client.sync().await;
    tassert!(buffer2.released.get());
    tassert!(buffer3.released.get());

    Ok(())
}
