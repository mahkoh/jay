use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ei_client::EI_ALL_VERSIONS;
use crate::it::test_utils::test_ei_client::EI_CONTEXT_RECEIVER;
use crate::it::test_utils::test_ei_client::EI_CONTEXT_SENDER;
use crate::it::test_utils::test_ei_client::EI_HANDSHAKE;
use crate::it::test_utils::test_ei_client::TestEiClient;
use crate::it::testrun::TestRun;
use crate::wire_ei::EiCallbackId;
use crate::wire_ei::ei_connection;
use crate::wire_ei::ei_handshake;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    handshake_errors(&run).await?;
    handshake_versions(&run).await?;
    connection_errors(&run).await?;
    Ok(())
}

async fn rejected(run: &Rc<TestRun>, f: impl FnOnce(&mut TestEiClient)) -> TestResult {
    let mut c = TestEiClient::new(run)?;
    c.begin_handshake().await?;
    f(&mut c);
    c.flush().await?;
    c.expect_closed().await?;
    tassert!(!c.server_alive());
    Ok(())
}

async fn rejected_raw(run: &Rc<TestRun>, words: &[u32]) -> TestResult {
    let mut c = TestEiClient::new(run)?;
    c.begin_handshake().await?;
    c.send_raw(words).await?;
    c.expect_closed().await?;
    tassert!(!c.server_alive());
    Ok(())
}

fn context(c: &mut TestEiClient, context_type: u32) {
    c.send(ei_handshake::ContextType {
        self_id: EI_HANDSHAKE,
        context_type,
    });
}

fn name(c: &mut TestEiClient) {
    c.send(ei_handshake::Name {
        self_id: EI_HANDSHAKE,
        name: "ei-test",
    });
}

fn version(c: &mut TestEiClient, name: &str, version: u32) {
    c.send(ei_handshake::ClientInterfaceVersion {
        self_id: EI_HANDSHAKE,
        name,
        version,
    });
}

fn finish(c: &mut TestEiClient) {
    c.send(ei_handshake::Finish {
        self_id: EI_HANDSHAKE,
    });
}

async fn handshake_errors(run: &Rc<TestRun>) -> TestResult {
    rejected(run, |c| {
        c.send(ei_handshake::ClientHandshakeVersion {
            self_id: EI_HANDSHAKE,
            version: 2,
        });
    })
    .await?;
    rejected(run, |c| context(c, 3)).await?;
    rejected(run, |c| {
        context(c, EI_CONTEXT_RECEIVER);
        context(c, EI_CONTEXT_SENDER);
    })
    .await?;
    rejected(run, |c| {
        name(c);
        name(c);
    })
    .await?;
    rejected(run, |c| {
        name(c);
        finish(c);
    })
    .await?;
    rejected(run, |c| {
        context(c, EI_CONTEXT_RECEIVER);
        finish(c);
    })
    .await?;
    rejected(run, |c| {
        context(c, EI_CONTEXT_RECEIVER);
        name(c);
        version(c, "ei_callback", 1);
        finish(c);
    })
    .await?;
    rejected(run, |c| {
        context(c, EI_CONTEXT_RECEIVER);
        name(c);
        version(c, "ei_connection", 1);
        finish(c);
    })
    .await?;
    rejected_raw(run, &[5, 0, 16, 0]).await?;
    rejected_raw(run, &[0, 0, 16, 99]).await?;
    rejected_raw(
        run,
        &[0, 0, 24, ei_handshake::CLIENT_HANDSHAKE_VERSION, 1, 2],
    )
    .await?;
    rejected_raw(run, &[0, 0, 8, 0]).await?;
    Ok(())
}

