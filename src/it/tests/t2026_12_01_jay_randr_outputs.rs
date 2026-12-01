use crate::backend::BackendColorSpace;
use crate::backend::BackendEotfs;
use crate::backend::Connector;
use crate::backend::ConnectorEvent;
use crate::backend::Mode;
use crate::backend::MonitorInfo;
use crate::cmm::cmm_primaries::Primaries;
use crate::compositor::MAX_EXTENTS;
use crate::format::ARGB8888;
use crate::format::XRGB8888;
use crate::gfx_api::ScalingFilter;
use crate::ifs::wl_output::BlendSpace;
use crate::ifs::wl_output::OutputId;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_randr::TestJayRandr;
use crate::it::test_ifs::test_jay_randr::TestJayRandrEvent;
use crate::it::testrun::TestRun;
use crate::scale::Scale;
use crate::tree::TearingMode;
use crate::tree::Transform;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::VrrMode;
use crate::video::drm::ConnectorType;
use jay_config::video::ScalingFilter as ConfigScalingFilter;
use jay_config::video::TearingMode as ConfigTearingMode;
use jay_config::video::VrrMode as ConfigVrrMode;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let output = &ds.output;
    let persistent = &output.global.persistent;

    let non_desktop_state = run.randr_connector_state(Mode::default());
    let non_desktop = run.add_randr_connector(ConnectorType::DVII, None, non_desktop_state.clone());
    non_desktop
        .events
        .send_event(ConnectorEvent::Connected(MonitorInfo {
            modes: Some(vec![]),
            output_id: OutputId::new("", "RandrCorp", "RandrHeadset", "RANDR-2"),
            width_mm: 0,
            height_mm: 0,
            non_desktop: true,
            non_desktop_effective: true,
            vrr_capable: false,
            eotfs: vec![],
            color_spaces: vec![],
            primaries: Primaries::SRGB,
            luminance: None,
            state: non_desktop_state,
        }));
    let mut disconnected_state = run.randr_connector_state(Mode::default());
    disconnected_state.enabled = false;
    let disconnected =
        run.add_randr_connector(ConnectorType::DisplayPort, None, disconnected_state);
    run.sync().await;
    let Some(disconnected_data) = run.state.connectors.get(&disconnected.id) else {
        bail!("DP-1 was not added");
    };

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
    let none: &[&str] = &[];
    let no_connector = |name: &str| vec![format!("Found no connector matching `{name}`")];
    let not_connected: &[&str] = &["Connector DP-1 is not connected"];
    let not_desktop: &[&str] = &["Display connected to DVI-I-1 is not a desktop display"];
    let ons = &output.node_state[LiveTL];

    randr.set_transform("VGA-1", 1);
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(ons.transform.get(), Transform::Rotate90);

    randr.set_transform("vga-1", 2);
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(ons.transform.get(), Transform::Rotate180);

    randr.set_transform("VGA-1", 100);
    tassert_eq!(errors(&randr).await?, ["Unknown transform 100"]);
    tassert_eq!(ons.transform.get(), Transform::Rotate180);

    randr.set_transform("DP-1", 0);
    tassert_eq!(errors(&randr).await?, not_connected);
    randr.set_transform("dp-1", 0);
    tassert_eq!(errors(&randr).await?, not_connected);
    randr.set_transform("HDMI-A-9", 0);
    tassert_eq!(errors(&randr).await?, no_connector("HDMI-A-9"));
    randr.set_transform("DVI-I-1", 0);
    tassert_eq!(errors(&randr).await?, not_desktop);
    tassert_eq!(ons.transform.get(), Transform::Rotate180);

    randr.set_transform("VGA-1", 0);
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(ons.transform.get(), Transform::None);

    randr.set_scale("VGA-1", Scale::from_int(2).to_wl());
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(persistent.scale.get(), Scale::from_int(2));
    tassert_eq!(ons.scale.get(), Scale::from_int(2));
    randr.set_scale("DVI-I-1", Scale::from_int(3).to_wl());
    tassert_eq!(errors(&randr).await?, not_desktop);
    randr.set_scale("VGA-1", Scale::from_int(1).to_wl());
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(ons.scale.get(), Scale::from_int(1));

    let mode = Mode {
        width: 640,
        height: 480,
        refresh_rate_millihz: 75_000,
    };
    randr.set_mode("VGA-1", mode.width, mode.height, mode.refresh_rate_millihz);
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(ds.connector.state.borrow().mode, mode);
    tassert_eq!(output.global.mode.get(), mode);
    randr.set_mode("HDMI-A-9", 1, 1, 1);
    tassert_eq!(errors(&randr).await?, no_connector("HDMI-A-9"));
    ds.connector.fail_transactions.set(true);
    randr.set_mode("VGA-1", 800, 600, 60_000);
    tassert_eq!(
        errors(&randr).await?,
        ["Could not modify connector mode: Connector VGA-1 does not support transactions"],
    );
    tassert_eq!(output.global.mode.get(), mode);
    ds.connector.fail_transactions.set(false);

    randr.set_position("VGA-1", 100, 200);
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!((ons.pos.get().x1(), ons.pos.get().y1()), (100, 200));
    randr.set_position("VGA-1", -1, 0);
    tassert_eq!(errors(&randr).await?, ["x and y cannot be less than 0"]);
    randr.set_position("VGA-1", 0, -1);
    tassert_eq!(errors(&randr).await?, ["x and y cannot be less than 0"]);
    let too_large = vec![format!("x and y cannot be greater than {MAX_EXTENTS}")];
    randr.set_position("VGA-1", MAX_EXTENTS + 1, 0);
    tassert_eq!(errors(&randr).await?, &too_large[..]);
    randr.set_position("VGA-1", 0, MAX_EXTENTS + 1);
    tassert_eq!(errors(&randr).await?, &too_large[..]);
    randr.set_position("DVI-I-1", 0, 0);
    tassert_eq!(errors(&randr).await?, not_desktop);
    tassert_eq!((ons.pos.get().x1(), ons.pos.get().y1()), (100, 200));
    randr.set_position("VGA-1", 0, 0);
    tassert_eq!(errors(&randr).await?, none);

    randr.set_enabled("DP-1", true);
    tassert_eq!(errors(&randr).await?, none);
    tassert!(disconnected.state.borrow().enabled);
    tassert!(disconnected_data.state.borrow().enabled);
    randr.set_enabled("dp-1", true);
    tassert_eq!(errors(&randr).await?, none);
    randr.set_enabled("HDMI-A-9", true);
    tassert_eq!(errors(&randr).await?, no_connector("HDMI-A-9"));
    disconnected.fail_transactions.set(true);
    randr.set_enabled("DP-1", false);
    tassert_eq!(
        errors(&randr).await?,
        ["Could not en/disable connector: Connector DP-1 does not support transactions"],
    );
    tassert!(disconnected_data.state.borrow().enabled);
    disconnected.fail_transactions.set(false);

    randr.set_non_desktop("DP-1", 2);
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(
        disconnected_data.state.borrow().non_desktop_override,
        Some(true)
    );
    randr.set_non_desktop("DP-1", 1);
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(
        disconnected_data.state.borrow().non_desktop_override,
        Some(false)
    );
    randr.set_non_desktop("DP-1", 0);
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(disconnected_data.state.borrow().non_desktop_override, None);
    randr.set_non_desktop("HDMI-A-9", 0);
    tassert_eq!(errors(&randr).await?, no_connector("HDMI-A-9"));
    disconnected.fail_transactions.set(true);
    randr.set_non_desktop("DP-1", 1);
    tassert_eq!(
        errors(&randr).await?,
        ["Could not change non-desktop override: Connector DP-1 does not support transactions"],
    );
    tassert_eq!(disconnected_data.state.borrow().non_desktop_override, None);
    disconnected.fail_transactions.set(false);

    randr.set_vrr_mode("VGA-1", ConfigVrrMode::VARIANT_1.0);
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(persistent.vrr_mode.get(), *VrrMode::VARIANT_1);
    randr.set_vrr_mode("DVI-I-1", ConfigVrrMode::ALWAYS.0);
    tassert_eq!(errors(&randr).await?, not_desktop);
    tassert_eq!(persistent.vrr_mode.get(), *VrrMode::VARIANT_1);

    randr.set_vrr_cursor_hz("VGA-1", 75.0);
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(persistent.vrr_cursor_hz.get(), Some(75.0));
    randr.set_vrr_cursor_hz("DVI-I-1", 30.0);
    tassert_eq!(errors(&randr).await?, not_desktop);
    tassert_eq!(persistent.vrr_cursor_hz.get(), Some(75.0));

    randr.set_tearing_mode("VGA-1", ConfigTearingMode::VARIANT_1.0);
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(persistent.tearing_mode.get(), *TearingMode::VARIANT_1);
    randr.set_tearing_mode("DVI-I-1", ConfigTearingMode::ALWAYS.0);
    tassert_eq!(errors(&randr).await?, not_desktop);
    tassert_eq!(persistent.tearing_mode.get(), *TearingMode::VARIANT_1);

    randr.set_fb_format("VGA-1", "argb8888");
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(ds.connector.state.borrow().format, ARGB8888);
    tassert_eq!(output.global.format.get(), ARGB8888);
    randr.set_fb_format("HDMI-A-9", "argb8888");
    tassert_eq!(errors(&randr).await?, no_connector("HDMI-A-9"));
    ds.connector.fail_transactions.set(true);
    randr.set_fb_format("VGA-1", "xrgb8888");
    tassert_eq!(
        errors(&randr).await?,
        ["Could not modify connector format: Connector VGA-1 does not support transactions"],
    );
    tassert_eq!(output.global.format.get(), ARGB8888);
    ds.connector.fail_transactions.set(false);
    randr.set_fb_format("VGA-1", "xrgb8888");
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(output.global.format.get(), XRGB8888);

    randr.set_colors("VGA-1", "bt2020", "pq");
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(
        ds.connector.state.borrow().color_space,
        BackendColorSpace::Bt2020
    );
    tassert_eq!(ds.connector.state.borrow().eotf, BackendEotfs::Pq);
    tassert_eq!(ons.bcs.get(), BackendColorSpace::Bt2020);
    tassert_eq!(ons.btf.get(), BackendEotfs::Pq);
    randr.set_colors("HDMI-A-9", "default", "default");
    tassert_eq!(errors(&randr).await?, no_connector("HDMI-A-9"));
    ds.connector.fail_transactions.set(true);
    randr.set_colors("VGA-1", "default", "default");
    tassert_eq!(
        errors(&randr).await?,
        ["Could not modify connector colors: Connector VGA-1 does not support transactions"],
    );
    tassert_eq!(ons.btf.get(), BackendEotfs::Pq);
    ds.connector.fail_transactions.set(false);
    randr.set_colors("VGA-1", "default", "default");
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(ons.bcs.get(), BackendColorSpace::Default);
    tassert_eq!(ons.btf.get(), BackendEotfs::Default);

    randr.set_brightness("VGA-1", 200.0);
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(persistent.brightness.get(), Some(200.0));
    randr.set_brightness("DVI-I-1", 100.0);
    tassert_eq!(errors(&randr).await?, not_desktop);
    randr.unset_brightness("DVI-I-1");
    tassert_eq!(errors(&randr).await?, not_desktop);
    tassert_eq!(persistent.brightness.get(), Some(200.0));
    randr.unset_brightness("VGA-1");
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(persistent.brightness.get(), None);

    randr.set_blend_space("VGA-1", "linear");
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(persistent.blend_space.get(), BlendSpace::Linear);
    randr.set_blend_space("VGA-1", "cubic");
    tassert_eq!(errors(&randr).await?, ["Unknown blend space: cubic"]);
    randr.set_blend_space("DVI-I-1", "srgb");
    tassert_eq!(errors(&randr).await?, not_desktop);
    tassert_eq!(persistent.blend_space.get(), BlendSpace::Linear);
    randr.set_blend_space("VGA-1", "srgb");
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(persistent.blend_space.get(), BlendSpace::Srgb);

    randr.set_use_native_gamut("VGA-1", true);
    tassert_eq!(errors(&randr).await?, none);
    tassert!(persistent.use_native_gamut.get());
    randr.set_use_native_gamut("DVI-I-1", false);
    tassert_eq!(errors(&randr).await?, not_desktop);
    tassert!(persistent.use_native_gamut.get());

    randr.set_scaling_filter("VGA-1", ConfigScalingFilter::NEAREST.0);
    tassert_eq!(errors(&randr).await?, none);
    tassert_eq!(persistent.scaling_filter.get(), ScalingFilter::Nearest);
    randr.set_scaling_filter("VGA-1", 99);
    tassert_eq!(errors(&randr).await?, ["Unknown scaling filter: 99"]);
    randr.set_scaling_filter("DVI-I-1", ConfigScalingFilter::LINEAR.0);
    tassert_eq!(errors(&randr).await?, not_desktop);
    tassert_eq!(persistent.scaling_filter.get(), ScalingFilter::Nearest);

    randr.create_virtual_output("randr");
    tassert_eq!(errors(&randr).await?, none);
    let Some(vo) = run.state.virtual_outputs.outputs.get("randr") else {
        bail!("virtual output was not created");
    };
    let Some(vo_data) = run.state.connectors.get(&vo.id()) else {
        bail!("virtual output has no connector");
    };
    tassert!(!vo_data.state.borrow().enabled);
    randr.set_enabled("VO-randr", true);
    tassert_eq!(errors(&randr).await?, none);
    tassert!(vo_data.state.borrow().enabled);
    tassert!(run.state.root.outputs.get(&vo.id()).is_some());
    randr.remove_virtual_output("randr");
    tassert_eq!(errors(&randr).await?, none);
    tassert!(run.state.virtual_outputs.outputs.get("randr").is_none());
    tassert!(run.state.connectors.get(&vo.id()).is_none());
    tassert!(run.state.root.outputs.get(&vo.id()).is_none());
    randr.remove_virtual_output("randr");
    tassert_eq!(errors(&randr).await?, none);

    tassert!(run.state.clients.get(client.id).is_ok());

    Ok(())
}
