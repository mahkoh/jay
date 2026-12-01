use crate::ifs::wl_surface::xdg_surface::xdg_toplevel::Decoration;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_xdg_toplevel_decoration::CLIENT_SIDE;
use crate::it::test_ifs::test_xdg_toplevel_decoration::SERVER_SIDE;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let win = client.create_window_no_commit().await?;
    let deco = client.get_toplevel_decoration(&win.tl);
    client.sync().await;
    tassert_eq!(deco.modes.take(), vec![SERVER_SIDE]);

    deco.set_mode(CLIENT_SIDE);
    client.sync().await;
    tassert_eq!(deco.modes.take(), vec![SERVER_SIDE]);

    deco.set_mode(SERVER_SIDE);
    client.sync().await;
    tassert_eq!(deco.modes.take(), vec![SERVER_SIDE]);

    deco.unset_mode();
    client.sync().await;
    tassert_eq!(deco.modes.take(), vec![SERVER_SIDE]);

    tassert_eq!(win.tl.server.decoration.get(), Decoration::Server);

    win.surface.surface.commit();
    client.sync().await;
    win.map2().await?;
    win.xdg.last_serial.take();

    deco.set_mode(CLIENT_SIDE);
    client.sync().await;
    tassert_eq!(deco.modes.take(), vec![SERVER_SIDE]);
    tassert!(win.xdg.last_serial.get().is_some());
    tassert_eq!(win.tl.server.decoration.get(), Decoration::Server);

    client.destroy_decoration_manager();
    client.sync().await;

    deco.unset_mode();
    client.sync().await;
    tassert_eq!(deco.modes.take(), vec![SERVER_SIDE]);

    deco.destroy();
    client.sync().await;

    Ok(())
}
