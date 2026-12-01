use crate::ifs::zwlr_layer_shell_v1::TOP;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestError;
use crate::it::test_ifs::test_layer_surface::ANCHOR_LEFT;
use crate::it::test_ifs::test_layer_surface::ANCHOR_RIGHT;
use crate::it::test_ifs::test_layer_surface::ANCHOR_TOP;
use crate::it::test_ifs::test_layer_surface::TestLayerShellExt;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::WlBufferId;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> Result<(), TestError> {
    let ds = run.create_default_setup().await?;
    let ons = &ds.output.node_state[LiveTL];
    let output_rect = ons.pos.get();
    tassert_eq!(ons.rects.non_exclusive.get(), output_rect);
    let workspace_rect = ons.rects.workspace.get();

    let client = run.create_client()?;
    let surface = client.create_surface_ext().await?;
    let ls = client.create_layer_surface(surface.id, TOP, "bar");
    ls.set_anchor(ANCHOR_TOP | ANCHOR_LEFT | ANCHOR_RIGHT);
    ls.set_size(0, 30);
    ls.set_exclusive_zone(30);
    surface.commit();
    client.sync().await;

    let Some(configure) = ls.configure.get() else {
        bail!("layer surface was not configured");
    };
    tassert_eq!(configure.width, output_rect.width() as u32);
    tassert_eq!(configure.height, 30);
    tassert!(ds.output.layers[TOP as usize].is_empty());

    ls.ack_configure(configure.serial);
    surface
        .map(configure.width as i32, configure.height as i32)
        .await?;

    let Some(server) = ds.output.layers[TOP as usize].iter_valid(LiveTL).next() else {
        bail!("layer surface was not mapped");
    };
    tassert_eq!(
        server.output_extents(),
        Rect::new_sized_saturating(0, 0, output_rect.width(), 30)
    );
    tassert_eq!(
        ons.rects.non_exclusive.get(),
        Rect::new_sized_saturating(
            output_rect.x1(),
            output_rect.y1() + 30,
            output_rect.width(),
            output_rect.height() - 30,
        )
    );
    let ws = ons.rects.workspace.get();
    tassert_eq!(ws.y1(), workspace_rect.y1() + 30);
    tassert_eq!(ws.height(), workspace_rect.height() - 30);

    surface.attach(WlBufferId::NONE);
    surface.commit();
    client.sync().await;

    tassert!(ds.output.layers[TOP as usize].is_empty());
    tassert_eq!(ons.rects.non_exclusive.get(), output_rect);
    tassert_eq!(ons.rects.workspace.get(), workspace_rect);
    tassert!(!ls.closed.get());

    Ok(())
}
