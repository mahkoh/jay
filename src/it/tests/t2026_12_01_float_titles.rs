use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::scale::Scale;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.tl.core.set_title("float title");
    win.map2().await?;
    win.set_floating(true);
    client.sync().await;

    let float = win.tl.float_parent()?;
    let has_texture = |scale: f64| {
        float
            .title_textures
            .borrow()
            .get(&Scale::from_f64(scale))
            .is_some()
    };
    tassert!(has_texture(1.0));
    tassert!(!has_texture(1.5));

    run.cfg.set_scale(&ds.output, 1.5)?;
    client.sync().await;
    tassert!(has_texture(1.5));

    let Some(ctx) = run.state.render_ctx.get() else {
        bail!("no render context");
    };
    run.state.set_render_ctx(None);
    client.sync().await;
    tassert!(float.title_textures.borrow().is_empty());

    win.tl.core.set_title("new float title");
    client.sync().await;
    tassert!(float.title_textures.borrow().is_empty());

    run.state.set_render_ctx(Some(ctx));
    client.sync().await;
    tassert!(has_texture(1.5));

    Ok(())
}
