use crate::backend::BackendColorSpace;
use crate::backend::BackendEotfs;
use crate::format::XRGB8888;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_randr::TestJayRandr;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let persistent = &ds.output.global.persistent;
    let vrr_mode = persistent.vrr_mode.get();
    let tearing_mode = persistent.tearing_mode.get();

    let expect_disconnected = async |f: &dyn Fn(&TestJayRandr)| -> TestResult {
        let client = run.create_client()?;
        let randr = client.get_randr();
        client.sync().await;
        tassert!(run.state.clients.get(client.id).is_ok());
        f(&randr);
        client.sync().await;
        tassert!(run.state.clients.get(client.id).is_err());
        Ok(())
    };

    expect_disconnected(&|r| r.set_vrr_mode("VGA-1", 5)).await?;
    tassert_eq!(persistent.vrr_mode.get(), vrr_mode);

    expect_disconnected(&|r| r.set_vrr_mode("HDMI-A-9", 5)).await?;

    expect_disconnected(&|r| r.set_tearing_mode("VGA-1", 5)).await?;
    tassert_eq!(persistent.tearing_mode.get(), tearing_mode);

    expect_disconnected(&|r| r.set_fb_format("VGA-1", "rgb999")).await?;
    tassert_eq!(ds.connector.state.borrow().format, XRGB8888);

    expect_disconnected(&|r| r.set_colors("VGA-1", "p3", "pq")).await?;
    expect_disconnected(&|r| r.set_colors("VGA-1", "bt2020", "hlg")).await?;
    tassert_eq!(
        ds.connector.state.borrow().color_space,
        BackendColorSpace::Default
    );
    tassert_eq!(ds.connector.state.borrow().eotf, BackendEotfs::Default);

    Ok(())
}
