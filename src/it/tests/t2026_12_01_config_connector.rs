use crate::backend::BackendColorSpace;
use crate::backend::BackendConnectorState;
use crate::backend::BackendEotfs;
use crate::backend::BackendEvent;
use crate::backend::ConnectorEvent;
use crate::backend::ConnectorKernelId;
use crate::backend::Mode;
use crate::backend::MonitorInfo;
use crate::cmm::cmm_primaries::Primaries;
use crate::format::ARGB8888;
use crate::format::XRGB8888;
use crate::gfx_api::ScalingFilter;
use crate::ifs::wl_output::BlendSpace;
use crate::ifs::wl_output::OutputId;
use crate::it::test_backend::TestConnector;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::scale::Scale;
use crate::tree::TearingMode;
use crate::tree::Transform;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::VrrMode;
use crate::utils::numcell::NumCell;
use crate::video::drm::ConnectorType;
use jay_config::_private::WireMode;
use jay_config::_private::ipc::ClientMessage;
use jay_config::Direction;
use jay_config::Workspace;
use jay_config::video::BlendSpace as ConfigBlendSpace;
use jay_config::video::ColorSpace;
use jay_config::video::Connector;
use jay_config::video::Eotf;
use jay_config::video::Format;
use jay_config::video::ScalingFilter as ConfigScalingFilter;
use jay_config::video::TearingMode as ConfigTearingMode;
use jay_config::video::Transform as ConfigTransform;
use jay_config::video::VrrMode as ConfigVrrMode;
use jay_config::video::connector_type::CON_VGA;
use std::cell::RefCell;
use std::rc::Rc;

testcase!();

fn connector_state(run: &TestRun) -> BackendConnectorState {
    BackendConnectorState {
        serial: run.state.backend_connector_state_serials.next(),
        enabled: true,
        active: true,
        mode: Mode {
            width: 800,
            height: 600,
            refresh_rate_millihz: 60_000,
        },
        non_desktop_override: None,
        vrr: false,
        tearing: false,
        format: XRGB8888,
        color_space: Default::default(),
        eotf: Default::default(),
        gamma_lut: Default::default(),
    }
}

fn create_connector(run: &TestRun, idx: u32) -> Rc<TestConnector> {
    let connector = Rc::new(TestConnector {
        id: run.state.connector_ids.next(),
        drm_dev_id: None,
        kernel_id: ConnectorKernelId {
            ty: ConnectorType::VGA,
            idx,
        },
        events: Default::default(),
        idle: Default::default(),
        damage_calls: NumCell::new(0),
        state: RefCell::new(connector_state(run)),
        scanout_formats: Default::default(),
        gamma_lut_size: Default::default(),
        fail_transactions: Default::default(),
    });
    run.state
        .backend_events
        .push(BackendEvent::NewConnector(connector.clone()));
    connector
}

