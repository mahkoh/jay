use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_icon_surface::TestIconSurfaceFactoryExt;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::theme::Color;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::theme::sized::TITLE_HEIGHT;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    client.sync().await;

    let container = w2.tl.container_parent()?;
    let th = container.node_state[LiveTL].theme.sizes.title_height.get();
    tassert!(th > 2);

    let factory = client.create_icon_surface_factory(w2.tl.core.id);
    client.sync().await;
    tassert_eq!(factory.surfaces.borrow().len(), 1);
    let icon = factory.surfaces.borrow()[0].clone();
    let buffer = client.create_single_pixel_buffer(Color::from_srgb(255, 0, 0));
    client.send_wl_surface_attach(icon.wl_surface, buffer.id, 0, 0);
    client.send_wl_surface_commit(icon.wl_surface);
    client.sync().await;
    tassert_eq!(icon.configure_size.get(), Some((th - 2, th - 2)));
    tassert_eq!(container.child_title_offsets(&*w2.tl.server)?, (0, 0, th));

    let new_th = th + 6;
    run.cfg.set_size(TITLE_HEIGHT, new_th)?;
    client.sync().await;
    tassert_eq!(
        container.node_state[LiveTL].theme.sizes.title_height.get(),
        new_th
    );
    tassert_eq!(icon.configure_size.get(), Some((new_th - 2, new_th - 2)));
    tassert_eq!(factory.surfaces.borrow().len(), 1);
    tassert_eq!(
        container.child_title_offsets(&*w2.tl.server)?,
        (0, 0, new_th)
    );

    client.send_jay_icon_surface_v1_destroy(icon.id);
    client.sync().await;
    tassert_eq!(container.child_title_offsets(&*w2.tl.server)?, (0, 0, 0));
    tassert_eq!(container.child_title_offsets(&*w1.tl.server)?, (0, 0, 0));

    Ok(())
}
