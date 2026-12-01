use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::ToplevelNodeBase;
use crate::tree::ToplevelThemeType;
use jay_config::_private::WindowThemeKind;
use jay_config::_private::ipc::ClientMessage;
use jay_config::theme::Color;
use jay_config::theme::JcContainerBorders;
use jay_config::theme::colors::*;
use jay_config::theme::sized::*;
use jay_config::window::Window;
use std::rc::Rc;
use std::time::Duration;

testcase!();

const ALL_COLORS: [Colorable; 16] = [
    UNFOCUSED_TITLE_BACKGROUND_COLOR,
    FOCUSED_TITLE_BACKGROUND_COLOR,
    FOCUSED_INACTIVE_TITLE_BACKGROUND_COLOR,
    BACKGROUND_COLOR,
    BAR_BACKGROUND_COLOR,
    SEPARATOR_COLOR,
    BORDER_COLOR,
    UNFOCUSED_TITLE_TEXT_COLOR,
    FOCUSED_TITLE_TEXT_COLOR,
    FOCUSED_INACTIVE_TITLE_TEXT_COLOR,
    BAR_STATUS_TEXT_COLOR,
    CAPTURED_UNFOCUSED_TITLE_BACKGROUND_COLOR,
    CAPTURED_FOCUSED_TITLE_BACKGROUND_COLOR,
    ATTENTION_REQUESTED_BACKGROUND_COLOR,
    HIGHLIGHT_COLOR,
    FOCUSED_BORDER_COLOR,
];

const WINDOW_THEME_COLORS: [Colorable; 10] = [
    UNFOCUSED_TITLE_BACKGROUND_COLOR,
    FOCUSED_TITLE_BACKGROUND_COLOR,
    FOCUSED_INACTIVE_TITLE_BACKGROUND_COLOR,
    UNFOCUSED_TITLE_TEXT_COLOR,
    FOCUSED_TITLE_TEXT_COLOR,
    FOCUSED_INACTIVE_TITLE_TEXT_COLOR,
    SEPARATOR_COLOR,
    BORDER_COLOR,
    FOCUSED_BORDER_COLOR,
    ATTENTION_REQUESTED_BACKGROUND_COLOR,
];

const UNKNOWN_COLOR: Colorable = Colorable(1000);
const UNKNOWN_SIZE: Resizable = Resizable(1000);

fn same_color(a: Color, b: Color) -> bool {
    let a = a.to_f32_premultiplied();
    let b = b.to_f32_premultiplied();
    a.iter().zip(b.iter()).all(|(a, b)| (a - b).abs() < 0.01)
}

fn get_color(run: &TestRun, colorable: Colorable) -> TestResult<Color> {
    Ok(cfg_reply!(
        run.cfg,
        ClientMessage::GetColor { colorable },
        GetColor { color }
    ))
}

fn get_size(run: &TestRun, sized: Resizable) -> TestResult<i32> {
    Ok(cfg_reply!(
        run.cfg,
        ClientMessage::GetSize { sized },
        GetSize { size }
    ))
}

