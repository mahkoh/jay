use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::theme::BarPosition;
use crate::tree::ContainerMonoStyle;
use jay_config::_private::ipc::ClientMessage;
use jay_config::logging::LogLevel;
use jay_config::theme::JcBarPosition;
use jay_config::timer::Timer;
use jay_config::window::JcMonoStyle;
use jay_config::xwayland::XScalingMode;
use std::rc::Rc;
use std::time::Duration;
use uapi::c;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let cfg = &run.cfg;

    cfg.send_msg(ClientMessage::OpenControlCenter)?;

    let _ds = run.create_default_setup().await?;

    for level in [
        LogLevel::Error,
        LogLevel::Warn,
        LogLevel::Info,
        LogLevel::Debug,
        LogLevel::Trace,
    ] {
        cfg.send_msg(ClientMessage::Log {
            level,
            msg: "config log message",
            file: Some("config.rs"),
            line: Some(1),
        })?;
    }
    cfg.send_msg(ClientMessage::Log {
        level: LogLevel::Info,
        msg: "config log message without line",
        file: Some("config.rs"),
        line: None,
    })?;
    cfg.send_msg(ClientMessage::Log {
        level: LogLevel::Info,
        msg: "config log message without file",
        file: None,
        line: None,
    })?;

    cfg.send_msg(ClientMessage::SetStatus { status: "status" })?;
    tassert_eq!(run.state.status.get().as_str(), "status");

    let timer = tresponse!(
        cfg.reply(ClientMessage::GetTimer { name: "timer" })?,
        GetTimer { timer }
    );
    let timer2 = tresponse!(
        cfg.reply(ClientMessage::GetTimer { name: "timer" })?,
        GetTimer { timer }
    );
    tassert_eq!(timer, timer2);
    cfg.send_msg(ClientMessage::ProgramTimer {
        timer,
        initial: None,
        periodic: Some(Duration::from_secs(1)),
    })?;
    cfg.send_msg(ClientMessage::ProgramTimer {
        timer,
        initial: Some(Duration::ZERO),
        periodic: Some(Duration::ZERO),
    })?;
    cfg.send_msg(ClientMessage::ProgramTimer {
        timer,
        initial: Some(Duration::from_secs(3600)),
        periodic: None,
    })?;
    cfg.send_msg(ClientMessage::RemoveTimer { timer })?;
    cfg.send_msg(ClientMessage::RemoveTimer { timer })?;
    cfg.send_msg(ClientMessage::ProgramTimer {
        timer,
        initial: Some(Duration::from_secs(3600)),
        periodic: None,
    })?;
    let timer3 = tresponse!(
        cfg.reply(ClientMessage::GetTimer { name: "timer" })?,
        GetTimer { timer }
    );
    tassert_ne!(timer3, timer);
    cfg.send_msg(ClientMessage::RemoveTimer { timer: Timer(9999) })?;

    cfg.send_msg(ClientMessage::SetEnv {
        key: "JAY_CONFIG_TEST",
        val: "1",
    })?;
    cfg.send_msg(ClientMessage::UnsetEnv {
        key: "JAY_CONFIG_TEST",
    })?;

    let dir = tresponse!(
        cfg.reply(ClientMessage::GetConfigDir)?,
        GetConfigDir { dir }
    );
    tassert_eq!(dir, run.state.config_dir.unwrap_or_default());

    let Some(acceptor) = run.state.acceptor.get() else {
        bail!("no acceptor");
    };
    let path = tresponse!(
        cfg.reply(ClientMessage::GetSocketPath)?,
        GetSocketPath { path }
    );
    tassert_eq!(path, acceptor.socket_name());

    cfg.send_msg(ClientMessage::SetEiSocketEnabled { enabled: true })?;
    tassert!(run.state.enable_ei_acceptor.get());
    cfg.send_msg(ClientMessage::SetEiSocketEnabled { enabled: false })?;
    tassert!(!run.state.enable_ei_acceptor.get());
    tassert!(run.state.ei_acceptor.is_none());

    cfg.send_msg(ClientMessage::SetXScalingMode {
        mode: XScalingMode::DOWNSCALED,
    })?;
    tassert!(run.state.xwayland.use_wire_scale.get());
    cfg.send_msg(ClientMessage::SetXScalingMode {
        mode: XScalingMode(1000),
    })?;
    tassert!(run.state.xwayland.use_wire_scale.get());
    cfg.send_msg(ClientMessage::SetXScalingMode {
        mode: XScalingMode::DEFAULT,
    })?;
    tassert!(!run.state.xwayland.use_wire_scale.get());

    cfg.send_msg(ClientMessage::SetXWaylandEnabled { enabled: false })?;
    tassert!(!run.state.xwayland.enabled.get());
    cfg.send_msg(ClientMessage::SetXWaylandEnabled { enabled: true })?;
    tassert!(run.state.xwayland.enabled.get());

    cfg.send_msg(ClientMessage::SetUiDragEnabled { enabled: false })?;
    tassert!(!run.state.ui_drag_enabled.get());
    cfg.send_msg(ClientMessage::SetUiDragEnabled { enabled: true })?;
    tassert!(run.state.ui_drag_enabled.get());
    cfg.send_msg(ClientMessage::SetUiDragThreshold { threshold: 0 })?;
    tassert_eq!(run.state.ui_drag_threshold_squared.get(), 1);
    cfg.send_msg(ClientMessage::SetUiDragThreshold { threshold: 10 })?;
    tassert_eq!(run.state.ui_drag_threshold_squared.get(), 100);

    cfg.send_msg(ClientMessage::SetDoubleClickIntervalUsec { usec: 123_456 })?;
    tassert_eq!(run.state.double_click_interval_usec.get(), 123_456);
    cfg.send_msg(ClientMessage::SetDoubleClickDistance { dist: 7 })?;
    tassert_eq!(run.state.double_click_distance.get(), 7);

    let idle = &run.state.idle;
    let (timeout, grace_period, fade_period) = (
        idle.timeout.get(),
        idle.grace_period.get(),
        idle.fade_period.get(),
    );
    cfg.send_msg(ClientMessage::SetIdle {
        timeout: Duration::from_secs(7200),
    })?;
    tassert_eq!(idle.timeout.get(), 7200 * 1_000_000_000);
    cfg.send_msg(ClientMessage::SetIdleGracePeriod {
        period: Duration::from_secs(3),
    })?;
    tassert_eq!(idle.grace_period.get(), 3 * 1_000_000_000);
    cfg.send_msg(ClientMessage::SetIdleFadePeriod {
        period: Duration::from_secs(2),
    })?;
    tassert_eq!(idle.fade_period.get(), 2 * 1_000_000_000);
    cfg.send_msg(ClientMessage::SetIdle {
        timeout: Duration::from_nanos(timeout),
    })?;
    cfg.send_msg(ClientMessage::SetIdleGracePeriod {
        period: Duration::from_nanos(grace_period),
    })?;
    cfg.send_msg(ClientMessage::SetIdleFadePeriod {
        period: Duration::from_nanos(fade_period),
    })?;
    tassert_eq!(idle.timeout.get(), timeout);

    cfg.send_msg(ClientMessage::SetExplicitSyncEnabled { enabled: false })?;
    tassert!(!run.state.explicit_sync_enabled.get());
    cfg.send_msg(ClientMessage::SetExplicitSyncEnabled { enabled: true })?;
    tassert!(run.state.explicit_sync_enabled.get());
    cfg.send_msg(ClientMessage::SetColorManagementEnabled { enabled: true })?;
    tassert!(run.state.color_management_enabled.get());
    cfg.send_msg(ClientMessage::SetColorManagementEnabled { enabled: false })?;
    tassert!(!run.state.color_management_enabled.get());
    cfg.send_msg(ClientMessage::SetSessionManagementEnabled { enabled: false })?;
    tassert!(!run.state.session_management_enabled.get());
    cfg.send_msg(ClientMessage::SetSessionManagementEnabled { enabled: true })?;
    tassert!(run.state.session_management_enabled.get());

    let float_above = || -> TestResult<bool> {
        Ok(tresponse!(
            cfg.reply(ClientMessage::GetFloatAboveFullscreen)?,
            GetFloatAboveFullscreen { above }
        ))
    };
    cfg.send_msg(ClientMessage::SetFloatAboveFullscreen { above: true })?;
    tassert!(float_above()?);
    cfg.send_msg(ClientMessage::SetFloatAboveFullscreen { above: false })?;
    tassert!(!float_above()?);

    let reuse = || -> TestResult<bool> {
        Ok(tresponse!(
            cfg.reply(ClientMessage::GetSplitReusesContainer)?,
            GetSplitReusesContainer { reuse }
        ))
    };
    let initial_reuse = reuse()?;
    cfg.send_msg(ClientMessage::SetSplitReusesContainer {
        reuse: !initial_reuse,
    })?;
    tassert_eq!(reuse()?, !initial_reuse);
    cfg.send_msg(ClientMessage::SetSplitReusesContainer {
        reuse: initial_reuse,
    })?;
    tassert_eq!(run.state.split_reuses_container.get(), initial_reuse);

    let mono_style = || -> TestResult<JcMonoStyle> {
        Ok(tresponse!(
            cfg.reply(ClientMessage::GetDefaultMonoStyle)?,
            GetDefaultMonoStyle { style }
        ))
    };
    tassert_eq!(mono_style()?, JcMonoStyle::Tabbed);
    cfg.set_default_mono_style(JcMonoStyle::Stacked)?;
    tassert_eq!(mono_style()?, JcMonoStyle::Stacked);
    tassert_eq!(
        run.state.default_mono_style.get(),
        ContainerMonoStyle::Stacked
    );
    cfg.set_default_mono_style(JcMonoStyle::Tabbed)?;

    let show_titles = || -> TestResult<bool> {
        Ok(tresponse!(
            cfg.reply(ClientMessage::GetShowTitles)?,
            GetShowTitles { show }
        ))
    };
    tassert!(show_titles()?);
    cfg.set_show_titles(false)?;
    tassert!(!show_titles()?);
    cfg.set_show_titles(true)?;
    tassert!(show_titles()?);

    let bar_position = || -> TestResult<JcBarPosition> {
        Ok(tresponse!(
            cfg.reply(ClientMessage::GetBarPosition)?,
            GetBarPosition { position }
        ))
    };
    tassert_eq!(bar_position()?, JcBarPosition::Top);
    cfg.set_bar_position(JcBarPosition::Bottom)?;
    tassert_eq!(bar_position()?, JcBarPosition::Bottom);
    tassert_eq!(run.state.theme.bar_position.get(), BarPosition::Bottom);
    cfg.set_bar_position(JcBarPosition::Top)?;
    tassert_eq!(bar_position()?, JcBarPosition::Top);

    cfg.send_msg(ClientMessage::SetShowFloatPinIcon { show: true })?;
    tassert!(run.state.show_pin_icon.get());
    cfg.send_msg(ClientMessage::SetShowFloatPinIcon { show: false })?;
    tassert!(!run.state.show_pin_icon.get());

    cfg.send_msg(ClientMessage::Run {
        prog: "true",
        args: vec![],
        env: vec![],
    })?;
    let fd = match uapi::eventfd(0, c::EFD_CLOEXEC) {
        Ok(fd) => fd,
        Err(e) => bail!("could not create an eventfd: {}", e),
    };
    cfg.send_msg(ClientMessage::Run2 {
        prog: "true",
        args: vec!["arg".to_string()],
        env: vec![("KEY".to_string(), "VAL".to_string())],
        fds: vec![(3, fd.unwrap())],
    })?;
    cfg.send_msg(ClientMessage::Run3 {
        prog: "true",
        args: vec![],
        env: vec![],
        fds: vec![],
        tag: Some("tag"),
    })?;

    cfg.send_msg(ClientMessage::SetEguiFonts {
        proportional: Some(vec!["sans-serif"]),
        monospace: Some(vec!["monospace"]),
    })?;
    cfg.send_msg(ClientMessage::SetEguiFonts {
        proportional: None,
        monospace: None,
    })?;

    cfg.send_msg(ClientMessage::SetLogLevel {
        level: LogLevel::Info,
    })?;

    Ok(())
}
