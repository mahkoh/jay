use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::wire::JayToplevelId;
use crate::wire::WlSeatId;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;
    client.sync().await;
    tassert!(run.state.seat_queue.is_empty());

    let select_toplevel = client.select_toplevel(WlSeatId::NONE);
    client.sync().await;
    tassert_eq!(select_toplevel.done.get(), Some(JayToplevelId::NONE));
    tassert!(run.state.clients.get(client.id).is_ok());

    Ok(())
}