async fn handshake_versions(run: &Rc<TestRun>) -> TestResult {
    {
        let mut c = TestEiClient::new(run)?;
        let mut versions = EI_ALL_VERSIONS.to_vec();
        versions.retain(|v| v.0 != "ei_device");
        versions.push(("ei_device", 5));
        versions.push(("ei_unknown", 3));
        c.handshake(EI_CONTEXT_SENDER, &versions).await?;
        let mut actual = c.interface_versions.clone();
        actual.sort();
        let mut expected: Vec<_> = EI_ALL_VERSIONS
            .iter()
            .map(|(n, v)| (n.to_string(), *v))
            .collect();
        expected.sort();
        tassert_eq!(actual, expected);
        let Some(server) = c.server.as_ref().and_then(|s| s.upgrade()) else {
            bail!("The ei client is dead");
        };
        tassert!(server.versions.ei_device() == 2);
        tassert!(server.versions.ei_device() > 1);
        tassert!(server.versions.ei_handshake() == 1);
        tassert!(server.versions.ei_pingpong() < 2);
        drop(server);
        c.roundtrip().await?;
        let seat = c.expect_seat()?;
        c.none()?;
        tassert_eq!(seat.version, 1);
        tassert_eq!(seat.name, "default");
        let caps: Vec<_> = seat.capabilities.iter().map(|(n, m)| (&**n, *m)).collect();
        tassert_eq!(
            caps,
            [
                ("ei_pointer", 1),
                ("ei_pointer_absolute", 2),
                ("ei_scroll", 4),
                ("ei_button", 8),
                ("ei_keyboard", 16),
                ("ei_touchscreen", 32),
            ]
        );
    }
    {
        let mut c = TestEiClient::new(run)?;
        c.handshake(
            EI_CONTEXT_RECEIVER,
            &[("ei_connection", 1), ("ei_callback", 1)],
        )
        .await?;
        let mut actual = c.interface_versions.clone();
        actual.sort();
        tassert_eq!(
            actual,
            [
                ("ei_callback".to_string(), 1),
                ("ei_connection".to_string(), 1),
            ]
        );
        c.roundtrip().await?;
        c.none()?;
    }
    {
        let mut c = TestEiClient::new(run)?;
        c.handshake(
            EI_CONTEXT_RECEIVER,
            &[
                ("ei_connection", 1),
                ("ei_callback", 1),
                ("ei_seat", 1),
                ("ei_button", 1),
                ("ei_keyboard", 1),
            ],
        )
        .await?;
        c.roundtrip().await?;
        let seat = c.expect_seat()?;
        c.none()?;
        let caps: Vec<_> = seat.capabilities.iter().map(|(n, m)| (&**n, *m)).collect();
        tassert_eq!(caps, [("ei_button", 8), ("ei_keyboard", 16)]);
    }
    Ok(())
}

async fn connected(run: &Rc<TestRun>) -> TestResult<TestEiClient> {
    let mut c = TestEiClient::connect(run, EI_CONTEXT_RECEIVER).await?;
    c.roundtrip().await?;
    c.clear();
    Ok(c)
}

fn split(id: u64) -> [u32; 2] {
    [id as u32, (id >> 32) as u32]
}

async fn disconnected_raw(run: &Rc<TestRun>, words: &[u32], msg: &str) -> TestResult {
    let mut c = connected(run).await?;
    let [lo, hi] = split(c.connection.raw());
    let mut buf = vec![lo, hi];
    buf.extend_from_slice(words);
    c.send_raw(&buf).await?;
    let explanation = c.expect_disconnected().await?;
    if !explanation.contains(msg) {
        bail!("`{}` does not contain `{}`", explanation, msg);
    }
    Ok(())
}

async fn disconnected_sync(
    run: &Rc<TestRun>,
    callback: Option<EiCallbackId>,
    version: u32,
    msg: &str,
) -> TestResult {
    let mut c = connected(run).await?;
    let callback = match callback {
        Some(cb) => cb,
        None => c.new_id(crate::wire_ei::EiCallback),
    };
    c.send(ei_connection::Sync {
        self_id: c.connection,
        callback,
        version,
    });
    c.flush().await?;
    let explanation = c.expect_disconnected().await?;
    if !explanation.contains(msg) {
        bail!("`{}` does not contain `{}`", explanation, msg);
    }
    Ok(())
}

async fn connection_errors(run: &Rc<TestRun>) -> TestResult {
    {
        let mut c = connected(run).await?;
        c.send_raw(&[1234, 0, 16, 0]).await?;
        c.roundtrip().await?;
        let (id, ev) = c.next_ev::<ei_connection::InvalidObject>(ei_connection::INVALID_OBJECT)?;
        tassert_eq!(id, c.connection.into());
        tassert_eq!(ev.invalid_id.raw(), 1234);
        c.none()?;
        tassert!(c.server_alive());
    }
    disconnected_sync(run, None, 2, "The callback version is too large: 2").await?;
    disconnected_sync(
        run,
        Some(EiCallbackId::from_raw(0)),
        1,
        "The client object id is out of bounds",
    )
    .await?;
    disconnected_sync(
        run,
        Some(EiCallbackId::from_raw(0xff00_0000_0000_0000)),
        1,
        "The client object id is out of bounds",
    )
    .await?;
    disconnected_raw(run, &[8, 0], "The message size is < 16").await?;
    disconnected_raw(run, &[0x10010, 0], "The message size is > 2^16").await?;
    disconnected_raw(
        run,
        &[18, 0],
        "The size of the message is not a multiple of 4",
    )
    .await?;
    disconnected_raw(
        run,
        &[16, 9],
        "Client tried to invoke a non-existent method",
    )
    .await?;
    disconnected_raw(
        run,
        &[16, ei_connection::SYNC],
        "The message ended unexpectedly",
    )
    .await?;
    Ok(())
}