fn monitor_info(
    run: &TestRun,
    output_id: &Rc<OutputId>,
    modes: Option<Vec<Mode>>,
    non_desktop: bool,
) -> MonitorInfo {
    MonitorInfo {
        modes,
        output_id: output_id.clone(),
        width_mm: 80,
        height_mm: 60,
        non_desktop,
        non_desktop_effective: non_desktop,
        vrr_capable: false,
        eotfs: vec![],
        color_spaces: vec![],
        primaries: Primaries::SRGB,
        luminance: None,
        state: connector_state(run),
    }
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let cfg = &run.cfg;
    let c1 = Connector(ds.connector.id.raw() as _);
    let missing = Connector(9999);

    let connected = tresponse!(
        cfg.reply(ClientMessage::ConnectorConnected { connector: c1 })?,
        ConnectorConnected { connected }
    );
    tassert!(connected);
    let ty = tresponse!(
        cfg.reply(ClientMessage::ConnectorType { connector: c1 })?,
        ConnectorType { ty }
    );
    tassert_eq!(ty, CON_VGA);
    let mode = tresponse!(
        cfg.reply(ClientMessage::ConnectorMode { connector: c1 })?,
        ConnectorMode {
            width,
            height,
            refresh_millihz
        }
    );
    tassert_eq!(mode, (800, 600, 60_000));
    let modes = tresponse!(
        cfg.reply(ClientMessage::ConnectorModes { connector: c1 })?,
        ConnectorModes { modes }
    );
    let modes: Vec<_> = modes
        .iter()
        .map(|m| (m.width, m.height, m.refresh_millihz))
        .collect();
    tassert_eq!(modes, vec![(800, 600, 60_000)]);
    let arbitrary = tresponse!(
        cfg.reply(ClientMessage::ConnectorSupportsArbitraryModes { connector: c1 })?,
        ConnectorSupportsArbitraryModes {
            supports_arbitrary_modes
        }
    );
    tassert!(!arbitrary);
    let name = tresponse!(
        cfg.reply(ClientMessage::GetConnectorName { connector: c1 })?,
        GetConnectorName { name }
    );
    tassert_eq!(name, "VGA-1");
    let model = tresponse!(
        cfg.reply(ClientMessage::GetConnectorModel { connector: c1 })?,
        GetConnectorModel { model }
    );
    tassert_eq!(model, "TestConnector");
    let manufacturer = tresponse!(
        cfg.reply(ClientMessage::GetConnectorManufacturer { connector: c1 })?,
        GetConnectorManufacturer { manufacturer }
    );
    tassert_eq!(manufacturer, "jay");
    let serial_number = tresponse!(
        cfg.reply(ClientMessage::GetConnectorSerialNumber { connector: c1 })?,
        GetConnectorSerialNumber { serial_number }
    );
    tassert_eq!(serial_number, ds.connector.id.to_string());
    let size = tresponse!(
        cfg.reply(ClientMessage::ConnectorSize { connector: c1 })?,
        ConnectorSize { width, height }
    );
    tassert_eq!(size, (800, 600));

    let get_scale = |connector| -> TestResult<f64> {
        Ok(tresponse!(
            cfg.reply(ClientMessage::ConnectorGetScale { connector })?,
            ConnectorGetScale { scale }
        ))
    };
    tassert_eq!(get_scale(c1)?, 1.0);
    cfg.send_msg(ClientMessage::ConnectorSetScale {
        connector: c1,
        scale: 2.0,
    })?;
    tassert_eq!(get_scale(c1)?, 2.0);
    tassert_eq!(ds.output.global.persistent.scale.get(), Scale::from_int(2));
    cfg.send_msg(ClientMessage::ConnectorSetScale {
        connector: c1,
        scale: 0.01,
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetScale {
        connector: c1,
        scale: 2000.0,
    })?;
    tassert_eq!(get_scale(c1)?, 2.0);
    cfg.send_msg(ClientMessage::ConnectorSetScale {
        connector: c1,
        scale: 1.0,
    })?;
    tassert_eq!(get_scale(c1)?, 1.0);

    cfg.send_msg(ClientMessage::ConnectorSetScalingFilter {
        connector: c1,
        scaling_filter: ConfigScalingFilter::NEAREST,
    })?;
    tassert_eq!(
        ds.output.global.persistent.scaling_filter.get(),
        ScalingFilter::Nearest
    );
    cfg.send_msg(ClientMessage::ConnectorSetScalingFilter {
        connector: c1,
        scaling_filter: ConfigScalingFilter(1000),
    })?;
    tassert_eq!(
        ds.output.global.persistent.scaling_filter.get(),
        ScalingFilter::Nearest
    );

    cfg.send_msg(ClientMessage::ConnectorSetFormat {
        connector: c1,
        format: Format::ARGB8888,
    })?;
    tassert_eq!(ds.connector.state.borrow().format.name, ARGB8888.name);
    cfg.send_msg(ClientMessage::ConnectorSetFormat {
        connector: c1,
        format: Format(1000),
    })?;
    tassert_eq!(ds.connector.state.borrow().format.name, ARGB8888.name);
    cfg.send_msg(ClientMessage::ConnectorSetFormat {
        connector: c1,
        format: Format::XRGB8888,
    })?;
    tassert_eq!(ds.connector.state.borrow().format.name, XRGB8888.name);

    cfg.send_msg(ClientMessage::ConnectorSetColors {
        connector: c1,
        color_space: ColorSpace::BT2020,
        eotf: Eotf::PQ,
    })?;
    tassert_eq!(
        ds.connector.state.borrow().color_space,
        BackendColorSpace::Bt2020
    );
    tassert_eq!(ds.connector.state.borrow().eotf, BackendEotfs::Pq);
    cfg.send_msg(ClientMessage::ConnectorSetColors {
        connector: c1,
        color_space: ColorSpace(1000),
        eotf: Eotf::DEFAULT,
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetColors {
        connector: c1,
        color_space: ColorSpace::DEFAULT,
        eotf: Eotf(1000),
    })?;
    tassert_eq!(ds.connector.state.borrow().eotf, BackendEotfs::Pq);
    cfg.send_msg(ClientMessage::ConnectorSetColors {
        connector: c1,
        color_space: ColorSpace::DEFAULT,
        eotf: Eotf::DEFAULT,
    })?;
    tassert_eq!(
        ds.connector.state.borrow().color_space,
        BackendColorSpace::Default
    );
    tassert_eq!(ds.connector.state.borrow().eotf, BackendEotfs::Default);

    cfg.send_msg(ClientMessage::ConnectorSetBlendSpace {
        connector: c1,
        blend_space: ConfigBlendSpace::LINEAR,
    })?;
    tassert_eq!(
        ds.output.global.persistent.blend_space.get(),
        BlendSpace::Linear
    );
    cfg.send_msg(ClientMessage::ConnectorSetBlendSpace {
        connector: c1,
        blend_space: ConfigBlendSpace(1000),
    })?;
    tassert_eq!(
        ds.output.global.persistent.blend_space.get(),
        BlendSpace::Linear
    );
    cfg.send_msg(ClientMessage::ConnectorSetBlendSpace {
        connector: c1,
        blend_space: ConfigBlendSpace::SRGB,
    })?;
    tassert_eq!(
        ds.output.global.persistent.blend_space.get(),
        BlendSpace::Srgb
    );

    cfg.send_msg(ClientMessage::ConnectorSetUseNativeGamut {
        connector: c1,
        use_native_gamut: true,
    })?;
    tassert!(ds.output.global.persistent.use_native_gamut.get());
    cfg.send_msg(ClientMessage::ConnectorSetUseNativeGamut {
        connector: c1,
        use_native_gamut: false,
    })?;
    tassert!(!ds.output.global.persistent.use_native_gamut.get());

    cfg.send_msg(ClientMessage::SetVrrMode {
        connector: Some(c1),
        mode: ConfigVrrMode::ALWAYS,
    })?;
    tassert_eq!(ds.output.global.persistent.vrr_mode.get(), VrrMode::Always);
    cfg.send_msg(ClientMessage::SetVrrMode {
        connector: None,
        mode: ConfigVrrMode::ALWAYS,
    })?;
    tassert_eq!(run.state.default_vrr_mode.get(), VrrMode::Always);
    cfg.send_msg(ClientMessage::SetVrrMode {
        connector: None,
        mode: ConfigVrrMode(1000),
    })?;
    tassert_eq!(run.state.default_vrr_mode.get(), VrrMode::Always);
    cfg.send_msg(ClientMessage::SetVrrMode {
        connector: None,
        mode: ConfigVrrMode::NEVER,
    })?;
    tassert_eq!(run.state.default_vrr_mode.get(), VrrMode::Never);
    cfg.send_msg(ClientMessage::SetVrrMode {
        connector: Some(c1),
        mode: ConfigVrrMode::NEVER,
    })?;

    cfg.send_msg(ClientMessage::SetVrrCursorHz {
        connector: Some(c1),
        hz: 30.0,
    })?;
    cfg.send_msg(ClientMessage::SetVrrCursorHz {
        connector: None,
        hz: 30.0,
    })?;
    tassert_eq!(run.state.default_vrr_cursor_hz.get(), Some(30.0));
    cfg.send_msg(ClientMessage::SetVrrCursorHz {
        connector: None,
        hz: f64::NAN,
    })?;
    tassert_eq!(run.state.default_vrr_cursor_hz.get(), Some(30.0));
    cfg.send_msg(ClientMessage::SetVrrCursorHz {
        connector: Some(c1),
        hz: f64::INFINITY,
    })?;

    cfg.send_msg(ClientMessage::SetTearingMode {
        connector: Some(c1),
        mode: ConfigTearingMode::ALWAYS,
    })?;
    tassert_eq!(
        ds.output.global.persistent.tearing_mode.get(),
        TearingMode::Always
    );
    cfg.send_msg(ClientMessage::SetTearingMode {
        connector: None,
        mode: ConfigTearingMode::ALWAYS,
    })?;
    tassert_eq!(run.state.default_tearing_mode.get(), TearingMode::Always);
    cfg.send_msg(ClientMessage::SetTearingMode {
        connector: None,
        mode: ConfigTearingMode(1000),
    })?;
    tassert_eq!(run.state.default_tearing_mode.get(), TearingMode::Always);
    cfg.send_msg(ClientMessage::SetTearingMode {
        connector: None,
        mode: ConfigTearingMode::NEVER,
    })?;
    cfg.send_msg(ClientMessage::SetTearingMode {
        connector: Some(c1),
        mode: ConfigTearingMode::NEVER,
    })?;

    cfg.send_msg(ClientMessage::ConnectorSetPosition {
        connector: c1,
        x: -1,
        y: 0,
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetPosition {
        connector: c1,
        x: 0,
        y: i32::MAX,
    })?;
    let pos = tresponse!(
        cfg.reply(ClientMessage::ConnectorGetPosition { connector: c1 })?,
        ConnectorGetPosition { x, y }
    );
    tassert_eq!(pos, (0, 0));

    cfg.send_msg(ClientMessage::ConnectorSetMode {
        connector: c1,
        mode: WireMode {
            width: 1024,
            height: 768,
            refresh_millihz: 60_000,
        },
    })?;
    run.sync().await;
    tassert_eq!(ds.connector.state.borrow().mode.width, 1024);
    let mode = tresponse!(
        cfg.reply(ClientMessage::ConnectorMode { connector: c1 })?,
        ConnectorMode {
            width,
            height,
            refresh_millihz
        }
    );
    tassert_eq!(mode, (1024, 768, 60_000));
    cfg.send_msg(ClientMessage::ConnectorSetMode {
        connector: c1,
        mode: WireMode {
            width: 800,
            height: 600,
            refresh_millihz: 60_000,
        },
    })?;
    run.sync().await;
    tassert_eq!(ds.connector.state.borrow().mode.width, 800);

    let found = tresponse!(
        cfg.reply(ClientMessage::GetConnector {
            ty: CON_VGA,
            idx: 1
        })?,
        GetConnector { connector }
    );
    tassert_eq!(found, c1);
    let found = tresponse!(
        cfg.reply(ClientMessage::GetConnector {
            ty: CON_VGA,
            idx: 77,
        })?,
        GetConnector { connector }
    );
    tassert_eq!(found, Connector(0));
    let found = tresponse!(
        cfg.reply(ClientMessage::GetConnectorByName { name: "VGA-1" })?,
        GetConnector { connector }
    );
    tassert_eq!(found, c1);
    let found = tresponse!(
        cfg.reply(ClientMessage::GetConnectorByName { name: "VGA-77" })?,
        GetConnector { connector }
    );
    tassert_eq!(found, Connector(0));

    let second = create_connector(&run, 2);
    let c2 = Connector(second.id.raw() as _);
    let second_id = OutputId::new("", "jay", "second", "2");
    second
        .events
        .send_event(ConnectorEvent::Connected(monitor_info(
            &run,
            &second_id,
            Some(vec![second.state.borrow().mode]),
            false,
        )));
    run.sync().await;
    let Some(second_output) = run.state.root.outputs.get(&second.id) else {
        bail!("second output does not exist");
    };
    let active = tresponse!(
        cfg.reply(ClientMessage::GetConnectorActiveWorkspace { connector: c2 })?,
        GetConnectorActiveWorkspace { workspace }
    );
    match second_output.node_state[LiveTL].workspace.get() {
        None => tassert_eq!(active, Workspace(0)),
        Some(ws) => tassert_eq!(active, cfg.get_workspace(&ws.name)?),
    }
    cfg.send_msg(ClientMessage::ConnectorSetPosition {
        connector: c2,
        x: 800,
        y: 0,
    })?;
    run.sync().await;
    tassert_eq!(second_output.node_state[LiveTL].pos.get().x1(), 800);
    let pos = tresponse!(
        cfg.reply(ClientMessage::ConnectorGetPosition { connector: c2 })?,
        ConnectorGetPosition { x, y }
    );
    tassert_eq!(pos, (800, 0));
    let right = tresponse!(
        cfg.reply(ClientMessage::GetConnectorInDirection {
            connector: c1,
            direction: Direction::Right,
        })?,
        GetConnectorInDirection { connector }
    );
    tassert_eq!(right, c2);
    let left = tresponse!(
        cfg.reply(ClientMessage::GetConnectorInDirection {
            connector: c1,
            direction: Direction::Left,
        })?,
        GetConnectorInDirection { connector }
    );
    tassert_eq!(left, Connector(0));

    cfg.send_msg(ClientMessage::ConnectorSetTransform {
        connector: c2,
        transform: ConfigTransform::Rotate90,
    })?;
    tassert_eq!(
        second_output.global.persistent.transform.get(),
        Transform::Rotate90
    );
    cfg.send_msg(ClientMessage::ConnectorSetTransform {
        connector: c2,
        transform: ConfigTransform::None,
    })?;
    tassert_eq!(
        second_output.global.persistent.transform.get(),
        Transform::None
    );
    cfg.send_msg(ClientMessage::ConnectorSetBrightness {
        connector: c2,
        brightness: Some(100.0),
    })?;
    tassert_eq!(
        second_output.global.persistent.brightness.get(),
        Some(100.0)
    );
    cfg.send_msg(ClientMessage::ConnectorSetBrightness {
        connector: c2,
        brightness: None,
    })?;
    tassert_eq!(second_output.global.persistent.brightness.get(), None);

    cfg.send_msg(ClientMessage::ConnectorSetEnabled {
        connector: c2,
        enabled: false,
    })?;
    run.sync().await;
    tassert!(!second.state.borrow().enabled);
    cfg.send_msg(ClientMessage::ConnectorSetEnabled {
        connector: c2,
        enabled: true,
    })?;
    run.sync().await;
    tassert!(second.state.borrow().enabled);

    let third = create_connector(&run, 3);
    let c3 = Connector(third.id.raw() as _);
    let third_id = OutputId::new("", "jay", "third", "3");
    third
        .events
        .send_event(ConnectorEvent::Connected(monitor_info(
            &run, &third_id, None, true,
        )));
    run.sync().await;
    tassert!(run.state.root.outputs.get(&third.id).is_none());
    let arbitrary = tresponse!(
        cfg.reply(ClientMessage::ConnectorSupportsArbitraryModes { connector: c3 })?,
        ConnectorSupportsArbitraryModes {
            supports_arbitrary_modes
        }
    );
    tassert!(arbitrary);
    let modes = tresponse!(
        cfg.reply(ClientMessage::ConnectorModes { connector: c3 })?,
        ConnectorModes { modes }
    );
    tassert!(modes.is_empty());
    cfg.send_msg(ClientMessage::ConnectorMode { connector: c3 })?;
    cfg.send_msg(ClientMessage::ConnectorSize { connector: c3 })?;
    cfg.send_msg(ClientMessage::GetConnectorActiveWorkspace { connector: c3 })?;
    cfg.send_msg(ClientMessage::ConnectorSetScale {
        connector: c3,
        scale: 3.0,
    })?;
    tassert_eq!(get_scale(c3)?, 3.0);
    cfg.send_msg(ClientMessage::ConnectorSetPosition {
        connector: c3,
        x: 100,
        y: 200,
    })?;
    let pos = tresponse!(
        cfg.reply(ClientMessage::ConnectorGetPosition { connector: c3 })?,
        ConnectorGetPosition { x, y }
    );
    tassert_eq!(pos, (100, 200));
    cfg.send_msg(ClientMessage::ConnectorSetScalingFilter {
        connector: c3,
        scaling_filter: ConfigScalingFilter::NEAREST,
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetTransform {
        connector: c3,
        transform: ConfigTransform::Flip,
    })?;
    cfg.send_msg(ClientMessage::SetVrrMode {
        connector: Some(c3),
        mode: ConfigVrrMode::ALWAYS,
    })?;
    cfg.send_msg(ClientMessage::SetVrrCursorHz {
        connector: Some(c3),
        hz: 45.0,
    })?;
    cfg.send_msg(ClientMessage::SetTearingMode {
        connector: Some(c3),
        mode: ConfigTearingMode::ALWAYS,
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetBrightness {
        connector: c3,
        brightness: Some(50.0),
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetBlendSpace {
        connector: c3,
        blend_space: ConfigBlendSpace::LINEAR,
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetUseNativeGamut {
        connector: c3,
        use_native_gamut: true,
    })?;
    let Some(pos) = run.state.persistent_output_states.get(&third_id) else {
        bail!("no persistent state for the third connector");
    };
    tassert_eq!(pos.scale.get(), Scale::from_int(3));
    tassert_eq!(pos.pos.get(), (100, 200));
    tassert_eq!(pos.scaling_filter.get(), ScalingFilter::Nearest);
    tassert_eq!(pos.transform.get(), Transform::Flip);
    tassert_eq!(pos.vrr_mode.get(), VrrMode::Always);
    tassert_eq!(pos.vrr_cursor_hz.get(), Some(45.0));
    tassert_eq!(pos.tearing_mode.get(), TearingMode::Always);
    tassert_eq!(pos.brightness.get(), Some(50.0));
    tassert_eq!(pos.blend_space.get(), BlendSpace::Linear);
    tassert!(pos.use_native_gamut.get());

    let fourth = create_connector(&run, 4);
    let c4 = Connector(fourth.id.raw() as _);
    run.sync().await;
    let connected = tresponse!(
        cfg.reply(ClientMessage::ConnectorConnected { connector: c4 })?,
        ConnectorConnected { connected }
    );
    tassert!(!connected);
    let all = tresponse!(
        cfg.reply(ClientMessage::GetConnectors {
            device: None,
            connected_only: false,
        })?,
        GetConnectors { connectors }
    );
    tassert!(all.contains(&c1));
    tassert!(all.contains(&c2));
    tassert!(all.contains(&c3));
    tassert!(all.contains(&c4));
    let connected = tresponse!(
        cfg.reply(ClientMessage::GetConnectors {
            device: None,
            connected_only: true,
        })?,
        GetConnectors { connectors }
    );
    tassert!(connected.contains(&c1));
    tassert!(!connected.contains(&c4));
    cfg.send_msg(ClientMessage::ConnectorModes { connector: c4 })?;
    cfg.send_msg(ClientMessage::ConnectorGetScale { connector: c4 })?;
    cfg.send_msg(ClientMessage::ConnectorSetScale {
        connector: c4,
        scale: 2.0,
    })?;

    ds.connector.fail_transactions.set(true);
    cfg.send_msg(ClientMessage::ConnectorSetMode {
        connector: c1,
        mode: WireMode {
            width: 640,
            height: 480,
            refresh_millihz: 60_000,
        },
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetFormat {
        connector: c1,
        format: Format::ARGB8888,
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetColors {
        connector: c1,
        color_space: ColorSpace::BT2020,
        eotf: Eotf::PQ,
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetEnabled {
        connector: c1,
        enabled: false,
    })?;
    ds.connector.fail_transactions.set(false);
    tassert_eq!(ds.connector.state.borrow().mode.width, 800);
    tassert_eq!(ds.connector.state.borrow().format.name, XRGB8888.name);
    tassert_eq!(
        ds.connector.state.borrow().color_space,
        BackendColorSpace::Default
    );
    tassert!(ds.connector.state.borrow().enabled);

    cfg.send_msg(ClientMessage::CreateVirtualOutput { name: "cfg-virt" })?;
    tassert!(run.state.virtual_outputs.outputs.contains("cfg-virt"));
    cfg.send_msg(ClientMessage::RemoveVirtualOutput { name: "cfg-virt" })?;
    tassert!(!run.state.virtual_outputs.outputs.contains("cfg-virt"));

    cfg.send_msg(ClientMessage::ConnectorConnected { connector: missing })?;
    cfg.send_msg(ClientMessage::ConnectorType { connector: missing })?;
    cfg.send_msg(ClientMessage::ConnectorMode { connector: missing })?;
    cfg.send_msg(ClientMessage::ConnectorModes { connector: missing })?;
    cfg.send_msg(ClientMessage::ConnectorSupportsArbitraryModes { connector: missing })?;
    cfg.send_msg(ClientMessage::GetConnectorName { connector: missing })?;
    cfg.send_msg(ClientMessage::GetConnectorModel { connector: missing })?;
    cfg.send_msg(ClientMessage::GetConnectorManufacturer { connector: missing })?;
    cfg.send_msg(ClientMessage::GetConnectorSerialNumber { connector: missing })?;
    cfg.send_msg(ClientMessage::ConnectorSize { connector: missing })?;
    cfg.send_msg(ClientMessage::ConnectorGetScale { connector: missing })?;
    cfg.send_msg(ClientMessage::ConnectorGetPosition { connector: missing })?;
    cfg.send_msg(ClientMessage::ConnectorSetMode {
        connector: missing,
        mode: WireMode {
            width: 800,
            height: 600,
            refresh_millihz: 60_000,
        },
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetScalingFilter {
        connector: missing,
        scaling_filter: ConfigScalingFilter::LINEAR,
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetFormat {
        connector: missing,
        format: Format::XRGB8888,
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetColors {
        connector: missing,
        color_space: ColorSpace::DEFAULT,
        eotf: Eotf::DEFAULT,
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetBlendSpace {
        connector: missing,
        blend_space: ConfigBlendSpace::SRGB,
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetBrightness {
        connector: missing,
        brightness: None,
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetUseNativeGamut {
        connector: missing,
        use_native_gamut: false,
    })?;
    cfg.send_msg(ClientMessage::SetVrrMode {
        connector: Some(missing),
        mode: ConfigVrrMode::NEVER,
    })?;
    cfg.send_msg(ClientMessage::SetVrrCursorHz {
        connector: Some(missing),
        hz: 1.0,
    })?;
    cfg.send_msg(ClientMessage::SetTearingMode {
        connector: Some(missing),
        mode: ConfigTearingMode::NEVER,
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetTransform {
        connector: missing,
        transform: ConfigTransform::None,
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetPosition {
        connector: missing,
        x: 0,
        y: 0,
    })?;
    cfg.send_msg(ClientMessage::ConnectorSetEnabled {
        connector: missing,
        enabled: true,
    })?;
    cfg.send_msg(ClientMessage::GetConnectorActiveWorkspace { connector: missing })?;
    cfg.send_msg(ClientMessage::GetConnectorWorkspaces { connector: missing })?;
    cfg.send_msg(ClientMessage::GetConnectorInDirection {
        connector: missing,
        direction: Direction::Right,
    })?;

    Ok(())
}
