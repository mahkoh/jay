use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

const NONE: u32 = 0;
const CLIENT: u32 = 1;
const SERVER: u32 = 2;

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let manager = client.new_server_decoration_manager();
    client.sync().await;
    tassert_eq!(manager.default_modes.take(), vec![SERVER]);

    let surface1 = client.create_surface().await?;
    let deco1 = manager.create(&surface1);
    client.sync().await;
    tassert_eq!(deco1.take_modes(), vec![SERVER]);

    deco1.request_mode(CLIENT);
    client.sync().await;
    tassert_eq!(deco1.take_modes(), vec![SERVER]);

    deco1.request_mode(CLIENT);
    client.sync().await;
    tassert_eq!(deco1.take_modes(), vec![CLIENT]);

    deco1.request_mode(NONE);
    client.sync().await;
    tassert_eq!(deco1.take_modes(), vec![NONE]);

    deco1.request_mode(SERVER);
    client.sync().await;
    tassert_eq!(deco1.take_modes(), vec![SERVER]);

    let surface2 = client.create_surface().await?;
    let deco2 = manager.create(&surface2);
    deco2.request_mode(NONE);
    client.sync().await;
    tassert_eq!(deco2.take_modes(), vec![SERVER, SERVER]);

    deco1.release();
    client.sync().await;
    tassert!(client.objects.get_obj(deco1.id.into()).is_err());

    deco2.request_mode(CLIENT);
    client.sync().await;
    tassert_eq!(deco2.take_modes(), vec![CLIENT]);
    tassert!(client.objects.get_obj(deco2.id.into()).is_ok());

    Ok(())
}
