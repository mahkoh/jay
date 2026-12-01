use crate::backend::BackendConnectorState;
use crate::backend::BackendDrmDevice;
use crate::backend::BackendEvent;
use crate::backend::ConnectorEvent;
use crate::backend::ConnectorKernelId;
use crate::backend::MonitorInfo;
use crate::cmm::cmm_primaries::Primaries;
use crate::format::XRGB8888;
use crate::ifs::wl_output::OutputId;
use crate::it::test_backend::TestConnector;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_ext_workspace_handle::CAP_ACTIVATE;
use crate::it::test_ifs::test_ext_workspace_handle::CAP_ASSIGN;
use crate::it::test_ifs::test_ext_workspace_handle::STATE_ACTIVE;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::utils::numcell::NumCell;
use crate::video::drm::ConnectorType;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use std::cell::RefCell;
use std::rc::Rc;

testcase!();

const GROUP_CAP_CREATE_WORKSPACE: u32 = 1;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let output1: WlOutputId = client.bind_global(ds.output.global.name, WlOutput, 4);
    client.sync().await;

    let manager = client.new_ext_workspace_manager();
    client.sync().await;

    tassert_eq!(manager.done.get(), 1);
    tassert_eq!(manager.groups.borrow().len(), 1);
    let group1 = manager.groups.borrow()[0].clone();
    tassert_eq!(group1.capabilities.get(), Some(GROUP_CAP_CREATE_WORKSPACE));
    tassert_eq!(group1.outputs.borrow().clone(), vec![output1]);

    let initial_name = ds.output.workspace2()?.name.to_string();
    tassert_eq!(manager.workspaces.borrow().len(), 1);
    let ws_initial = manager.workspace(&initial_name)?;
    tassert_eq!(
        ws_initial.ws_id.borrow().clone(),
        Some(initial_name.clone())
    );
    tassert_eq!(ws_initial.coordinates.borrow().clone(), None);
    tassert_eq!(ws_initial.state.get(), Some(STATE_ACTIVE));
    tassert_eq!(
        ws_initial.capabilities.get(),
        Some(CAP_ACTIVATE | CAP_ASSIGN)
    );
    tassert!(group1.contains(&ws_initial));

    group1.create_workspace("a");
    client.sync().await;
    tassert_eq!(manager.workspaces.borrow().len(), 1);
    tassert!(run.state.workspaces.get("a").is_none());

    manager.commit();
    client.sync().await;
    tassert_eq!(manager.done.get(), 2);
    tassert_eq!(manager.workspaces.borrow().len(), 2);
    let ws_a = manager.workspace("a")?;
    tassert_eq!(ws_a.ws_id.borrow().clone(), Some("a".to_string()));
    tassert_eq!(ws_a.state.get(), Some(0));
    tassert!(group1.contains(&ws_a));
    tassert_eq!(ws_initial.state.get(), Some(STATE_ACTIVE));
    tassert!(run.state.workspaces.get("a").is_some());

    group1.create_workspace("a");
    manager.commit();
    client.sync().await;
    tassert_eq!(manager.workspaces.borrow().len(), 2);

    ws_a.activate();
    manager.commit();
    client.sync().await;
    tassert_eq!(&*ds.output.workspace2()?.name, "a");
    tassert_eq!(ws_a.state.get(), Some(STATE_ACTIVE));
    tassert!(ws_initial.removed.get());
    tassert_eq!(ws_initial.state.get(), Some(0));
    tassert!(!group1.contains(&ws_initial));
    tassert!(group1.contains(&ws_a));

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
    let connector2 = Rc::new(TestConnector {
        id: run.state.connector_ids.next(),
        drm_dev_id: run.backend.default_drm_dev.as_ref().map(|v| v.id()),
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
    let monitor_info2 = MonitorInfo {
        modes: Some(vec![]),
        output_id: OutputId::new("", "jay", "jay second connector", ""),
        width_mm: 0,
        height_mm: 0,
        non_desktop: false,
        non_desktop_effective: false,
        vrr_capable: false,
        eotfs: vec![],
        color_spaces: vec![],
        primaries: Primaries::SRGB,
        luminance: None,
        state: bcs,
    };
    run.backend
        .state
        .backend_events
        .push(BackendEvent::NewConnector(connector2.clone()));
    connector2
        .events
        .send_event(ConnectorEvent::Connected(monitor_info2));
    client.sync().await;

    let Some(output2_node) = run.state.root.outputs.get(&connector2.id) else {
        bail!("Second output was not created");
    };
    tassert_eq!(manager.groups.borrow().len(), 2);
    let group2 = manager.groups.borrow()[1].clone();
    tassert_eq!(group2.capabilities.get(), Some(GROUP_CAP_CREATE_WORKSPACE));
    tassert!(group2.outputs.borrow().is_empty());
    tassert!(group2.workspaces.borrow().is_empty());

    let output2: WlOutputId = client.bind_global(output2_node.global.name, WlOutput, 4);
    client.sync().await;
    tassert_eq!(group2.outputs.borrow().clone(), vec![output2]);
    tassert_eq!(group1.outputs.borrow().clone(), vec![output1]);

    group1.create_workspace("b");
    manager.commit();
    client.sync().await;
    let ws_b = manager.workspace("b")?;
    tassert!(group1.contains(&ws_b));
    tassert_eq!(ws_b.state.get(), Some(0));

    ws_b.assign(&group2);
    manager.commit();
    client.sync().await;
    tassert!(!group1.contains(&ws_b));
    tassert!(group2.contains(&ws_b));
    tassert_eq!(&*output2_node.workspace2()?.name, "b");
    tassert_eq!(ws_b.state.get(), Some(STATE_ACTIVE));
    tassert_eq!(&*ds.output.workspace2()?.name, "a");
    tassert_eq!(ws_a.state.get(), Some(STATE_ACTIVE));
    tassert!(group1.contains(&ws_a));

    connector2.events.send_event(ConnectorEvent::Disconnected);
    client.sync().await;
    tassert!(group2.removed.get());
    tassert!(!ws_b.removed.get());
    tassert!(group1.contains(&ws_b));
    tassert!(group1.contains(&ws_a));
    tassert!(!group1.removed.get());

    manager.stop();
    client.sync().await;
    tassert!(manager.finished.get());

    Ok(())
}
