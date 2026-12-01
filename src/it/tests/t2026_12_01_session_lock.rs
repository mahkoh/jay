use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let enters = seat.kb.enter.expect()?;
    let leaves = seat.kb.leave.expect()?;

    let win = client.create_window().await?;
    win.map().await?;
    tassert_eq!(
        enters.next().with_context(|| "initial focus")?.surface,
        win.surface.id
    );

    let locker = run.create_client()?;
    let locker_seat = locker.get_default_seat().await?;
    let locker_enters = locker_seat.kb.enter.expect()?;
    let output: WlOutputId = locker.bind_global(ds.output.global.name, WlOutput, 4);

    let lock = locker.lock_session();
    locker.sync().await;
    tassert!(lock.locked.get());
    tassert!(!lock.finished.get());
    tassert!(run.state.lock.locked[LiveTL].get());

    let surface = locker.create_surface_ext().await?;
    let ls = lock.get_lock_surface(&surface, output);
    let configures = ls.configure.expect()?;
    locker.sync().await;

    client.sync().await;
    tassert_eq!(
        leaves.next().with_context(|| "lock focus leave")?.surface,
        win.surface.id
    );
    tassert!(!win.surface.server.node_visible(LiveTL));

    let configure = configures
        .last()
        .with_context(|| "lock surface configure")?;
    let output_rect = ds.output.node_state[LiveTL].pos.get();
    tassert_eq!(configure.width as i32, output_rect.width());
    tassert_eq!(configure.height as i32, output_rect.height());
    ls.ack_configure(configure.serial);
    surface
        .map(output_rect.width(), output_rect.height())
        .await?;
    tassert!(surface.server.node_visible(LiveTL));
    tassert_eq!(surface.server.node_absolute_position(LiveTL), output_rect);

    ds.mouse.rel(1.0, 1.0);
    run.state.eng.yield_now().await;
    locker.sync().await;
    tassert_eq!(
        locker_enters
            .next()
            .with_context(|| "lock surface focus enter")?
            .surface,
        surface.id
    );

    let other = run.create_client()?;
    let other_lock = other.lock_session();
    other.sync().await;
    tassert!(other_lock.finished.get());
    tassert!(!other_lock.locked.get());
    other_lock.destroy();
    other.sync().await;
    tassert!(run.state.lock.locked[LiveTL].get());

    lock.unlock_and_destroy();
    locker.sync().await;
    tassert!(!run.state.lock.locked[LiveTL].get());
    tassert!(!surface.server.node_visible(LiveTL));
    tassert!(win.surface.server.node_visible(LiveTL));

    let relock = other.lock_session();
    other.sync().await;
    tassert!(relock.locked.get());
    tassert!(!relock.finished.get());
    tassert!(run.state.lock.locked[LiveTL].get());
    relock.unlock_and_destroy();
    other.sync().await;
    tassert!(!run.state.lock.locked[LiveTL].get());

    Ok(())
}
