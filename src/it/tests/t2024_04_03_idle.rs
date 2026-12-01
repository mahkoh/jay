use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let default_seat = client.get_default_seat().await?;
    let enters = default_seat.kb.enter.expect()?;

    let window = client.create_window().await?;
    window.map().await?;

    let enter = enters.next().with_context(|| "initial focus")?;
    tassert_eq!(enter.surface, window.surface.id);

    Ok(())
}