fn get_font(run: &TestRun) -> TestResult<String> {
    Ok(cfg_reply!(
        run.cfg,
        ClientMessage::GetFont,
        GetFont { font }
    ))
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let red = Color::new(255, 0, 0);
    let green = Color::new(0, 255, 0);

    for colorable in ALL_COLORS {
        let default = get_color(&run, colorable)?;
        run.cfg.send(ClientMessage::SetColor {
            colorable,
            color: red,
        })?;
        tassert!(same_color(get_color(&run, colorable)?, red));
        run.cfg.send(ClientMessage::ResetColors)?;
        tassert!(same_color(get_color(&run, colorable)?, default));
    }
    run.cfg.send(ClientMessage::GetColor {
        colorable: UNKNOWN_COLOR,
    })?;
    tassert!(!run.cfg.has_pending_response());
    let bg = get_color(&run, BACKGROUND_COLOR)?;
    run.cfg.send(ClientMessage::SetColor {
        colorable: UNKNOWN_COLOR,
        color: red,
    })?;
    tassert!(same_color(get_color(&run, BACKGROUND_COLOR)?, bg));

    for (sized, default) in [
        (TITLE_HEIGHT, 17),
        (BORDER_WIDTH, 4),
        (BAR_HEIGHT, 17),
        (BAR_SEPARATOR_WIDTH, 1),
    ] {
        tassert_eq!(get_size(&run, sized)?, default);
        run.cfg.send(ClientMessage::SetSize { sized, size: 9 })?;
        tassert_eq!(get_size(&run, sized)?, 9);
        run.cfg.send(ClientMessage::SetSize { sized, size: -1 })?;
        tassert_eq!(get_size(&run, sized)?, 9);
        run.cfg.send(ClientMessage::SetSize { sized, size: 1001 })?;
        tassert_eq!(get_size(&run, sized)?, 9);
        run.cfg.send(ClientMessage::ResetSizes)?;
        tassert_eq!(get_size(&run, sized)?, default);
    }
    run.cfg.send(ClientMessage::GetSize {
        sized: UNKNOWN_SIZE,
    })?;
    tassert!(!run.cfg.has_pending_response());
    run.cfg.send(ClientMessage::SetSize {
        sized: UNKNOWN_SIZE,
        size: 1,
    })?;

    let default_font = get_font(&run)?;
    run.cfg.send(ClientMessage::SetFont { font: "sans 12" })?;
    tassert_eq!(get_font(&run)?, "sans 12");
    run.cfg
        .send(ClientMessage::SetBarFont { font: "serif 9" })?;
    run.cfg
        .send(ClientMessage::SetTitleFont { font: "mono 7" })?;
    tassert_eq!(
        run.state
            .theme
            .bar_font
            .get()
            .as_deref()
            .map(|f| f.to_string()),
        Some("serif 9".to_string()),
    );
    tassert_eq!(
        run.state
            .theme
            .title_font
            .get()
            .as_deref()
            .map(|f| f.to_string()),
        Some("mono 7".to_string()),
    );
    run.cfg.send(ClientMessage::ResetFont)?;
    tassert_eq!(get_font(&run)?, default_font);
    tassert!(run.state.theme.bar_font.get().is_none());
    tassert!(run.state.theme.title_font.get().is_none());

    let get_visualize = || -> TestResult<bool> {
        Ok(cfg_reply!(
            run.cfg,
            ClientMessage::GetVisualizeCompositing,
            GetVisualizeCompositing { visualize }
        ))
    };
    tassert!(!get_visualize()?);
    run.cfg
        .send(ClientMessage::SetVisualizeCompositing { visualize: true })?;
    tassert!(get_visualize()?);
    run.cfg
        .send(ClientMessage::SetVisualizeCompositing { visualize: false })?;
    tassert!(!get_visualize()?);

    let transactions = &run.state.tree.transactions;
    let configure_groups = &run.state.tree.configure_groups;
    let old_transaction_timeout = transactions.timeout_ns();
    let old_configure_timeout = configure_groups.timeout_ns();
    run.cfg.send(ClientMessage::SetTransactionTimeout {
        timeout: Duration::from_millis(123),
    })?;
    run.cfg.send(ClientMessage::SetConfigureTimeout {
        timeout: Duration::from_millis(456),
    })?;
    tassert_eq!(transactions.timeout_ns(), 123_000_000);
    tassert_eq!(configure_groups.timeout_ns(), 456_000_000);
    run.cfg.send(ClientMessage::SetTransactionTimeout {
        timeout: Duration::from_nanos(old_transaction_timeout),
    })?;
    run.cfg.send(ClientMessage::SetConfigureTimeout {
        timeout: Duration::from_nanos(old_configure_timeout),
    })?;
    tassert_eq!(transactions.timeout_ns(), old_transaction_timeout);
    tassert_eq!(configure_groups.timeout_ns(), old_configure_timeout);

    let get_borders = || -> TestResult<JcContainerBorders> {
        Ok(cfg_reply!(
            run.cfg,
            ClientMessage::GetContainerBorders,
            GetContainerBorders { borders }
        ))
    };
    tassert_eq!(get_borders()?, JcContainerBorders::Separators);
    run.cfg
        .set_container_borders(JcContainerBorders::FullSmart)?;
    tassert_eq!(get_borders()?, JcContainerBorders::FullSmart);
    run.cfg
        .set_container_borders(JcContainerBorders::Separators)?;
    tassert_eq!(get_borders()?, JcContainerBorders::Separators);

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    client.sync().await;
    let window = run.cfg.get_keyboard_window(ds.seat.id())?;
    const SELF: WindowThemeKind = WindowThemeKind::SelfTheme;
    let data = win.tl.server.tl_data();
    let self_theme = || data.theme(ToplevelThemeType::SelfTheme);

    tassert!(self_theme().is_none());
    run.cfg.send(ClientMessage::SetWindowThemeShowWindowIcons {
        window,
        kind: SELF,
        show: None,
    })?;
    tassert!(self_theme().is_none());
    run.cfg.reset_window_theme(window, SELF)?;
    tassert!(self_theme().is_none());

    run.cfg.send(ClientMessage::SetWindowThemeShowWindowIcons {
        window,
        kind: SELF,
        show: Some(false),
    })?;
    tassert_eq!(
        self_theme().map(|t| t.show_window_icons.get()),
        Some(Some(false)),
    );
    run.cfg.send(ClientMessage::SetWindowThemeShowWindowIcons {
        window,
        kind: SELF,
        show: None,
    })?;
    tassert_eq!(self_theme().map(|t| t.show_window_icons.get()), Some(None));

    for colorable in WINDOW_THEME_COLORS {
        tassert!(
            run.cfg
                .get_window_theme_color(window, SELF, colorable)?
                .is_none()
        );
        run.cfg
            .set_window_theme_color(window, SELF, colorable, Some(green))?;
        let Some(color) = run.cfg.get_window_theme_color(window, SELF, colorable)? else {
            bail!("window theme color is not set");
        };
        tassert!(same_color(color, green));
        run.cfg
            .set_window_theme_color(window, SELF, colorable, None)?;
        tassert!(
            run.cfg
                .get_window_theme_color(window, SELF, colorable)?
                .is_none()
        );
    }
    for colorable in [BACKGROUND_COLOR, HIGHLIGHT_COLOR, UNKNOWN_COLOR] {
        run.cfg
            .set_window_theme_color(window, SELF, colorable, Some(green))?;
        run.cfg.send(ClientMessage::GetWindowThemeColor {
            window,
            kind: SELF,
            colorable,
        })?;
        tassert!(!run.cfg.has_pending_response());
    }

    for sized in [TITLE_HEIGHT, BORDER_WIDTH] {
        run.cfg
            .set_window_theme_size(window, SELF, sized, Some(3))?;
        tassert_eq!(run.cfg.get_window_theme_size(window, SELF, sized)?, Some(3));
        run.cfg
            .set_window_theme_size(window, SELF, sized, Some(-1))?;
        tassert_eq!(run.cfg.get_window_theme_size(window, SELF, sized)?, Some(3));
        run.cfg.set_window_theme_size(window, SELF, sized, None)?;
        tassert_eq!(run.cfg.get_window_theme_size(window, SELF, sized)?, None);
    }

    let missing = Window(u64::MAX);
    run.cfg.send(ClientMessage::SetWindowThemeShowWindowIcons {
        window: missing,
        kind: SELF,
        show: Some(true),
    })?;
    run.cfg.send(ClientMessage::GetWindowThemeShowTitles {
        window: missing,
        kind: SELF,
    })?;
    tassert!(!run.cfg.has_pending_response());

    Ok(())
}
