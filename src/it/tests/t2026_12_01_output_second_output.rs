use crate::backend::BackendColorSpace;
use crate::backend::BackendConnectorState;
use crate::backend::BackendEotfs;
use crate::backend::BackendEvent;
use crate::backend::BackendLuminance;
use crate::backend::Connector;
use crate::backend::ConnectorEvent;
use crate::backend::ConnectorKernelId;
use crate::backend::MonitorInfo;
use crate::backend::transaction::ConnectorTransaction;
use crate::cmm::cmm_eotf::Eotf;
use crate::cmm::cmm_primaries::NamedPrimaries;
use crate::cmm::cmm_primaries::Primaries;
use crate::ifs::wl_output::OutputId;
use crate::ifs::wl_seat::BTN_LEFT;
use crate::it::test_backend::TestConnector;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::Direction;
use crate::tree::FindTreeUsecase;
use crate::tree::NodeBase;
use crate::tree::TddType;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::WorkspaceDisplayOrder;
use crate::utils::numcell::NumCell;
use crate::utils::ordered_float::F64;
use crate::video::drm::ConnectorType;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;

    let client = run.create_client()?;
    let win1 = client.create_window().await?;
    win1.map2().await?;

    let bcs = BackendConnectorState {
        serial: run.state.backend_connector_state_serials.next(),
        ..ds.connector.state.borrow().clone()
    };
    let connector = Rc::new(TestConnector {
        id: run.state.connector_ids.next(),
        drm_dev_id: None,
        kernel_id: ConnectorKernelId {
            ty: ConnectorType::DisplayPort,
            idx: 2,
        },
        events: Default::default(),
        idle: Default::default(),
        damage_calls: NumCell::new(0),
        state: RefCell::new(bcs.clone()),
        scanout_formats: Default::default(),
        gamma_lut_size: Default::default(),
        fail_transactions: Cell::new(false),
    });
    let monitor_info = MonitorInfo {
        modes: Some(vec![bcs.mode]),
        output_id: OutputId::new("", "jay", "hdr", "2"),
        width_mm: 80,
        height_mm: 60,
        non_desktop: false,
        non_desktop_effective: false,
        vrr_capable: false,
        eotfs: vec![BackendEotfs::Pq],
        color_spaces: vec![BackendColorSpace::Bt2020],
        primaries: Primaries::BT2020,
        luminance: Some(BackendLuminance {
            min: 0.5,
            max: 600.0,
            max_fall: 400.0,
        }),
        state: bcs,
    };
    run.state
        .backend_events
        .push(BackendEvent::NewConnector(connector.clone()));
    connector
        .events
        .send_event(ConnectorEvent::Connected(monitor_info));
    client.sync().await;

    let Some(output) = run.state.root.outputs.get(&connector.id) else {
        bail!("second output was not created");
    };
    let ns = &output.node_state[LiveTL];
    tassert!(ns.workspace.is_none());
    let pos = output.node_state[LiveTL].pos.get();
    let cx = pos.width() / 2;
    let cy = pos.height() / 2;

    let mut tree = vec![];
    output.node_find_tree_at(cx, cy, &mut tree, FindTreeUsecase::SelectNormalWorkspace);
    tassert!(tree.is_empty());

    ds.mouse.abs(&connector, cx as f64, cy as f64);
    client.sync().await;
    ds.mouse.scroll(1);
    client.sync().await;
    tassert!(ns.workspace.is_none());

    let ax = pos.x1() + cx;
    let ay = pos.y1() + cy;
    let Some(dest) = output.tile_drag_destination(win1.tl.server.node_id(), ax, ay) else {
        bail!("no tile drag destination");
    };
    tassert_eq!(dest.highlight, ns.rects.non_exclusive.get());
    let TddType::NewWorkspace {
        output: dest_output,
    } = dest.ty
    else {
        bail!("tile drag destination is not a new workspace");
    };
    tassert_eq!(dest_output.id, output.id);

    let w1 = win1.tl.server.node_id();
    ds.seat.focus_node(win1.tl.server.clone());
    output.take_keyboard_navigation_focus(&ds.seat, Direction::Right);
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), w1);

    run.state
        .set_workspace_display_order(WorkspaceDisplayOrder::Sorted);
    let Some(ws1) = ds.output.node_state[LiveTL].workspace.get() else {
        bail!("first output has no workspace");
    };
    let bar = ns.rects.bar_with_separator.get();
    let Some(dest) = output.workspace_drag_destination(&ws1, bar.x1() + 1, bar.y1() + 1) else {
        bail!("no workspace drag destination");
    };
    tassert_eq!(dest.output.id, output.id);
    tassert!(dest.before.is_none());
    run.state
        .set_workspace_display_order(WorkspaceDisplayOrder::Manual);

    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    let Some(ws2) = ns.workspace.get() else {
        bail!("clicking did not create a workspace");
    };
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), ws2.node_id());

    ds.seat.focus_node(win1.tl.server.clone());
    run.cfg.focus(ds.seat.id(), jay_config::Direction::Right)?;
    client.sync().await;
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), ws2.node_id());

    let cd = ns.color_description.get();
    tassert_eq!(cd.named_primaries, Some(NamedPrimaries::Srgb));
    output.set_use_native_gamut(true);
    let cd = ns.color_description.get();
    tassert_eq!(cd.named_primaries, None);
    tassert_eq!(cd.linear.primaries, Primaries::BT2020);

    let mut tran = ConnectorTransaction::new(&run.state);
    tran.add(
        &(connector.clone() as Rc<dyn Connector>),
        BackendConnectorState {
            eotf: BackendEotfs::Pq,
            color_space: BackendColorSpace::Bt2020,
            ..connector.state.borrow().clone()
        },
    )?;
    tran.prepare()?.apply()?.commit();
    client.sync().await;
    tassert_eq!(ns.btf.get(), BackendEotfs::Pq);
    tassert_eq!(ns.bcs.get(), BackendColorSpace::Bt2020);
    let cd = ns.color_description.get();
    tassert_eq!(cd.eotf, Eotf::St2084Pq);
    tassert_eq!(cd.named_primaries, Some(NamedPrimaries::Bt2020));
    tassert_eq!(cd.linear.target_primaries, Primaries::BT2020);
    tassert_eq!(cd.linear.max_cll, Some(F64(600.0)));
    tassert_eq!(cd.linear.max_fall, Some(F64(400.0)));
    tassert_eq!(cd.linear.target_luminance.min, F64(0.5));
    tassert_eq!(cd.linear.target_luminance.max, F64(600.0));

    Ok(())
}
