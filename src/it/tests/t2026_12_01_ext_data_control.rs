use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_ext_data_control_offer::TestExtDataControlOffer;
use crate::it::test_utils::test_expected_event::TestExpectedEvent;
use crate::it::testrun::TestRun;
use std::io::Read;
use std::io::Write;
use std::rc::Rc;
use uapi::OwnedFd;

testcase!();

fn latest<T>(events: &TestExpectedEvent<T>) -> TestResult<T> {
    let mut res = events.next()?;
    while let Ok(t) = events.next() {
        res = t;
    }
    Ok(res)
}

async fn transfer(
    receiver: &TestClient,
    sender: &TestClient,
    offer: &TestExtDataControlOffer,
    sends: &TestExpectedEvent<(String, Rc<OwnedFd>)>,
    mime_type: &str,
    data: &[u8],
) -> TestResult {
    let rfd = offer.receive(mime_type)?;
    receiver.sync().await;
    sender.sync().await;
    let (mime, sfd) = sends.next().with_context(|| "send")?;
    tassert_eq!(mime, mime_type);
    sfd.borrow().write_all(data)?;
    drop(sfd);
    let mut buf = vec![];
    rfd.borrow().read_to_end(&mut buf)?;
    tassert_eq!(buf, data);
    Ok(())
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let client1 = run.create_client()?;
    let seat1 = client1.get_default_seat().await?;
    let dev1 = client1.get_ext_data_control_device(&seat1.seat);
    let selection1 = dev1.selection.expect()?;

    let client2 = run.create_client()?;
    let seat2 = client2.get_default_seat().await?;
    let dev2 = client2.get_ext_data_control_device(&seat2.seat);
    let selection2 = dev2.selection.expect()?;
    let primary2 = dev2.primary_selection.expect()?;

    client1.sync().await;
    client2.sync().await;
    tassert!(selection1.next()?.is_none());
    tassert!(selection2.next()?.is_none());
    tassert!(primary2.next()?.is_none());
    selection2.none()?;
    primary2.none()?;

    let clip1 = client1.create_ext_data_control_source();
    clip1.offer("text/plain");
    let clip1_sends = clip1.sends.expect()?;
    dev1.set_selection(Some(&clip1));
    client1.sync().await;
    client2.sync().await;
    tassert!(selection1.next()?.is_some());
    selection1.none()?;
    let Some(sel) = selection2.next().with_context(|| "selection 1")? else {
        bail!("no selection (1)");
    };
    selection2.none()?;
    primary2.none()?;
    tassert!(sel.offers.borrow().contains("text/plain"));
    transfer(
        &client2,
        &client1,
        &sel,
        &clip1_sends,
        "text/plain",
        b"abcd",
    )
    .await?;

    let prim1 = client1.create_ext_data_control_source();
    prim1.offer("text/html");
    let prim1_sends = prim1.sends.expect()?;
    dev1.set_primary_selection(Some(&prim1));
    client1.sync().await;
    client2.sync().await;
    let Some(prim) = primary2.next().with_context(|| "primary selection 1")? else {
        bail!("no primary selection (1)");
    };
    primary2.none()?;
    selection2.none()?;
    tassert!(prim.offers.borrow().contains("text/html"));
    tassert_eq!(clip1.cancelled.get(), false);
    transfer(
        &client2,
        &client1,
        &prim,
        &prim1_sends,
        "text/html",
        b"efgh",
    )
    .await?;

    let clip2 = client2.create_ext_data_control_source();
    clip2.offer("image/png");
    let clip2_sends = clip2.sends.expect()?;
    dev2.set_selection(Some(&clip2));
    client2.sync().await;
    client1.sync().await;
    tassert_eq!(clip1.cancelled.get(), true);
    tassert_eq!(prim1.cancelled.get(), false);
    let Some(own) = latest(&selection2).with_context(|| "own selection 2")? else {
        bail!("no own selection (2)");
    };
    tassert!(own.offers.borrow().contains("image/png"));
    let Some(sel) = latest(&selection1).with_context(|| "selection 2")? else {
        bail!("no selection (2)");
    };
    tassert!(sel.offers.borrow().contains("image/png"));
    tassert!(!sel.offers.borrow().contains("text/plain"));
    transfer(&client1, &client2, &sel, &clip2_sends, "image/png", b"xyz").await?;

    dev1.set_selection(None);
    client1.sync().await;
    client2.sync().await;
    tassert_eq!(clip2.cancelled.get(), true);
    tassert!(latest(&selection1)?.is_none());
    tassert!(latest(&selection2)?.is_none());

    dev1.set_primary_selection(None);
    client1.sync().await;
    client2.sync().await;
    tassert_eq!(prim1.cancelled.get(), true);
    tassert!(latest(&primary2)?.is_none());

    Ok(())
}
