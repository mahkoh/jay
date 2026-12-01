use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use std::future::pending;
use std::rc::Rc;

testcase!();

/// Test that jay_compositor.quit stops the compositor.
async fn test(run: Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    client.sync().await;
    client.send_jay_compositor_quit();
    pending().await
}
