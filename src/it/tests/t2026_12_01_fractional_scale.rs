use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;

    let win = client.create_window().await?;
    win.map2().await?;

    let fs = client.get_fractional_scale(&win.surface.surface);
    let scale = fs.preferred_scale.expect()?;

    client.sync().await;
    tassert_eq!(scale.next()?, 120);
    scale.none()?;

    run.cfg.set_scale(&ds.output, 1.5)?;

    client.sync().await;
    tassert_eq!(scale.next()?, 180);
    scale.none()?;

    run.cfg.set_scale(&ds.output, 1.25)?;

    client.sync().await;
    tassert_eq!(scale.next()?, 150);
    scale.none()?;

    fs.destroy();
    client.sync().await;

    run.cfg.set_scale(&ds.output, 2.0)?;

    client.sync().await;
    scale.none()?;

    Ok(())
}
