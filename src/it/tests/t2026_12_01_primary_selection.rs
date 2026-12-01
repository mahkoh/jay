use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use std::io::Read;
use std::io::Write;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let client1 = run.create_client()?;
    let seat1 = client1.get_default_seat().await?;
    let dev1 = client1.get_primary_selection_device(&seat1.seat);
    let entered1 = seat1.kb.enter.expect()?;
    let win1 = client1.create_window().await?;
    win1.map2().await?;
    let serial1 = entered1.next().with_context(|| "enter 1")?.serial;
    drop(entered1);

    let source1 = client1.create_primary_selection_source();
    source1.offer("text/plain");
    let sends1 = source1.sends.expect()?;
    dev1.set_selection(&source1, serial1);
    client1.sync().await;

    let client2 = run.create_client()?;
    let seat2 = client2.get_default_seat().await?;
    let dev2 = client2.get_primary_selection_device(&seat2.seat);
    let selection2 = dev2.selection.expect()?;
    let entered2 = seat2.kb.enter.expect()?;
    let win2 = client2.create_window().await?;
    win2.map2().await?;
    let serial2 = entered2.next().with_context(|| "enter 2")?.serial;
    client1.sync().await;

    let Some(sel) = selection2.next().with_context(|| "selection 1")? else {
        bail!("no selection (1)");
    };
    selection2.none()?;
    tassert!(sel.offers.borrow().contains("text/plain"));
    {
        let rfd = sel.receive("text/plain")?;
        client2.sync().await;
        client1.sync().await;
        let (mime, sfd) = sends1.next().with_context(|| "sends1")?;
        tassert_eq!(mime, "text/plain");
        sfd.borrow().write_all(b"abcd")?;
        drop(sfd);
        let mut buf = vec![];
        rfd.borrow().read_to_end(&mut buf)?;
        tassert_eq!(buf, b"abcd");
    }

    let source2 = client2.create_primary_selection_source();
    source2.offer("text/html");
    let sends2 = source2.sends.expect()?;
    tassert_eq!(source1.cancelled.get(), false);
    dev2.set_selection(&source2, serial2);
    client2.sync().await;
    client1.sync().await;
    tassert_eq!(source1.cancelled.get(), true);

    let Some(sel) = selection2.last().with_context(|| "selection 2")? else {
        bail!("no selection (2)");
    };
    drop(selection2);
    tassert!(sel.offers.borrow().contains("text/html"));
    tassert!(!sel.offers.borrow().contains("text/plain"));
    {
        let rfd = sel.receive("text/html")?;
        client2.sync().await;
        let (mime, sfd) = sends2.next().with_context(|| "sends2")?;
        tassert_eq!(mime, "text/html");
        sfd.borrow().write_all(b"xyz")?;
        drop(sfd);
        let mut buf = vec![];
        rfd.borrow().read_to_end(&mut buf)?;
        tassert_eq!(buf, b"xyz");
    }

    let selection2 = dev2.selection.expect()?;
    let source3 = client1.create_primary_selection_source();
    source3.offer("text/plain");
    dev1.set_selection(&source3, serial1);
    client1.sync().await;
    client2.sync().await;
    tassert_eq!(source2.cancelled.get(), false);
    selection2.none()?;

    Ok(())
}
