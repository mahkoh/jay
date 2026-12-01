use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_mem::TestMem;
use crate::it::testrun::TestRun;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client1 = run.create_client()?;
    let client2 = run.create_client()?;
    let output1: WlOutputId = client1.bind_global(ds.output.global.name, WlOutput, 1);
    let output2: WlOutputId = client2.bind_global(ds.output.global.name, WlOutput, 1);

    let gc = client1.get_gamma_control(output1);
    client1.sync().await;
    tassert!(gc.failed.get());
    tassert_eq!(gc.size.get(), None);
    gc.destroy();

    ds.connector.gamma_lut_size.set(Some(4));

    let gc1 = client1.get_gamma_control(output1);
    client1.sync().await;
    tassert!(!gc1.failed.get());
    tassert_eq!(gc1.size.get(), Some(4));

    let gc2 = client2.get_gamma_control(output2);
    client2.sync().await;
    tassert!(gc2.failed.get());
    tassert_eq!(gc2.size.get(), None);
    gc2.destroy();

    let lut: [u16; 12] = [0, 1, 2, 3, 10, 11, 12, 13, 20, 21, 22, 23];
    let bytes = uapi::as_bytes(&lut);
    let mem = TestMem::new(bytes.len())?;
    for (dst, src) in mem.iter().zip(bytes) {
        dst.set(*src);
    }
    gc1.set_gamma(&mem);
    client1.sync().await;
    tassert!(!gc1.failed.get());
    tassert_eq!(
        ds.connector
            .state
            .borrow()
            .gamma_lut
            .as_ref()
            .map(|l| l.gamma_lut.clone()),
        Some(vec![
            [0, 10, 20, 0],
            [1, 11, 21, 0],
            [2, 12, 22, 0],
            [3, 13, 23, 0],
        ])
    );

    gc1.destroy();
    client1.sync().await;
    tassert!(ds.connector.state.borrow().gamma_lut.is_none());

    let gc3 = client2.get_gamma_control(output2);
    client2.sync().await;
    tassert!(!gc3.failed.get());
    tassert_eq!(gc3.size.get(), Some(4));

    Ok(())
}
