use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use jay_config::logging::LogLevel;
use jay_config::theme::Color;
use jay_config::theme::colors::BORDER_COLOR;
use jay_config::theme::sized::BORDER_WIDTH;
use jay_config::xwayland::XScalingMode;
use std::rc::Rc;
use std::time::Duration;
use std::time::SystemTime;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let state = &run.state;

    tassert!(format!("{:?}", state).starts_with("State"));

    tassert!(state.xwayland.enabled.get());
    run.cfg.set_xwayland_enabled(false)?;
    tassert!(!state.xwayland.enabled.get());
    tassert!(state.xwayland.handler.borrow().is_none());
    state.start_xwayland();
    tassert!(state.xwayland.handler.borrow().is_none());
    run.cfg.set_xwayland_enabled(false)?;
    run.cfg.set_xwayland_enabled(true)?;
    tassert!(state.xwayland.enabled.get());
    tassert!(state.xwayland.handler.borrow().is_some());
    state.start_xwayland();
    tassert!(state.xwayland.handler.borrow().is_some());

    run.cfg.set_x_scaling_mode(XScalingMode::DOWNSCALED)?;
    tassert!(state.xwayland.use_wire_scale.get());
    tassert_eq!(state.xwayland.wire_scale.get(), Some(1));
    run.cfg.set_x_scaling_mode(XScalingMode::DOWNSCALED)?;
    run.cfg.set_x_scaling_mode(XScalingMode::DEFAULT)?;
    tassert!(!state.xwayland.use_wire_scale.get());
    tassert_eq!(state.xwayland.wire_scale.get(), None);

    run.cfg.set_color_management_enabled(true)?;
    tassert!(state.color_management_enabled.get());
    let ctx = state.render_ctx.get().unwrap();
    tassert_eq!(
        state.color_management_available(),
        ctx.supports_color_management()
    );
    run.cfg.set_color_management_enabled(false)?;
    tassert!(!state.color_management_available());

    let sm = state.session_management_enabled.get();
    run.cfg.set_session_management_enabled(!sm)?;
    tassert_eq!(state.session_management_enabled.get(), !sm);
    run.cfg.set_session_management_enabled(sm)?;
    tassert_eq!(state.session_management_enabled.get(), sm);

    run.cfg.set_middle_click_paste_enabled(false)?;
    tassert!(!state.enable_primary_selection.get());
    run.cfg.set_middle_click_paste_enabled(true)?;
    tassert!(state.enable_primary_selection.get());

    run.cfg.set_explicit_sync_enabled(false)?;
    tassert!(!state.explicit_sync_enabled.get());
    run.cfg.set_explicit_sync_enabled(true)?;
    tassert!(state.explicit_sync_enabled.get());

    tassert!(state.logger.is_none());
    run.cfg.set_log_level(LogLevel::Debug)?;
    let time = SystemTime::UNIX_EPOCH;
    run.cfg.clean_logs_older_than(time)?;
    tassert_eq!(state.clean_logs_older_than.get(), Some(time));
    state.perform_clean_logs_older_than();

    let red = Color::new(255, 0, 0);
    run.cfg.set_color(BORDER_COLOR, red)?;
    tassert!(state.theme.colors.border.set.get());
    run.cfg.reset_colors()?;
    tassert!(!state.theme.colors.border.set.get());

    let default_border_width = state.theme.sizes.border_width.get();
    run.cfg.set_size(BORDER_WIDTH, default_border_width + 3)?;
    tassert_eq!(
        state.theme.sizes.border_width.get(),
        default_border_width + 3
    );
    run.cfg.reset_sizes()?;
    tassert_eq!(state.theme.sizes.border_width.get(), default_border_width);
    tassert!(!state.theme.sizes.border_width.set.get());

    run.cfg.set_font("test font")?;
    tassert_eq!(state.theme.font.get().to_string(), "test font");
    run.cfg.set_bar_font("test bar font")?;
    tassert_eq!(
        state.theme.bar_font.get().map(|f| f.to_string()),
        Some("test bar font".to_string())
    );
    run.cfg.set_title_font("test title font")?;
    tassert_eq!(
        state.theme.title_font.get().map(|f| f.to_string()),
        Some("test title font".to_string())
    );
    run.cfg
        .set_egui_fonts(Some(vec!["proportional"]), Some(vec!["monospace"]))?;
    run.cfg.set_egui_fonts(None, None)?;
    run.cfg.reset_font()?;
    tassert_eq!(state.theme.font.get(), state.theme.default_font.clone());
    tassert!(state.theme.bar_font.get().is_none());
    tassert!(state.theme.title_font.get().is_none());

    run.cfg.set_ei_socket_enabled(true)?;
    tassert!(state.enable_ei_acceptor.get());
    run.cfg.set_ei_socket_enabled(false)?;
    tassert!(!state.enable_ei_acceptor.get());
    tassert!(state.ei_acceptor.is_none());

    run.cfg.set_visualize_compositing(true)?;
    tassert!(state.visualize_compositing.get());
    run.cfg.set_visualize_compositing(true)?;
    tassert!(state.visualize_compositing.get());
    run.cfg.set_visualize_compositing(false)?;
    tassert!(!state.visualize_compositing.get());

    let reuse = state.split_reuses_container.get();
    run.cfg.set_split_reuses_container(!reuse)?;
    tassert_eq!(state.split_reuses_container.get(), !reuse);
    run.cfg.set_split_reuses_container(reuse)?;

    run.cfg.set_ui_drag_enabled(false)?;
    tassert!(!state.ui_drag_threshold_reached((0, 0), (1000, 1000)));
    run.cfg.set_ui_drag_enabled(true)?;
    tassert!(state.ui_drag_threshold_reached((0, 0), (1000, 1000)));

    let timer = run.cfg.get_timer("state-settings")?;
    let before = state.now_nsec_bt();
    run.cfg
        .program_timer(timer, Some(Duration::from_secs(3600)), None)?;
    tassert!(state.now_nsec_bt() >= before);
    run.cfg.program_timer(timer, None, None)?;

    tassert!(state.cursor_user_group_hardware_cursor.is_some());
    run.cfg.set_use_hardware_cursor(ds.seat.id(), false)?;
    tassert!(state.cursor_user_group_hardware_cursor.is_none());
    run.cfg.set_use_hardware_cursor(ds.seat.id(), true)?;
    tassert!(state.cursor_user_group_hardware_cursor.is_some());

    Ok(())
}
