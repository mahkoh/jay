use crate::format::ARGB8888;
use crate::globals::Singleton;
use crate::it::test_backend::TestrunSetupOptions;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_wl_drm::TestWlDrmPrimeBuffer;
use crate::it::test_ifs::test_wl_drm::WL_DRM_CAPABILITY_PRIME;
use crate::it::test_mem::TestMem;
use crate::it::testrun::TestRun;
use crate::udmabuf::Udmabuf;
use crate::utils::windows::WindowsExt;
use std::cell::Cell;
use std::ffi::CStr;
use std::rc::Rc;

testcase!();

const RENDER_NODE: &CStr = c"/dev/dri/renderD128";
const WIDTH: i32 = 64;
const HEIGHT: i32 = 64;
const STRIDE: i32 = WIDTH * 4;
const INVALID_FORMAT: u32 = u32::from_le_bytes(*b"XXXX");

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run
        .create_default_setup2(TestrunSetupOptions {
            render_node: Some(RENDER_NODE),
            supports_invalid_modifier: true,
            ..Default::default()
        })
        .await?;

    let client = run.create_client()?;
    let registry = client.new_registry();
    client.sync().await;
    let name = run.state.globals.singletons[Singleton::WlDrm].name;
    tassert!(registry.globals.get(&name.raw()).is_some());

    let drm = client.new_wl_drm();
    let device = drm.device.expect()?;
    let capabilities = drm.capabilities.expect()?;
    let authenticated = drm.authenticated.expect()?;
    client.sync().await;
    tassert_eq!(device.next()?.as_slice(), RENDER_NODE.to_bytes());
    device.none()?;
    tassert_eq!(capabilities.next()?, WL_DRM_CAPABILITY_PRIME);
    capabilities.none()?;
    authenticated.none()?;

    drm.authenticate(1);
    client.sync().await;
    authenticated.next()?;
    authenticated.none()?;

    let mem = TestMem::new((STRIDE * HEIGHT) as usize)?;
    fill(&mem);
    let udmabuf = Udmabuf::new()?;
    let fd = Rc::new(udmabuf.create_dmabuf_from_memfd(&mem.fd, 0, mem.len())?);

    let client = run.create_client()?;
    let drm = client.new_wl_drm();
    drm.create_buffer(1, WIDTH, HEIGHT, STRIDE as u32, ARGB8888.drm);
    expect_disconnected(&run, &client).await?;

    let client = run.create_client()?;
    let drm = client.new_wl_drm();
    drm.create_planar_buffer(1, WIDTH, HEIGHT, ARGB8888.drm);
    expect_disconnected(&run, &client).await?;

    let client = run.create_client()?;
    let drm = client.new_wl_drm();
    drm.create_prime_buffer(&TestWlDrmPrimeBuffer {
        fd: &fd,
        width: WIDTH,
        height: HEIGHT,
        format: INVALID_FORMAT,
        offset: 0,
        stride: STRIDE,
    });
    expect_disconnected(&run, &client).await?;

    Ok(())
}

fn fill(mem: &[Cell<u8>]) {
    for (i, [b, g, r, a]) in mem.array_chunks_ext::<4>().iter().enumerate() {
        let x = i as i32 % WIDTH;
        let y = i as i32 / WIDTH;
        b.set((x * 4) as u8);
        g.set((y * 4) as u8);
        r.set(0x80);
        a.set(0xff);
    }
}

async fn expect_disconnected(run: &TestRun, client: &TestClient) -> TestResult {
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_err());
    Ok(())
}
