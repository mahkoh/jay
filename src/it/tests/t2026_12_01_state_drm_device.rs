use crate::backend::BackendDrmDevice;
use crate::backend::BackendEvent;
use crate::compositor::TestBackendConfig;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use jay_config::video::DrmDevice;
use std::rc::Rc;
use std::time::Duration;

testcase!(TestBackendConfig { needs_drm: true });

async fn test(run: Rc<TestRun>) -> TestResult {
    let state = &run.state;
    let Some(dev) = run.backend.default_drm_dev.clone() else {
        bail!("no default drm device");
    };
    state
        .backend_events
        .push(BackendEvent::NewDrmDevice(dev.clone()));
    state.idle().await;
    tassert!(state.drm_devs.contains(&dev.id()));
    tassert!(state.render_ctx.is_none());

    state.backend_events.push(BackendEvent::DevicesEnumerated);
    state.idle().await;
    tassert!(state.render_ctx.is_none());
    tassert_eq!(dev.make_render_device_calls.get(), 2);

    run.backend.install_render_context(Default::default())?;
    tassert_eq!(state.render_ctx_drm_device.id(), Some(dev.id()));

    state.backend_events.push(BackendEvent::DevicesEnumerated);
    state.idle().await;
    tassert_eq!(dev.make_render_device_calls.get(), 2);

    let second = run.backend.create_drm_device(5678);
    state.idle().await;
    tassert!(state.drm_devs.contains(&second.id()));
    tassert_eq!(state.render_ctx_drm_device.id(), Some(dev.id()));

    let cdev = DrmDevice(second.id().raw() as _);
    run.cfg.make_render_device(cdev)?;
    tassert_eq!(second.make_render_device_calls.get(), 1);

    run.cfg.set_direct_scanout_enabled(Some(cdev), false)?;
    tassert_eq!(second.direct_scanout_set.get(), Some(false));
    let global = state.direct_scanout_enabled.get();
    run.cfg.set_direct_scanout_enabled(None, !global)?;
    tassert_eq!(state.direct_scanout_enabled.get(), !global);
    run.cfg.set_direct_scanout_enabled(None, global)?;

    run.cfg.set_flip_margin(cdev, Duration::from_micros(1500))?;
    tassert_eq!(second.flip_margin_set.get(), Some(1_500_000));

    run.cfg.set_plane_color_pipelines_enabled(cdev, true)?;
    tassert!(!second.supports_plane_color_pipelines());
    tassert_eq!(second.plane_color_pipelines_set.get(), Some(false));

    Ok(())
}
