use crate::backend;
use crate::backend::BackendColorSpace;
use crate::backend::BackendEotfs;
use crate::backend::BackendLuminance;
use crate::backend::Connector as _;
use crate::backend::ConnectorEvent;
use crate::backend::MonitorInfo;
use crate::cmm::cmm_primaries::Primaries;
use crate::format::ARGB8888;
use crate::format::XRGB8888;
use crate::ifs::wl_output::OutputId;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_randr::TestJayRandrEvent::*;
use crate::it::test_utils::test_randr::TestRandrDrmDeviceProps;
use crate::it::test_utils::test_randr::randr_object_events;
use crate::it::testrun::TestRun;
use crate::video::drm::ConnectorType;
use jay_config::PciId;
use jay_config::video::ScalingFilter as ConfigScalingFilter;
use jay_config::video::TearingMode as ConfigTearingMode;
use jay_config::video::VrrMode as ConfigVrrMode;
use std::rc::Rc;

testcase!();

const MODE: backend::Mode = backend::Mode {
    width: 1024,
    height: 768,
    refresh_rate_millihz: 60_000,
};

const OTHER_MODE: backend::Mode = backend::Mode {
    width: 640,
    height: 480,
    refresh_rate_millihz: 75_000,
};

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let plain_dev = run.add_randr_drm_device(TestRandrDrmDeviceProps {
        devnode: Some("/dev/dri/randr-plain"),
        ..Default::default()
    });
    let pci_dev = run.add_randr_drm_device(TestRandrDrmDeviceProps {
        syspath: Some("/sys/devices/randr-pci"),
        devnode: Some("/dev/dri/randr-pci"),
        vendor: Some("Randr Vendor"),
        model: Some("Randr Model"),
        pci_id: Some(PciId {
            vendor: 0x1234,
            model: 0x5678,
        }),
        supports_plane_color_pipelines: true,
    });
    pci_dev.use_plane_color_pipelines.set(Some(true));

    let desktop_state = run.randr_connector_state(MODE);
    let desktop = run.add_randr_connector(
        ConnectorType::HDMIA,
        Some(pci_dev.id),
        desktop_state.clone(),
    );
    desktop
        .events
        .send_event(ConnectorEvent::Connected(MonitorInfo {
            modes: Some(vec![MODE, OTHER_MODE]),
            output_id: OutputId::new("", "RandrCorp", "RandrMonitor", "RANDR-1"),
            width_mm: 600,
            height_mm: 340,
            non_desktop: false,
            non_desktop_effective: false,
            vrr_capable: true,
            eotfs: vec![BackendEotfs::Pq],
            color_spaces: vec![BackendColorSpace::Bt2020],
            primaries: Primaries::BT2020,
            luminance: Some(BackendLuminance {
                min: 0.5,
                max: 400.0,
                max_fall: 300.0,
            }),
            state: desktop_state,
        }));

    let non_desktop_state = run.randr_connector_state(MODE);
    let non_desktop = run.add_randr_connector(ConnectorType::DVII, None, non_desktop_state.clone());
    non_desktop
        .events
        .send_event(ConnectorEvent::Connected(MonitorInfo {
            modes: Some(vec![]),
            output_id: OutputId::new("", "RandrCorp", "RandrHeadset", "RANDR-2"),
            width_mm: 50,
            height_mm: 40,
            non_desktop: true,
            non_desktop_effective: true,
            vrr_capable: false,
            eotfs: vec![],
            color_spaces: vec![],
            primaries: Primaries::SRGB,
            luminance: None,
            state: non_desktop_state,
        }));

    let mut disconnected_state = run.randr_connector_state(MODE);
    disconnected_state.enabled = false;
    let disconnected =
        run.add_randr_connector(ConnectorType::DisplayPort, None, disconnected_state);

    let (virt, _) = run.create_virtual_output("randr", 0).await?;
    run.sync().await;

    let Some(desktop_output) = run.state.root.outputs.get(&desktop.id) else {
        bail!("HDMI-A-1 has no output node");
    };
    desktop
        .events
        .send_event(ConnectorEvent::FormatsChanged(Rc::new(vec![
            XRGB8888, ARGB8888,
        ])));
    desktop_output.flip_margin_ns.set(Some(1_500_000));

    let client = run.create_client()?;
    let setup = client.get_randr();
    setup.set_position("HDMI-A-1", 1000, 0);
    setup.set_scale("HDMI-A-1", 240);
    setup.set_transform("HDMI-A-1", 1);
    setup.set_vrr_mode("HDMI-A-1", ConfigVrrMode::ALWAYS.0);
    setup.set_vrr_cursor_hz("HDMI-A-1", 90.0);
    setup.set_tearing_mode("HDMI-A-1", ConfigTearingMode::ALWAYS.0);
    setup.set_brightness("HDMI-A-1", 150.0);
    setup.set_blend_space("HDMI-A-1", "linear");
    setup.set_use_native_gamut("HDMI-A-1", true);
    setup.set_scaling_filter("HDMI-A-1", ConfigScalingFilter::NEAREST.0);
    client.sync().await;
    tassert_eq!(setup.take_events(), vec![]);

    let randr = client.get_randr();
    randr.get();
    client.sync().await;
    let events = randr.take_events();

    tassert_eq!(
        events.first(),
        Some(&Global {
            default_gfx_api: run.state.default_gfx_api.get().to_str().to_string(),
        }),
    );
    tassert_eq!(
        events.iter().filter(|e| matches!(e, Global { .. })).count(),
        1,
    );

    let plain_dev_event = DrmDevice {
        id: plain_dev.id.raw() as u64,
        syspath: "".to_string(),
        vendor: 0,
        vendor_name: "".to_string(),
        model: 0,
        model_name: "".to_string(),
        devnode: "/dev/dri/randr-plain".to_string(),
        gfx_api: "Vulkan".to_string(),
        render_device: false,
    };
    tassert_eq!(
        randr_object_events(&events, &plain_dev_event)?,
        vec![
            plain_dev_event.clone(),
            PlaneColorPipelines {
                enabled: false,
                supported: false,
            },
        ],
    );

    let pci_dev_event = DrmDevice {
        id: pci_dev.id.raw() as u64,
        syspath: "/sys/devices/randr-pci".to_string(),
        vendor: 0x1234,
        vendor_name: "Randr Vendor".to_string(),
        model: 0x5678,
        model_name: "Randr Model".to_string(),
        devnode: "/dev/dri/randr-pci".to_string(),
        gfx_api: "Vulkan".to_string(),
        render_device: false,
    };
    tassert_eq!(
        randr_object_events(&events, &pci_dev_event)?,
        vec![
            pci_dev_event.clone(),
            PlaneColorPipelines {
                enabled: true,
                supported: true,
            },
        ],
    );

    let desktop_connector = Connector {
        id: desktop.id.raw() as u64,
        drm_device: pci_dev.id.raw() as u64,
        name: "HDMI-A-1".to_string(),
        enabled: true,
    };
    let primaries = Primaries::BT2020;
    let desktop_output_event = Output {
        scale: 240,
        width: 384,
        height: 512,
        x: 1000,
        y: 0,
        transform: 1,
        manufacturer: "RandrCorp".to_string(),
        product: "RandrMonitor".to_string(),
        serial_number: "RANDR-1".to_string(),
        width_mm: 600,
        height_mm: 340,
    };
    let desktop_tail = vec![
        VrrState {
            capable: true,
            enabled: desktop_output.schedule.vrr_enabled(),
            mode: ConfigVrrMode::ALWAYS.0,
        },
        VrrCursorHz { hz: 90.0 },
        TearingState {
            mode: ConfigTearingMode::ALWAYS.0,
        },
        FbFormat {
            name: "xrgb8888".to_string(),
            current: true,
        },
        FbFormat {
            name: "argb8888".to_string(),
            current: false,
        },
        FlipMargin {
            margin_ns: 1_500_000,
        },
        Mode {
            width: MODE.width,
            height: MODE.height,
            refresh_rate_millihz: MODE.refresh_rate_millihz,
            current: true,
        },
        Mode {
            width: OTHER_MODE.width,
            height: OTHER_MODE.height,
            refresh_rate_millihz: OTHER_MODE.refresh_rate_millihz,
            current: false,
        },
        SupportedEotf {
            eotf: "pq".to_string(),
        },
        CurrentEotf {
            eotf: "default".to_string(),
        },
        SupportedColorSpace {
            color_space: "bt2020".to_string(),
        },
        CurrentColorSpace {
            color_space: "default".to_string(),
        },
        BrightnessRange {
            min: 0.5,
            max: 400.0,
            max_fall: 300.0,
        },
        Brightness { lux: 150.0 },
        BlendSpace {
            blend_space: "linear".to_string(),
        },
        NativeGamut {
            r_x: primaries.r.0.0,
            r_y: primaries.r.1.0,
            g_x: primaries.g.0.0,
            g_y: primaries.g.1.0,
            b_x: primaries.b.0.0,
            b_y: primaries.b.1.0,
            w_x: primaries.wp.0.0,
            w_y: primaries.wp.1.0,
        },
        UseNativeGamut,
        ScalingFilter {
            scaling_filter: ConfigScalingFilter::NEAREST.0,
        },
    ];
    let mut expected = vec![desktop_connector.clone(), desktop_output_event.clone()];
    expected.extend(desktop_tail);
    tassert_eq!(randr_object_events(&events, &desktop_connector)?, expected);

    let non_desktop_connector = Connector {
        id: non_desktop.id.raw() as u64,
        drm_device: 0,
        name: "DVI-I-1".to_string(),
        enabled: true,
    };
    let non_desktop_output = NonDesktopOutput {
        manufacturer: "RandrCorp".to_string(),
        product: "RandrHeadset".to_string(),
        serial_number: "RANDR-2".to_string(),
        width_mm: 50,
        height_mm: 40,
    };
    tassert_eq!(
        randr_object_events(&events, &non_desktop_connector)?,
        vec![non_desktop_connector.clone(), non_desktop_output.clone()],
    );

    let disconnected_connector = Connector {
        id: disconnected.id.raw() as u64,
        drm_device: 0,
        name: "DP-1".to_string(),
        enabled: false,
    };
    tassert_eq!(
        randr_object_events(&events, &disconnected_connector)?,
        vec![disconnected_connector.clone()],
    );

    let virt_connector = Connector {
        id: virt.id().raw() as u64,
        drm_device: 0,
        name: "VO-randr".to_string(),
        enabled: true,
    };
    let virt_events = randr_object_events(&events, &virt_connector)?;
    tassert!(virt_events.contains(&ArbitraryModes));
    tassert!(virt_events.contains(&Mode {
        width: 800,
        height: 600,
        refresh_rate_millihz: 0,
        current: true,
    }));

    let default_connector = Connector {
        id: ds.connector.id.raw() as u64,
        drm_device: 0,
        name: "VGA-1".to_string(),
        enabled: true,
    };
    let default_events = randr_object_events(&events, &default_connector)?;
    tassert!(!default_events.contains(&ArbitraryModes));
    tassert!(!default_events.contains(&UseNativeGamut));
    tassert!(!default_events.iter().any(|e| matches!(
        e,
        VrrCursorHz { .. } | FlipMargin { .. } | Brightness { .. }
    )));

    let v1 = client.get_randr_with_version(1);
    v1.get();
    client.sync().await;
    let events = v1.take_events();
    tassert_eq!(
        randr_object_events(&events, &plain_dev_event)?,
        vec![plain_dev_event.clone()],
    );
    tassert_eq!(
        randr_object_events(&events, &desktop_connector)?,
        vec![
            desktop_connector.clone(),
            desktop_output_event,
            Mode {
                width: MODE.width,
                height: MODE.height,
                refresh_rate_millihz: MODE.refresh_rate_millihz,
                current: true,
            },
            Mode {
                width: OTHER_MODE.width,
                height: OTHER_MODE.height,
                refresh_rate_millihz: OTHER_MODE.refresh_rate_millihz,
                current: false,
            },
        ],
    );
    tassert_eq!(
        randr_object_events(&events, &non_desktop_connector)?,
        vec![non_desktop_connector, non_desktop_output],
    );
    let virt_events = randr_object_events(&events, &virt_connector)?;
    tassert_eq!(virt_events.len(), 3);
    tassert!(!virt_events.contains(&ArbitraryModes));

    Ok(())
}
