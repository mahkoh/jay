use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    win.set_floating(true);
    client.sync().await;

    let float = win.tl.float_parent()?;
    let theme = &float.node_state[LiveTL].theme;
    let bw = theme.sizes.border_width.get();
    let th = theme.sizes.title_height.get();
    tassert!(bw + th < 50);
    let opos = ds.output.node_state[LiveTL].pos.get();

    float.set_position(Rect::new_sized(opos.x1() + 100, -10_000, 300, 400).unwrap());
    client.sync().await;
    float.ensure_on_output(&ds.output);
    client.sync().await;
    tassert_eq!(
        float.node_state[LiveTL].position.get(),
        Rect::new_sized(opos.x1() + 100, opos.y1(), 300, 400).unwrap(),
    );

    Ok(())
}
