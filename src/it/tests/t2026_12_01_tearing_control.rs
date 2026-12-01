use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_tearing_control::PRESENTATION_HINT_ASYNC;
use crate::it::test_ifs::test_tearing_control::PRESENTATION_HINT_VSYNC;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    ds.mouse.rel(1.0, 1.0);

    let client = run.create_client()?;
    let window = client.create_window().await?;
    window.map().await?;
    let surface = &window.surface.surface;
    let connector_tearing = || ds.connector.state.borrow().tearing;

    let tc = client.get_tearing_control(surface);
    tc.set_presentation_hint(PRESENTATION_HINT_ASYNC);
    client.sync().await;
    tassert!(!surface.server.tearing.get());

    surface.commit();
    client.sync().await;
    tassert!(surface.server.tearing.get());
    tassert!(!connector_tearing());

    run.cfg.set_fullscreen(ds.seat.id(), true)?;
    client.sync().await;
    tassert!(connector_tearing());

    tc.set_presentation_hint(PRESENTATION_HINT_VSYNC);
    surface.commit();
    client.sync().await;
    tassert!(!surface.server.tearing.get());
    tassert!(!connector_tearing());

    tc.set_presentation_hint(PRESENTATION_HINT_ASYNC);
    surface.commit();
    client.sync().await;
    tassert!(surface.server.tearing.get());
    tassert!(connector_tearing());

    tc.destroy();
    client.sync().await;
    tassert!(surface.server.tearing.get());

    surface.commit();
    client.sync().await;
    tassert!(!surface.server.tearing.get());
    tassert!(!connector_tearing());

    let tc = client.get_tearing_control(surface);
    tc.set_presentation_hint(PRESENTATION_HINT_ASYNC);
    surface.commit();
    client.sync().await;
    tassert!(surface.server.tearing.get());
    tassert!(connector_tearing());

    run.cfg.set_fullscreen(ds.seat.id(), false)?;
    client.sync().await;
    tassert!(surface.server.tearing.get());
    tassert!(!connector_tearing());

    Ok(())
}
