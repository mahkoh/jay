use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use jay_config::_private::WireMode;
use jay_config::_private::WorkspaceShowOpV1;
use jay_config::_private::WorkspaceShowOpV2;
use jay_config::_private::ipc::ClientMessage;
use jay_config::_private::ipc::WorkspaceSource;
use jay_config::Direction;
use jay_config::JcWorkspaceKind;
use jay_config::Workspace;
use jay_config::input::FocusFollowsMouseMode;
use jay_config::input::InputDevice;
use jay_config::input::JcFallbackOutputMode;
use jay_config::input::Seat;
use jay_config::input::acceleration::ACCEL_PROFILE_FLAT;
use jay_config::input::capability::CAP_KEYBOARD;
use jay_config::input::clickmethod::CLICK_METHOD_NONE;
use jay_config::input::input_event_codes::BTN_LEFT;
use jay_config::input::scrollmethod::SCROLL_METHOD_NO_SCROLL;
use jay_config::keyboard::Keymap;
use jay_config::keyboard::mods::ALT;
use jay_config::keyboard::mods::Modifiers;
use jay_config::keyboard::syms::SYM_a;
use jay_config::theme::JcBarPosition;
use jay_config::video::BlendSpace;
use jay_config::video::ColorSpace;
use jay_config::video::Connector;
use jay_config::video::DrmDevice;
use jay_config::video::Eotf;
use jay_config::video::Format;
use jay_config::video::JcGfxApi;
use jay_config::video::ScalingFilter;
use jay_config::video::TearingMode;
use jay_config::video::Transform;
use jay_config::video::VrrMode;
use jay_config::video::connector_type::CON_VGA;
use jay_config::window::JcMonoStyle;
use jay_config::xwayland::XScalingMode;
use std::rc::Rc;
use std::time::Duration;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let cfg = &run.cfg;
    let state = &run.state;

    cfg.send(ClientMessage::OpenControlCenter)?;
    tassert!(!cfg.has_pending_response());

    let early_seat = Seat(cfg.get_seat("default")?.raw() as _);
    let no_connector = cfg_reply!(
        cfg,
        ClientMessage::GetSeatKeyboardConnector { seat: early_seat },
        GetSeatConnector { connector }
    );
    tassert_eq!(no_connector, Connector(0));

    let ds = run.create_default_setup().await?;
    tassert_eq!(Seat(ds.seat.id().raw() as _), early_seat);
    let seat = Seat(ds.seat.id().raw() as _);
    let kb = InputDevice(ds.kb.common.id.raw() as _);
    let mouse = InputDevice(ds.mouse.common.id.raw() as _);
    let connector = Connector(ds.output.global.connector.id.raw() as _);
    let missing_seat = Seat(u64::MAX);
    let missing_device = InputDevice(u64::MAX);
    let missing_connector = Connector(u64::MAX);
    let missing_drm = DrmDevice(u64::MAX);

    let seats = cfg_reply!(cfg, ClientMessage::GetSeats, GetSeats { seats });
    tassert!(seats.contains(&seat));
    cfg.send(ClientMessage::RemoveSeat { seat })?;
    let devices = cfg_reply!(
        cfg,
        ClientMessage::GetInputDevices { seat: None },
        GetInputDevices { devices }
    );
    tassert!(devices.contains(&kb));
    tassert!(devices.contains(&mouse));
    let devices = cfg_reply!(
        cfg,
        ClientMessage::GetInputDevices { seat: Some(seat) },
        GetInputDevices { devices }
    );
    tassert!(devices.contains(&kb));

    cfg.send(ClientMessage::SeatSetRepeatRate {
        seat,
        rate: 30,
        delay: 400,
    })?;
    let (rate, delay) = cfg_reply!(
        cfg,
        ClientMessage::SeatGetRepeatRate { seat },
        GetRepeatRate { rate, delay }
    );
    tassert_eq!((rate, delay), (30, 400));
    let mono = cfg_reply!(cfg, ClientMessage::GetSeatMono { seat }, GetMono { mono });
    tassert!(!mono);
    let fullscreen = cfg_reply!(
        cfg,
        ClientMessage::GetSeatFullscreen { seat },
        GetFullscreen { fullscreen }
    );
    tassert!(!fullscreen);
    let pinned = cfg_reply!(
        cfg,
        ClientMessage::GetSeatFloatPinned { seat },
        GetFloatPinned { pinned }
    );
    tassert!(!pinned);
    cfg.send(ClientMessage::SetSeatFloatPinned { seat, pinned: true })?;
    let workspace = cfg_reply!(
        cfg,
        ClientMessage::GetSeatCursorWorkspace { seat },
        GetSeatCursorWorkspace { workspace }
    );
    tassert_eq!(workspace, cfg.get_seat_keyboard_workspace(ds.seat.id())?);
    for msg in [
        ClientMessage::SetCursorSize { seat, size: 24 },
        ClientMessage::SetUseHardwareCursor {
            seat,
            use_hardware_cursor: false,
        },
        ClientMessage::DisablePointerConstraint { seat },
        ClientMessage::SetForward {
            seat,
            forward: false,
        },
        ClientMessage::SetFocusFollowsMouseMode {
            seat,
            mode: FocusFollowsMouseMode::True,
        },
        ClientMessage::SetFallbackOutputMode {
            seat,
            mode: JcFallbackOutputMode::Cursor,
        },
        ClientMessage::AddShortcut2 {
            seat,
            mods: ALT,
            mod_mask: Modifiers(!0),
            sym: SYM_a,
        },
        ClientMessage::SetRepeatShortcut {
            seat,
            mods: ALT,
            sym: SYM_a,
            repeat: true,
        },
        ClientMessage::RemoveShortcut {
            seat,
            mods: ALT,
            sym: SYM_a,
        },
        ClientMessage::SetSeatWorkspace { seat, workspace },
        ClientMessage::SetSeatWorkspace {
            seat,
            workspace: Workspace(u64::MAX),
        },
        ClientMessage::SetInputDeviceConnector {
            input_device: mouse,
            connector,
        },
        ClientMessage::RemoveInputMapping {
            input_device: mouse,
        },
        ClientMessage::DeviceSetKeymap {
            device: kb,
            keymap: Keymap::INVALID,
        },
        ClientMessage::SetCursorSize {
            seat: missing_seat,
            size: 24,
        },
        ClientMessage::SetCursorSize { seat, size: -1 },
        ClientMessage::SetInputDeviceConnector {
            input_device: missing_device,
            connector,
        },
    ] {
        cfg.send(msg)?;
        tassert!(!cfg.has_pending_response());
    }

    let has = cfg_reply!(
        cfg,
        ClientMessage::HasCapability {
            device: kb,
            cap: CAP_KEYBOARD,
        },
        HasCapability { has }
    );
    tassert!(has);
    cfg.send_with_reply(ClientMessage::GetDeviceName { device: kb })?;
    cfg.send_with_reply(ClientMessage::GetInputDeviceSyspath { device: kb })?;
    cfg.send_with_reply(ClientMessage::GetInputDeviceDevnode { device: kb })?;
    for device in [mouse, missing_device] {
        for msg in [
            ClientMessage::SetLeftHanded {
                device,
                left_handed: false,
            },
            ClientMessage::SetAccelProfile {
                device,
                profile: ACCEL_PROFILE_FLAT,
            },
            ClientMessage::SetAccelSpeed { device, speed: 0.0 },
            ClientMessage::SetTransformMatrix {
                device,
                matrix: [[1.0, 0.0], [0.0, 1.0]],
            },
            ClientMessage::SetCalibrationMatrix {
                device,
                matrix: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            },
            ClientMessage::SetPxPerWheelScroll { device, px: 15.0 },
            ClientMessage::SetPxScrollMultiplier { device, mul: 1.0 },
            ClientMessage::SetTapEnabled {
                device,
                enabled: true,
            },
            ClientMessage::SetDragEnabled {
                device,
                enabled: true,
            },
            ClientMessage::SetDragLockEnabled {
                device,
                enabled: true,
            },
            ClientMessage::SetNaturalScrollingEnabled {
                device,
                enabled: false,
            },
            ClientMessage::SetClickMethod {
                device,
                method: CLICK_METHOD_NONE,
            },
            ClientMessage::SetMiddleButtonEmulationEnabled {
                device,
                enabled: false,
            },
            ClientMessage::SetScrollMethod {
                device,
                method: SCROLL_METHOD_NO_SCROLL,
            },
            ClientMessage::SetScrollButton {
                device,
                button: BTN_LEFT,
            },
            ClientMessage::SetScrollButtonLock {
                device,
                enabled: false,
            },
            ClientMessage::SetDisableWhileTyping {
                device,
                enabled: false,
            },
        ] {
            cfg.send(msg)?;
            tassert!(!cfg.has_pending_response());
        }
    }
    for msg in [
        ClientMessage::GetDeviceName {
            device: missing_device,
        },
        ClientMessage::HasCapability {
            device: missing_device,
            cap: CAP_KEYBOARD,
        },
        ClientMessage::GetInputDeviceSyspath {
            device: missing_device,
        },
        ClientMessage::GetInputDeviceDevnode {
            device: missing_device,
        },
    ] {
        cfg.send(msg)?;
        tassert!(!cfg.has_pending_response());
    }

    let drm_devices = cfg_reply!(cfg, ClientMessage::GetDrmDevices, GetDrmDevices { devices });
    tassert!(!drm_devices.contains(&missing_drm));
    for msg in [
        ClientMessage::GetDeviceConnectors {
            device: missing_drm,
        },
        ClientMessage::GetDrmDeviceSyspath {
            device: missing_drm,
        },
        ClientMessage::GetDrmDeviceVendor {
            device: missing_drm,
        },
        ClientMessage::GetDrmDeviceModel {
            device: missing_drm,
        },
        ClientMessage::GetDrmDevicePciId {
            device: missing_drm,
        },
        ClientMessage::GetDrmDeviceDevnode {
            device: missing_drm,
        },
        ClientMessage::MakeRenderDevice {
            device: missing_drm,
        },
        ClientMessage::SetFlipMargin {
            device: missing_drm,
            margin: Duration::from_millis(1),
        },
        ClientMessage::SetPlaneColorPipelinesEnabled {
            device: missing_drm,
            enabled: true,
        },
        ClientMessage::GetPlaneColorPipelinesEnabled {
            device: missing_drm,
        },
        ClientMessage::SetGfxApi {
            device: Some(missing_drm),
            api: JcGfxApi::OpenGl,
        },
        ClientMessage::SetDirectScanoutEnabled {
            device: Some(missing_drm),
            enabled: true,
        },
    ] {
        cfg.send(msg)?;
        tassert!(!cfg.has_pending_response());
    }

    let found = cfg_reply!(
        cfg,
        ClientMessage::GetConnector {
            ty: CON_VGA,
            idx: 1,
        },
        GetConnector { connector }
    );
    tassert_eq!(found, connector);
    let name = cfg_reply!(
        cfg,
        ClientMessage::GetConnectorName { connector },
        GetConnectorName { name }
    );
    let by_name = cfg_reply!(
        cfg,
        ClientMessage::GetConnectorByName { name: &name },
        GetConnector { connector }
    );
    tassert_eq!(by_name, connector);
    let connected = cfg_reply!(
        cfg,
        ClientMessage::ConnectorConnected { connector },
        ConnectorConnected { connected }
    );
    tassert!(connected);
    let ty = cfg_reply!(
        cfg,
        ClientMessage::ConnectorType { connector },
        ConnectorType { ty }
    );
    tassert_eq!(ty, CON_VGA);
    let (width, height) = cfg_reply!(
        cfg,
        ClientMessage::ConnectorSize { connector },
        ConnectorSize { width, height }
    );
    let mode = ds.output.global.mode.get();
    tassert_eq!((width, height), (mode.width, mode.height));
    let (width, height, refresh_millihz) = cfg_reply!(
        cfg,
        ClientMessage::ConnectorMode { connector },
        ConnectorMode {
            width,
            height,
            refresh_millihz
        }
    );
    tassert_eq!(
        (width, height, refresh_millihz),
        (mode.width, mode.height, mode.refresh_rate_millihz),
    );
    let scale = cfg_reply!(
        cfg,
        ClientMessage::ConnectorGetScale { connector },
        ConnectorGetScale { scale }
    );
    tassert_eq!(scale, 1.0);
    let (x, y) = cfg_reply!(
        cfg,
        ClientMessage::ConnectorGetPosition { connector },
        ConnectorGetPosition { x, y }
    );
    cfg.send(ClientMessage::ConnectorSetPosition { connector, x, y })?;
    cfg.send_with_reply(ClientMessage::ConnectorModes { connector })?;
    cfg.send_with_reply(ClientMessage::GetConnectorModel { connector })?;
    cfg.send_with_reply(ClientMessage::GetConnectorManufacturer { connector })?;
    cfg.send_with_reply(ClientMessage::GetConnectorSerialNumber { connector })?;
    cfg.send_with_reply(ClientMessage::ConnectorSupportsArbitraryModes { connector })?;
    let connectors = cfg_reply!(
        cfg,
        ClientMessage::GetConnectors {
            device: None,
            connected_only: true,
        },
        GetConnectors { connectors }
    );
    tassert!(connectors.contains(&connector));
    let active = cfg_reply!(
        cfg,
        ClientMessage::GetConnectorActiveWorkspace { connector },
        GetConnectorActiveWorkspace { workspace }
    );
    tassert_eq!(active, workspace);
    let workspaces = cfg_reply!(
        cfg,
        ClientMessage::GetConnectorWorkspaces { connector },
        GetConnectorWorkspaces { workspaces }
    );
    tassert!(workspaces.contains(&workspace));
    let ws_connector = cfg_reply!(
        cfg,
        ClientMessage::GetWorkspaceConnector { workspace },
        GetWorkspaceConnector { connector }
    );
    tassert_eq!(ws_connector, connector);
    let neighbor = cfg_reply!(
        cfg,
        ClientMessage::GetConnectorInDirection {
            connector,
            direction: Direction::Left,
        },
        GetConnectorInDirection { connector }
    );
    tassert_eq!(neighbor, Connector(0));
    for msg in [
        ClientMessage::ConnectorSetPosition {
            connector: missing_connector,
            x: 0,
            y: 0,
        },
        ClientMessage::ConnectorSetEnabled {
            connector: missing_connector,
            enabled: true,
        },
        ClientMessage::ConnectorSetMode {
            connector: missing_connector,
            mode: WireMode {
                width: 1,
                height: 1,
                refresh_millihz: 1,
            },
        },
        ClientMessage::ConnectorSetFormat {
            connector: missing_connector,
            format: Format::XRGB8888,
        },
        ClientMessage::ConnectorSetColors {
            connector: missing_connector,
            color_space: ColorSpace::DEFAULT,
            eotf: Eotf::DEFAULT,
        },
        ClientMessage::ConnectorSetBlendSpace {
            connector: missing_connector,
            blend_space: BlendSpace::SRGB,
        },
        ClientMessage::ConnectorSetUseNativeGamut {
            connector: missing_connector,
            use_native_gamut: false,
        },
        ClientMessage::ConnectorSetScalingFilter {
            connector: missing_connector,
            scaling_filter: ScalingFilter::LINEAR,
        },
        ClientMessage::ConnectorSetTransform {
            connector: missing_connector,
            transform: Transform::None,
        },
        ClientMessage::ConnectorSetBrightness {
            connector: missing_connector,
            brightness: None,
        },
        ClientMessage::ConnectorConnected {
            connector: missing_connector,
        },
        ClientMessage::ConnectorType {
            connector: missing_connector,
        },
        ClientMessage::ConnectorMode {
            connector: missing_connector,
        },
        ClientMessage::ConnectorSize {
            connector: missing_connector,
        },
        ClientMessage::ConnectorGetScale {
            connector: missing_connector,
        },
        ClientMessage::ConnectorGetPosition {
            connector: missing_connector,
        },
        ClientMessage::ConnectorModes {
            connector: missing_connector,
        },
        ClientMessage::GetConnectorName {
            connector: missing_connector,
        },
        ClientMessage::GetConnectorModel {
            connector: missing_connector,
        },
        ClientMessage::GetConnectorManufacturer {
            connector: missing_connector,
        },
        ClientMessage::GetConnectorSerialNumber {
            connector: missing_connector,
        },
        ClientMessage::ConnectorSupportsArbitraryModes {
            connector: missing_connector,
        },
        ClientMessage::GetConnectorActiveWorkspace {
            connector: missing_connector,
        },
        ClientMessage::GetConnectorWorkspaces {
            connector: missing_connector,
        },
        ClientMessage::GetConnectorInDirection {
            connector: missing_connector,
            direction: Direction::Left,
        },
        ClientMessage::MoveToOutput {
            workspace: WorkspaceSource::Seat(seat),
            connector: missing_connector,
        },
        ClientMessage::SetVrrMode {
            connector: Some(missing_connector),
            mode: VrrMode::NEVER,
        },
        ClientMessage::SetVrrCursorHz {
            connector: Some(missing_connector),
            hz: 60.0,
        },
        ClientMessage::SetTearingMode {
            connector: Some(missing_connector),
            mode: TearingMode::NEVER,
        },
        ClientMessage::ShowWorkspaceOn {
            seat,
            workspace,
            connector: missing_connector,
        },
    ] {
        cfg.send(msg)?;
        tassert!(!cfg.has_pending_response());
    }
    tassert!(
        !cfg_reply!(
            cfg,
            ClientMessage::GetConnectors {
                device: None,
                connected_only: false,
            },
            GetConnectors { connectors }
        )
        .is_empty()
    );

    cfg.send(ClientMessage::ShowWorkspaceOn {
        seat,
        workspace,
        connector,
    })?;
    cfg.send(ClientMessage::MoveToOutput {
        workspace: WorkspaceSource::Explicit(workspace),
        connector,
    })?;
    cfg.send(ClientMessage::ShowWorkspace3 {
        v1: WorkspaceShowOpV1 {
            workspace,
            connector: None,
            move_to_connector: false,
            seat: Some(seat),
            fallback_output_mode: None,
            focus: true,
        },
    })?;
    cfg.send(ClientMessage::ShowWorkspace4 {
        v1: WorkspaceShowOpV1 {
            workspace,
            connector: Some(connector),
            move_to_connector: false,
            seat: Some(seat),
            fallback_output_mode: None,
            focus: true,
        },
        v2: WorkspaceShowOpV2 { toggle: None },
    })?;
    run.sync().await;
    tassert_eq!(cfg.get_seat_keyboard_workspace(ds.seat.id())?, workspace);

    let workspaces = cfg_reply!(
        cfg,
        ClientMessage::GetWorkspaces,
        GetWorkspaces { workspaces }
    );
    tassert!(workspaces.contains(&workspace));
    let capture = cfg_reply!(
        cfg,
        ClientMessage::GetWorkspaceCapture { workspace },
        GetWorkspaceCapture { capture }
    );
    let default_capture = cfg_reply!(
        cfg,
        ClientMessage::GetDefaultWorkspaceCapture,
        GetDefaultWorkspaceCapture { capture }
    );
    tassert_eq!(capture, default_capture);
    cfg.send(ClientMessage::SetDefaultWorkspaceCapture {
        capture: !default_capture,
    })?;
    tassert_eq!(
        cfg_reply!(
            cfg,
            ClientMessage::GetDefaultWorkspaceCapture,
            GetDefaultWorkspaceCapture { capture }
        ),
        !default_capture,
    );
    cfg.send(ClientMessage::SetDefaultWorkspaceCapture {
        capture: default_capture,
    })?;
    let kind = cfg_reply!(
        cfg,
        ClientMessage::GetWorkspaceKind { workspace },
        GetWorkspaceKind { kind }
    );
    tassert_eq!(kind, JcWorkspaceKind::Normal);
    let overlay = cfg_reply!(
        cfg,
        ClientMessage::GetOverlay {
            name: "config-dispatch-overlay",
        },
        GetWorkspace { workspace }
    );
    let kind = cfg_reply!(
        cfg,
        ClientMessage::GetWorkspaceKind { workspace: overlay },
        GetWorkspaceKind { kind }
    );
    tassert_eq!(kind, JcWorkspaceKind::Overlay);
    cfg.send(ClientMessage::HideWorkspace { workspace: overlay })?;
    cfg.send(ClientMessage::HideWorkspace { workspace })?;
    cfg.send(ClientMessage::HideOverlays)?;
    for msg in [
        ClientMessage::HideWorkspace {
            workspace: Workspace(u64::MAX),
        },
        ClientMessage::GetWorkspaceKind {
            workspace: Workspace(u64::MAX),
        },
        ClientMessage::GetWorkspaceCapture {
            workspace: Workspace(u64::MAX),
        },
        ClientMessage::GetWorkspaceConnector {
            workspace: Workspace(u64::MAX),
        },
    ] {
        cfg.send(msg)?;
        tassert!(!cfg.has_pending_response());
    }

    cfg.send(ClientMessage::CreateVirtualOutput {
        name: "config-dispatch",
    })?;
    tassert!(state.virtual_outputs.outputs.contains("config-dispatch"));
    cfg.send(ClientMessage::RemoveVirtualOutput {
        name: "config-dispatch",
    })?;
    tassert!(!state.virtual_outputs.outputs.contains("config-dispatch"));

    cfg.send(ClientMessage::SetStatus { status: "status" })?;
    tassert_eq!(state.status.get().as_str(), "status");

    let toggles: [(&dyn Fn(bool) -> ClientMessage<'static>, &dyn Fn() -> bool); 7] = [
        (
            &|reuse| ClientMessage::SetSplitReusesContainer { reuse },
            &|| state.split_reuses_container.get(),
        ),
        (
            &|above| ClientMessage::SetFloatAboveFullscreen { above },
            &|| state.float_above_fullscreen.get(),
        ),
        (&|show| ClientMessage::SetShowFloatPinIcon { show }, &|| {
            state.show_pin_icon.get()
        }),
        (
            &|enabled| ClientMessage::SetExplicitSyncEnabled { enabled },
            &|| state.explicit_sync_enabled.get(),
        ),
        (
            &|enabled| ClientMessage::SetSessionManagementEnabled { enabled },
            &|| state.session_management_enabled.get(),
        ),
        (
            &|enabled| ClientMessage::SetUiDragEnabled { enabled },
            &|| state.ui_drag_enabled.get(),
        ),
        (
            &|enabled| ClientMessage::SetColorManagementEnabled { enabled },
            &|| state.color_management_enabled.get(),
        ),
    ];
    for (set, get) in toggles {
        let old = get();
        cfg.send(set(!old))?;
        tassert_eq!(get(), !old);
        cfg.send(set(old))?;
        tassert_eq!(get(), old);
    }
    let reuse = cfg_reply!(
        cfg,
        ClientMessage::GetSplitReusesContainer,
        GetSplitReusesContainer { reuse }
    );
    tassert_eq!(reuse, state.split_reuses_container.get());
    let above = cfg_reply!(
        cfg,
        ClientMessage::GetFloatAboveFullscreen,
        GetFloatAboveFullscreen { above }
    );
    tassert_eq!(above, state.float_above_fullscreen.get());
    let show = cfg_reply!(cfg, ClientMessage::GetShowTitles, GetShowTitles { show });
    tassert!(show);
    let position = cfg_reply!(
        cfg,
        ClientMessage::GetBarPosition,
        GetBarPosition { position }
    );
    tassert_eq!(position, JcBarPosition::Top);
    let style = cfg_reply!(
        cfg,
        ClientMessage::GetDefaultMonoStyle,
        GetDefaultMonoStyle { style }
    );
    tassert_eq!(style, JcMonoStyle::Tabbed);
    cfg.send_with_reply(ClientMessage::GetConfigDir)?;
    cfg.send_with_reply(ClientMessage::GetSocketPath)?;

    for msg in [
        ClientMessage::SetShowWindowIcons { show: true },
        ClientMessage::SetWindowIconsGrayscale { grayscale: false },
        ClientMessage::SetUiDragThreshold { threshold: 10 },
        ClientMessage::SetDoubleClickIntervalUsec { usec: 400_000 },
        ClientMessage::SetDoubleClickDistance { dist: 5 },
        ClientMessage::SetIdle {
            timeout: Duration::ZERO,
        },
        ClientMessage::SetIdleGracePeriod {
            period: Duration::ZERO,
        },
        ClientMessage::SetIdleFadePeriod {
            period: Duration::ZERO,
        },
        ClientMessage::SetEiSocketEnabled {
            enabled: state.enable_ei_acceptor.get(),
        },
        ClientMessage::SetXWaylandEnabled {
            enabled: state.xwayland.enabled.get(),
        },
        ClientMessage::SetXScalingMode {
            mode: XScalingMode::DEFAULT,
        },
        ClientMessage::SetXScalingMode {
            mode: XScalingMode(u32::MAX),
        },
        ClientMessage::SetGfxApi {
            device: None,
            api: JcGfxApi::OpenGl,
        },
        ClientMessage::SetDirectScanoutEnabled {
            device: None,
            enabled: true,
        },
        ClientMessage::SetVrrMode {
            connector: None,
            mode: VrrMode::NEVER,
        },
        ClientMessage::SetVrrCursorHz {
            connector: None,
            hz: f64::INFINITY,
        },
        ClientMessage::SetTearingMode {
            connector: None,
            mode: TearingMode::NEVER,
        },
        ClientMessage::SetEguiFonts {
            proportional: Some(vec!["sans-serif"]),
            monospace: Some(vec!["monospace"]),
        },
        ClientMessage::SetEnv {
            key: "JAY_CONFIG_DISPATCH",
            val: "1",
        },
        ClientMessage::UnsetEnv {
            key: "JAY_CONFIG_DISPATCH",
        },
        ClientMessage::Run {
            prog: "true",
            args: vec![],
            env: vec![],
        },
        ClientMessage::Run2 {
            prog: "true",
            args: vec![],
            env: vec![],
            fds: vec![],
        },
        ClientMessage::Run3 {
            prog: "true",
            args: vec![],
            env: vec![],
            fds: vec![],
            tag: None,
        },
        ClientMessage::EnableLockedShortcuts,
        ClientMessage::DisableDefaultSeat,
    ] {
        cfg.send(msg)?;
        tassert!(!cfg.has_pending_response());
    }
    tassert!(state.config_locked_shortcuts.get());
    tassert!(!state.create_default_seat.get());

    let client = run.create_client()?;
    client.sync().await;

    Ok(())
}
