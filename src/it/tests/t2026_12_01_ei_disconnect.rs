use crate::ei::ei_client::EiClient;
use crate::ei::ei_object::EiObjectId;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ei_client::EI_ALL_VERSIONS;
use crate::it::test_utils::test_ei_client::EI_CONTEXT_RECEIVER;
use crate::it::test_utils::test_ei_client::TestEiClient;
use crate::it::testrun::TestRun;
use crate::wire_ei;
use crate::wire_ei::EiCallbackId;
use crate::wire_ei::ei_connection;
use std::rc::Rc;
use std::rc::Weak;

testcase!();

async fn connected(run: &Rc<TestRun>) -> TestResult<TestEiClient> {
    let mut c = TestEiClient::connect(run, EI_CONTEXT_RECEIVER).await?;
    c.roundtrip().await?;
    c.clear();
    Ok(c)
}

async fn wait_dead(helper: &mut TestEiClient, server: &Weak<EiClient>) -> TestResult {
    for _ in 0..1000 {
        if server.strong_count() == 0 {
            return Ok(());
        }
        helper.roundtrip().await?;
        helper.clear();
    }
    bail!("The ei client was not destroyed")
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let mut helper = connected(&run).await?;

    {
        let mut c = connected(&run).await?;
        let id = c.connection.raw();
        let (lo, hi) = (id as u32, (id >> 32) as u32);
        let disconnect = ei_connection::DISCONNECT;
        c.send_raw(&[lo, hi, 16, disconnect, lo, hi, 16, disconnect, lo, hi, 8, 0])
            .await?;
        c.expect_closed().await?;
        tassert!(!c.server_alive());
    }

    {
        let mut c = connected(&run).await?;
        let callback: EiCallbackId = c.new_id(wire_ei::EiCallback);
        c.send(ei_connection::Sync {
            self_id: c.connection,
            callback,
            version: 1,
        });
        c.send(ei_connection::Disconnect {
            self_id: c.connection,
        });
        c.flush().await?;
        let Some(server) = c.server.clone() else {
            bail!("No server");
        };
        drop(c);
        wait_dead(&mut helper, &server).await?;
    }

    {
        let c = connected(&run).await?;
        let Some(server) = c.server.clone() else {
            bail!("No server");
        };
        drop(c);
        wait_dead(&mut helper, &server).await?;
    }

    slow_client(&run, &mut helper).await?;

    Ok(())
}

async fn slow_client(run: &Rc<TestRun>, helper: &mut TestEiClient) -> TestResult {
    let mut c = TestEiClient::new2(run, Some(4096))?;
    c.handshake(EI_CONTEXT_RECEIVER, EI_ALL_VERSIONS).await?;
    c.roundtrip().await?;
    c.clear();
    let Some(weak) = c.server.clone() else {
        bail!("No server");
    };
    let mut d = TestEiClient::connect(run, EI_CONTEXT_RECEIVER).await?;
    d.roundtrip().await?;
    d.clear();
    let Some(d_weak) = d.server.clone() else {
        bail!("No server");
    };
    let burst = |weak: &Weak<EiClient>| -> TestResult {
        let Some(server) = weak.upgrade() else {
            bail!("The ei client is already dead");
        };
        let Some(connection) = server.connection.get() else {
            bail!("The ei client has no connection");
        };
        for _ in 0..3000 {
            connection.send_invalid_object(EiObjectId::from_raw(1));
        }
        Ok(())
    };
    burst(&weak)?;
    burst(&d_weak)?;
    for _ in 0..10 {
        helper.roundtrip().await?;
    }
    helper.clear();
    tassert!(c.server_alive());
    tassert!(d.server_alive());
    d.roundtrip().await?;
    tassert_eq!(d.events.len(), 3000);
    d.clear();
    burst(&weak)?;
    wait_dead(helper, &weak).await?;
    let n = c.drain_until_closed().await?;
    tassert!(n > 0);
    tassert!(n < 6000);
    Ok(())
}
