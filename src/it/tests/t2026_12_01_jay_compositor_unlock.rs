use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

/// Test jay_compositor.unlock when the session is not locked, when it is locked by
/// an ext_session_lock_v1, and when the locker destroyed its lock without unlocking.
async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;
    let admin = run.create_client()?;
    let locker = run.create_client()?;
    let locked = || run.state.lock.locked[LiveTL].get();

    admin.send_jay_compositor_unlock();
    admin.sync().await;
    tassert!(!locked());
    tassert!(run.state.lock.lock.get().is_none());

    let lock = locker.lock_session();
    locker.sync().await;
    tassert!(lock.locked.get());
    tassert!(locked());
    tassert!(run.state.lock.lock.get().is_some());
    admin.send_jay_compositor_unlock();
    admin.sync().await;
    locker.sync().await;
    tassert!(!locked());
    tassert!(lock.finished.get());
    tassert!(run.state.lock.lock.get().is_none());
    lock.destroy();
    locker.sync().await;
    tassert!(!locked());

    let lock = locker.lock_session();
    locker.sync().await;
    tassert!(lock.locked.get());
    tassert!(locked());
    lock.destroy();
    locker.sync().await;
    tassert!(locked());
    tassert!(run.state.lock.lock.get().is_none());
    admin.send_jay_compositor_unlock();
    admin.sync().await;
    tassert!(!locked());
    tassert!(!lock.finished.get());

    tassert!(run.state.clients.get(admin.id).is_ok());
    tassert!(run.state.clients.get(locker.id).is_ok());

    Ok(())
}
