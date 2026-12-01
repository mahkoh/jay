use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_icon_surface::TestIconSurfaceFactoryExt;
use crate::it::testrun::TestRun;
use crate::theme::Color;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::_private::WindowThemeKind;
use jay_config::theme::sized::TITLE_HEIGHT;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    win.set_floating(true);
    client.sync().await;
    let window = run.cfg.get_keyboard_window(ds.seat.id())?;

    let float = win.tl.float_parent()?;
    let ns = &float.node_state[LiveTL];
    let th = ns.theme.sizes.title_height.get();

    let factory = client.create_icon_surface_factory(win.tl.core.id);
    client.sync().await;
    tassert_eq!(factory.surfaces.borrow().len(), 1);
    let icon = factory.surfaces.borrow()[0].clone();
    let buffer = client.create_single_pixel_buffer(Color::from_srgb(255, 0, 0));
    client.send_wl_surface_attach(icon.wl_surface, buffer.id, 0, 0);
    client.send_wl_surface_commit(icon.wl_surface);
    client.sync().await;
    let icon_surface = client.client.lookup(icon.wl_surface)?;
    tassert!(ns.toplevel_icon.is_some());
    tassert_eq!(ns.offsets.title.get(), th);
    tassert!(icon_surface.node_visible(LiveTL));

    run.cfg.set_window_theme_size(
        window,
        WindowThemeKind::ParentTheme,
        TITLE_HEIGHT,
        Some(th + 7),
    )?;
    client.sync().await;
    let icon_size = ns.theme.sizes.title_icon_size.get();
    tassert!(icon_size > 0);
    tassert_eq!(icon.configure_size.get(), Some((icon_size, icon_size)));
    tassert_eq!(factory.surfaces.borrow().len(), 1);
    tassert_eq!(ns.offsets.title.get(), th + 7);

    run.cfg.show_workspace(ds.seat.id(), "2")?;
    client.sync().await;
    tassert!(!float.node_visible(LiveTL));
    tassert!(!icon_surface.node_visible(LiveTL));

    run.cfg.show_workspace(ds.seat.id(), "1")?;
    client.sync().await;
    tassert!(float.node_visible(LiveTL));
    tassert!(icon_surface.node_visible(LiveTL));

    client.send_jay_icon_surface_v1_destroy(icon.id);
    client.sync().await;
    tassert!(ns.toplevel_icon.is_none());
    tassert_eq!(ns.offsets.title.get(), 0);
    tassert_eq!(factory.surfaces.borrow().len(), 1);

    Ok(())
}
