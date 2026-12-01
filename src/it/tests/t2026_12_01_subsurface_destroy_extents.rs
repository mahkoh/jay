use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::theme::Color;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let without_child = win.surface.server.extents.get();

    let ss = client.create_surface().await?;
    let vp = client.get_viewport(&ss);
    let sub = client.get_subsurface(ss.id, win.surface.id);
    sub.set_desync();
    sub.set_position(-20, -20);
    let buffer = client.create_single_pixel_buffer(Color::SOLID_BLACK);
    ss.attach(buffer.id);
    vp.set_destination(5, 5);
    ss.commit();
    win.surface.commit();
    client.sync().await;
    tassert_ne!(win.surface.server.extents.get(), without_child);

    vp.set_destination(8, 8);
    ss.commit();
    client.sync().await;

    sub.destroy();
    client.sync().await;
    tassert_eq!(win.surface.server.extents.get(), without_child);
    tassert!(run.state.clients.get(client.id).is_ok());

    Ok(())
}
