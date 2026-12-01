use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::test_utils::test_placeholder_node_ext::TestPlaceholderNodeExt;
use crate::it::testrun::TestRun;
use crate::scale::Scale;
use crate::tree::ToplevelNode;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let ws2 = ds.output.create_normal_workspace("2");

    let client = run.create_client()?;
    let win1 = client.create_window().await?;
    win1.map2().await?;
    let win2 = client.create_window().await?;
    win2.map2().await?;
    client.sync().await;
    let container = win1.tl.container_parent()?;

    win2.tl
        .server
        .clone()
        .tl_set_fullscreen(true, Some(ws2.clone()));
    client.sync().await;
    let placeholder = container.placeholder()?;
    tassert_eq!(placeholder.texture_scales(), vec![Scale::from_int(1)]);
    tassert!(placeholder.has_texture(Scale::from_int(1)));

    run.cfg.set_scale(&ds.output, 2.0)?;
    client.sync().await;
    tassert_eq!(
        placeholder.texture_scales(),
        vec![Scale::from_int(1), Scale::from_int(2)],
    );
    tassert!(placeholder.has_texture(Scale::from_int(1)));
    tassert!(placeholder.has_texture(Scale::from_int(2)));

    let ctx = run.state.render_ctx.get();
    tassert!(ctx.is_some());
    run.state.set_render_ctx(None);
    client.sync().await;
    tassert!(placeholder.texture_scales().is_empty());

    run.state.set_render_ctx(ctx);
    client.sync().await;
    tassert_eq!(
        placeholder.texture_scales(),
        vec![Scale::from_int(1), Scale::from_int(2)],
    );
    tassert!(placeholder.has_texture(Scale::from_int(1)));
    tassert!(placeholder.has_texture(Scale::from_int(2)));

    Ok(())
}
