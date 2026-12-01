use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let tablet_seat = client.get_tablet_seat(&seat.seat);
    client.sync().await;

    let tablet = run.backend.create_tablet("tablet");
    run.state.idle().await;
    let pad = run.backend.create_tablet_pad("pad", tablet.init.group);
    client.sync().await;

    tassert_eq!(tablet_seat.pads.borrow().len(), 1);
    let client_pad = tablet_seat.pads.borrow()[0].clone();
    let g0 = client_pad.group(0);
    let g1 = client_pad.group(1);

    let win = client.create_window().await?;
    let enter = client_pad.enter.expect()?;
    win.map2().await?;
    client.sync().await;
    tassert_eq!(enter.next()?.surface, win.surface.id);

    let ms0 = g0.mode_switch.expect()?;
    let ms1 = g1.mode_switch.expect()?;
    pad.mode_switch(0, 2);
    client.sync().await;
    tassert_eq!(ms0.next()?.mode, 2);
    ms0.none()?;
    ms1.none()?;

    Ok(())
}
