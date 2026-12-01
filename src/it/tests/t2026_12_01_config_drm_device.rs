use crate::backend::BackendDrmDevice;
use crate::compositor::TestBackendConfig;
use crate::gfx_api::GfxApi;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use jay_config::_private::ipc::ClientMessage;
use jay_config::video::Connector;
use jay_config::video::DrmDevice;
use jay_config::video::JcGfxApi;
use std::rc::Rc;
use std::time::Duration;

testcase!(TestBackendConfig { needs_drm: true });

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let cfg = &run.cfg;
    let Some(drm_dev) = run.backend.default_drm_dev.clone() else {
        bail!("no default drm device");
    };
    let Some(data) = run.state.drm_devs.get(&drm_dev.id()) else {
        bail!("no drm device data");
    };
    let dev = DrmDevice(drm_dev.id().raw() as _);
    let missing = DrmDevice(9999);
    let connector = Connector(ds.connector.id.raw() as _);

    let devices = tresponse!(
        cfg.reply(ClientMessage::GetDrmDevices)?,
        GetDrmDevices { devices }
    );
    tassert_eq!(devices, vec![dev]);

    let syspath = tresponse!(
        cfg.reply(ClientMessage::GetDrmDeviceSyspath { device: dev })?,
        GetDrmDeviceSyspath { syspath }
    );
    tassert_eq!(syspath, data.syspath.clone().unwrap_or_default());
    let devnode = tresponse!(
        cfg.reply(ClientMessage::GetDrmDeviceDevnode { device: dev })?,
        GetDrmDeviceDevnode { devnode }
    );
    tassert_eq!(devnode, data.devnode.clone().unwrap_or_default());
    let vendor = tresponse!(
        cfg.reply(ClientMessage::GetDrmDeviceVendor { device: dev })?,
        GetDrmDeviceVendor { vendor }
    );
    tassert_eq!(vendor, data.vendor.clone().unwrap_or_default());
    let model = tresponse!(
        cfg.reply(ClientMessage::GetDrmDeviceModel { device: dev })?,
        GetDrmDeviceModel { model }
    );
    tassert_eq!(model, data.model.clone().unwrap_or_default());
    let pci_id = tresponse!(
        cfg.reply(ClientMessage::GetDrmDevicePciId { device: dev })?,
        GetDrmDevicePciId { pci_id }
    );
    tassert_eq!(pci_id, data.pci_id.unwrap_or_default());

    let connectors = tresponse!(
        cfg.reply(ClientMessage::GetDeviceConnectors { device: dev })?,
        GetConnectors { connectors }
    );
    tassert_eq!(connectors, vec![connector]);
    let connectors = tresponse!(
        cfg.reply(ClientMessage::GetConnectors {
            device: Some(dev),
            connected_only: true,
        })?,
        GetConnectors { connectors }
    );
    tassert_eq!(connectors, vec![connector]);

    cfg.send_msg(ClientMessage::MakeRenderDevice { device: dev })?;

    cfg.send_msg(ClientMessage::SetGfxApi {
        device: Some(dev),
        api: JcGfxApi::OpenGl,
    })?;
    cfg.send_msg(ClientMessage::SetGfxApi {
        device: None,
        api: JcGfxApi::OpenGl,
    })?;
    tassert_eq!(run.state.default_gfx_api.get(), GfxApi::OpenGl);
    cfg.send_msg(ClientMessage::SetGfxApi {
        device: None,
        api: JcGfxApi::Vulkan,
    })?;
    tassert_eq!(run.state.default_gfx_api.get(), GfxApi::Vulkan);

    cfg.send_msg(ClientMessage::SetFlipMargin {
        device: dev,
        margin: Duration::from_millis(2),
    })?;
    cfg.send_msg(ClientMessage::SetFlipMargin {
        device: dev,
        margin: Duration::MAX,
    })?;

    cfg.send_msg(ClientMessage::SetDirectScanoutEnabled {
        device: Some(dev),
        enabled: false,
    })?;
    cfg.send_msg(ClientMessage::SetDirectScanoutEnabled {
        device: None,
        enabled: false,
    })?;
    tassert!(!run.state.direct_scanout_enabled.get());
    cfg.send_msg(ClientMessage::SetDirectScanoutEnabled {
        device: None,
        enabled: true,
    })?;
    tassert!(run.state.direct_scanout_enabled.get());

    cfg.send_msg(ClientMessage::SetPlaneColorPipelinesEnabled {
        device: dev,
        enabled: true,
    })?;
    let enabled = tresponse!(
        cfg.reply(ClientMessage::GetPlaneColorPipelinesEnabled { device: dev })?,
        GetPlaneColorPipelinesEnabled { enabled }
    );
    tassert_eq!(enabled, data.dev.use_plane_color_pipelines());

    cfg.send_msg(ClientMessage::GetDrmDeviceSyspath { device: missing })?;
    cfg.send_msg(ClientMessage::GetDrmDeviceDevnode { device: missing })?;
    cfg.send_msg(ClientMessage::GetDrmDeviceVendor { device: missing })?;
    cfg.send_msg(ClientMessage::GetDrmDeviceModel { device: missing })?;
    cfg.send_msg(ClientMessage::GetDrmDevicePciId { device: missing })?;
    cfg.send_msg(ClientMessage::GetDeviceConnectors { device: missing })?;
    cfg.send_msg(ClientMessage::MakeRenderDevice { device: missing })?;
    cfg.send_msg(ClientMessage::SetGfxApi {
        device: Some(missing),
        api: JcGfxApi::OpenGl,
    })?;
    tassert_eq!(run.state.default_gfx_api.get(), GfxApi::Vulkan);
    cfg.send_msg(ClientMessage::SetFlipMargin {
        device: missing,
        margin: Duration::from_millis(1),
    })?;
    cfg.send_msg(ClientMessage::SetDirectScanoutEnabled {
        device: Some(missing),
        enabled: false,
    })?;
    tassert!(run.state.direct_scanout_enabled.get());
    cfg.send_msg(ClientMessage::SetPlaneColorPipelinesEnabled {
        device: missing,
        enabled: true,
    })?;
    cfg.send_msg(ClientMessage::GetPlaneColorPipelinesEnabled { device: missing })?;

    Ok(())
}
