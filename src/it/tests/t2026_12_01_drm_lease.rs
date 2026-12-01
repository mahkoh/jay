use crate::backend::BackendConnectorState;
use crate::backend::BackendDrmDevice;
use crate::backend::BackendEvent;
use crate::backend::ConnectorEvent;
use crate::backend::ConnectorKernelId;
use crate::backend::MonitorInfo;
use crate::cmm::cmm_primaries::Primaries;
use crate::compositor::TestBackendConfig;
use crate::format::XRGB8888;
use crate::ifs::wl_output::OutputId;
use crate::it::test_backend::TestConnector;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::utils::numcell::NumCell;
use crate::video::drm::ConnectorType;
use std::cell::RefCell;
use std::rc::Rc;

testcase!(TestBackendConfig { needs_drm: true });

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let Some(drm_dev) = run.backend.default_drm_dev.clone() else {
        bail!("no default drm device");
    };

    let client1 = run.create_client()?;
    let dev1 = client1.new_drm_lease_device(drm_dev.id())?;
    client1.sync().await;
    tassert_eq!(dev1.done.get(), 1);
    tassert!(dev1.connectors.borrow().is_empty());

    let bcs = BackendConnectorState {
        serial: run.state.backend_connector_state_serials.next(),
        enabled: true,
        active: true,
        mode: Default::default(),
        non_desktop_override: None,
        vrr: false,
        tearing: false,
        format: XRGB8888,
        color_space: Default::default(),
        eotf: Default::default(),
        gamma_lut: Default::default(),
    };
    let connector = Rc::new(TestConnector {
        id: run.state.connector_ids.next(),
        drm_dev_id: Some(drm_dev.id()),
        kernel_id: ConnectorKernelId {
            ty: ConnectorType::VGA,
            idx: 2,
        },
        events: Default::default(),
        idle: Default::default(),
        damage_calls: NumCell::new(0),
        state: RefCell::new(bcs.clone()),
        scanout_formats: Default::default(),
        gamma_lut_size: Default::default(),
        fail_transactions: Default::default(),
    });
    let monitor_info = MonitorInfo {
        modes: Some(vec![]),
        output_id: OutputId::new("", "jay", "jay non-desktop connector", ""),
        width_mm: 0,
        height_mm: 0,
        non_desktop: true,
        non_desktop_effective: true,
        vrr_capable: false,
        eotfs: vec![],
        color_spaces: vec![],
        primaries: Primaries::SRGB,
        luminance: None,
        state: bcs,
    };
    run.state
        .backend_events
        .push(BackendEvent::NewConnector(connector.clone()));
    connector
        .events
        .send_event(ConnectorEvent::Connected(monitor_info));
    run.sync().await;

    client1.sync().await;
    tassert_eq!(dev1.done.get(), 2);
    let con1 = {
        let connectors = dev1.connectors.borrow();
        tassert_eq!(connectors.len(), 1);
        connectors[0].clone()
    };
    tassert_eq!(con1.name.borrow().as_deref(), Some("VGA-2"));
    tassert_eq!(con1.connector_id.get(), None);
    tassert_eq!(con1.done.get(), 1);
    tassert!(!con1.withdrawn.get());

    let client2 = run.create_client()?;
    let dev2 = client2.new_drm_lease_device(drm_dev.id())?;
    client2.sync().await;
    tassert_eq!(dev2.done.get(), 1);
    let con2 = {
        let connectors = dev2.connectors.borrow();
        tassert_eq!(connectors.len(), 1);
        connectors[0].clone()
    };
    tassert_eq!(con2.name.borrow().as_deref(), Some("VGA-2"));
    tassert_eq!(con2.done.get(), 1);

    let lease = dev1.create_lease(&[con1.id]);
    client1.sync().await;
    tassert!(lease.finished.get());
    tassert!(lease.lease_fd.borrow().is_none());
    lease.destroy();

    connector.events.send_event(ConnectorEvent::Disconnected);
    run.sync().await;

    client1.sync().await;
    tassert!(con1.withdrawn.get());
    tassert_eq!(dev1.done.get(), 3);
    client2.sync().await;
    tassert!(con2.withdrawn.get());
    tassert_eq!(dev2.done.get(), 2);

    con1.destroy();
    con2.destroy();

    dev1.release();
    client1.sync().await;
    tassert!(dev1.released.get());
    dev2.release();
    client2.sync().await;
    tassert!(dev2.released.get());

    Ok(())
}
