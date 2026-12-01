use crate::gfx_api::GfxApi;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_randr::TestJayRandr;
use crate::it::test_ifs::test_jay_randr::TestJayRandrEvent;
use crate::it::test_utils::test_randr::TestRandrDrmDeviceProps;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let x = run.add_randr_drm_device(TestRandrDrmDeviceProps {
        devnode: Some("/dev/dri/randr-x-card"),
        ..Default::default()
    });
    let y = run.add_randr_drm_device(TestRandrDrmDeviceProps {
        devnode: Some("/dev/dri/randr-y-card"),
        supports_plane_color_pipelines: true,
        ..Default::default()
    });
    let _no_devnode = run.add_randr_drm_device(Default::default());

    let client = run.create_client()?;
    let randr = client.get_randr();

    let errors = async |randr: &TestJayRandr| {
        client.sync().await;
        randr
            .take_events()
            .into_iter()
            .map(|e| match e {
                TestJayRandrEvent::Error { msg } => Ok(msg),
                e => bail!("Unexpected event {:?}", e),
            })
            .collect::<TestResult<Vec<_>>>()
    };

    randr.set_api("x-card", "OpenGl");
    tassert_eq!(errors(&randr).await?, Vec::<String>::new());
    tassert_eq!(x.gfx_api.get(), GfxApi::OpenGl);
    tassert_eq!(y.gfx_api.get(), GfxApi::Vulkan);

    randr.set_api("x-card", "metal");
    tassert_eq!(errors(&randr).await?, ["Unknown API `metal`"]);
    tassert_eq!(x.gfx_api.get(), GfxApi::OpenGl);

    randr.set_api("card", "vulkan");
    tassert_eq!(
        errors(&randr).await?,
        ["The device suffix `card` is ambiguous"],
    );
    tassert_eq!(x.gfx_api.get(), GfxApi::OpenGl);
    tassert_eq!(y.gfx_api.get(), GfxApi::Vulkan);

    randr.set_api("z-card", "vulkan");
    tassert_eq!(errors(&randr).await?, ["Found no device matching `z-card`"],);

    randr.make_render_device("y-card");
    tassert_eq!(errors(&randr).await?, Vec::<String>::new());
    tassert_eq!(x.render_device_requests.get(), 0);
    tassert_eq!(y.render_device_requests.get(), 1);

    randr.make_render_device("z-card");
    tassert_eq!(errors(&randr).await?, ["Found no device matching `z-card`"],);
    tassert_eq!(y.render_device_requests.get(), 1);

    randr.set_direct_scanout("y-card", false);
    tassert_eq!(errors(&randr).await?, Vec::<String>::new());
    tassert_eq!(x.direct_scanout.get(), None);
    tassert_eq!(y.direct_scanout.get(), Some(false));

    randr.set_direct_scanout("z-card", true);
    tassert_eq!(errors(&randr).await?, ["Found no device matching `z-card`"],);
    tassert_eq!(y.direct_scanout.get(), Some(false));

    randr.set_flip_margin("x-card", 2_000_000);
    tassert_eq!(errors(&randr).await?, Vec::<String>::new());
    tassert_eq!(x.flip_margin.get(), Some(2_000_000));
    tassert_eq!(y.flip_margin.get(), None);

    randr.set_flip_margin("z-card", 1);
    tassert_eq!(errors(&randr).await?, ["Found no device matching `z-card`"],);
    tassert_eq!(x.flip_margin.get(), Some(2_000_000));

    randr.set_plane_color_pipelines("x-card", true);
    randr.set_plane_color_pipelines("y-card", true);
    tassert_eq!(errors(&randr).await?, Vec::<String>::new());
    tassert_eq!(x.use_plane_color_pipelines.get(), Some(false));
    tassert_eq!(y.use_plane_color_pipelines.get(), Some(true));

    randr.set_plane_color_pipelines("z-card", false);
    tassert_eq!(errors(&randr).await?, ["Found no device matching `z-card`"],);
    tassert_eq!(y.use_plane_color_pipelines.get(), Some(true));

    randr.get();
    client.sync().await;
    let events = randr.take_events();
    tassert!(events.contains(&TestJayRandrEvent::DrmDevice {
        id: x.id.raw() as u64,
        syspath: "".to_string(),
        vendor: 0,
        vendor_name: "".to_string(),
        model: 0,
        model_name: "".to_string(),
        devnode: "/dev/dri/randr-x-card".to_string(),
        gfx_api: "OpenGl".to_string(),
        render_device: false,
    }));

    randr.destroy();
    client.sync().await;
    tassert!(client.objects.get_obj(randr.id.into()).is_err());
    tassert!(run.state.clients.get(client.id).is_ok());

    Ok(())
}
