use crate::config::Action;
use crate::config::SimpleCommand;
use crate::config::context::Context;
use crate::config::extractor::Extractor;
use crate::config::extractor::ExtractorError;
use crate::config::extractor::arr;
use crate::config::extractor::bol;
use crate::config::extractor::int;
use crate::config::extractor::n32;
use crate::config::extractor::opt;
use crate::config::extractor::recover;
use crate::config::extractor::s32;
use crate::config::extractor::str;
use crate::config::extractor::val;
use crate::config::parser::DataType;
use crate::config::parser::ParseResult;
use crate::config::parser::Parser;
use crate::config::parser::UnexpectedDataType;
use crate::config::parsers::StringParser;
use crate::config::parsers::StringParserError;
use crate::config::parsers::connector::ConnectorParser;
use crate::config::parsers::connector::ConnectorParserError;
use crate::config::parsers::drm_device::DrmDeviceParser;
use crate::config::parsers::drm_device::DrmDeviceParserError;
use crate::config::parsers::drm_device_match::DrmDeviceMatchParser;
use crate::config::parsers::drm_device_match::DrmDeviceMatchParserError;
use crate::config::parsers::env::EnvParser;
use crate::config::parsers::env::EnvParserError;
use crate::config::parsers::exec::ExecParser;
use crate::config::parsers::exec::ExecParserError;
use crate::config::parsers::fallback_output_mode::FallbackOutputModeParser;
use crate::config::parsers::fallback_output_mode::FallbackOutputModeParserError;
use crate::config::parsers::gfx_api::GfxApiParser;
use crate::config::parsers::gfx_api::GfxApiParserError;
use crate::config::parsers::idle::IdleParser;
use crate::config::parsers::idle::IdleParserError;
use crate::config::parsers::input::InputParser;
use crate::config::parsers::input::InputParserError;
use crate::config::parsers::keymap::KeymapParser;
use crate::config::parsers::keymap::KeymapParserError;
use crate::config::parsers::log_level::LogLevelParser;
use crate::config::parsers::log_level::LogLevelParserError;
use crate::config::parsers::mark_id::MarkIdParser;
use crate::config::parsers::mark_id::MarkIdParserError;
use crate::config::parsers::output::OutputParser;
use crate::config::parsers::output::OutputParserError;
use crate::config::parsers::output_match::OutputMatchParser;
use crate::config::parsers::output_match::OutputMatchParserError;
use crate::config::parsers::repeat_rate::RepeatRateParser;
use crate::config::parsers::repeat_rate::RepeatRateParserError;
use crate::config::parsers::status::StatusParser;
use crate::config::parsers::status::StatusParserError;
use crate::config::parsers::theme::ThemeParser;
use crate::config::parsers::theme::ThemeParserError;
use crate::config::parsers::theme::WindowThemeParser;
use crate::config::parsers::warp_target::WarpTargetParser;
use crate::config::parsers::warp_target::WarpTargetParserError;
use crate::config::parsers::workspace::WorkspaceType;
use crate::config::spanned::SpannedErrorExt;
use crate::toml::toml_span::DespanExt;
use crate::toml::toml_span::Span;
use crate::toml::toml_span::Spanned;
use crate::toml::toml_span::SpannedExt;
use crate::toml::toml_value::Value;
use indexmap::IndexMap;
use jay_config::Axis::Horizontal;
use jay_config::Axis::Vertical;
use jay_config::ContainerTarget;
use jay_config::ContainerTarget::Auto;
use jay_config::ContainerTarget::Itself;
use jay_config::ContainerTarget::Parent;
use jay_config::Direction;
use jay_config::RelativeAxis::Major;
use jay_config::RelativeAxis::Minor;
use jay_config::input::LayerDirection;
use jay_config::input::Timeline;
use jay_config::input::WarpTarget;
use jay_config::window::MonoStyle;
use std::rc::Rc;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ActionParserError {
    #[error(transparent)]
    Expected(#[from] UnexpectedDataType),
    #[error(transparent)]
    StringParser(#[from] StringParserError),
    #[error("Unknown type {0}")]
    UnknownType(String),
    #[error("Unknown simple action {0}")]
    UnknownSimpleAction(String),
    #[error(transparent)]
    Extract(#[from] ExtractorError),
    #[error("Could not parse the exec action")]
    Exec(#[source] ExecParserError),
    #[error("Could not parse the configure-connector action")]
    ConfigureConnector(#[source] ConnectorParserError),
    #[error("Could not parse the configure-input action")]
    ConfigureInput(#[source] InputParserError),
    #[error("Could not parse the configure-output action")]
    ConfigureOutput(#[source] OutputParserError),
    #[error("Could not parse the environment variables")]
    Env(#[source] EnvParserError),
    #[error("Could not parse a set-keymap action")]
    SetKeymap(#[source] KeymapParserError),
    #[error("Could not parse a set-status action")]
    Status(#[source] StatusParserError),
    #[error("Could not parse a set-theme action")]
    Theme(#[source] ThemeParserError),
    #[error("Could not parse a set-window-theme action")]
    WindowTheme(#[source] ThemeParserError),
    #[error("Could not parse a set-container-theme action")]
    ContainerTheme(#[source] ThemeParserError),
    #[error("Could not parse a set-log-level action")]
    SetLogLevel(#[source] LogLevelParserError),
    #[error("Could not parse a set-gfx-api action")]
    GfxApi(#[source] GfxApiParserError),
    #[error("Could not parse a warp-mouse-to-focus action")]
    WarpTarget(#[source] WarpTargetParserError),
    #[error("Could not parse a configure-drm-device action")]
    DrmDevice(#[source] DrmDeviceParserError),
    #[error("Could not parse a set-render-device action")]
    SetRenderDevice(#[source] DrmDeviceMatchParserError),
    #[error("Could not parse a configure-idle action")]
    ConfigureIdle(#[source] IdleParserError),
    #[error("Could not parse a move-to-output action")]
    MoveToOutput(#[source] OutputMatchParserError),
    #[error("Could not parse a set-repeat-rate action")]
    RepeatRate(#[source] RepeatRateParserError),
    #[error("Could not parse a create-mark action")]
    CreateMark(#[source] MarkIdParserError),
    #[error("Could not parse a jump-to-mark action")]
    JumpToMark(#[source] MarkIdParserError),
    #[error("Could not parse a copy-mark action")]
    CopyMark(#[source] MarkIdParserError),
    #[error("Could not parse a show-workspace action")]
    ShowWorkspace(#[source] ShowWorkspaceError),
    #[error("Could not parse a show-overlay action")]
    ShowOverlay(#[source] ShowWorkspaceError),
    #[error("Could not parse a toggle-overlay action")]
    ToggleOverlay(#[source] ShowWorkspaceError),
    #[error("Unknown direction {0}")]
    UnknownDirection(String),
    #[error("Exactly one of `output` or `direction` must be specified")]
    OutputAndDirectionMutuallyExclusive,
    #[error(
        "Invalid global-shortcut action `{0}`; expected `global-shortcut:<app_id>:<shortcut_id>`"
    )]
    InvalidGlobalShortcut(String),
}

#[derive(Debug, Error)]
pub enum ShowWorkspaceError {
    #[error(transparent)]
    OutputMatchParser(OutputMatchParserError),
    #[error(transparent)]
    FallbackOutputModeParser(FallbackOutputModeParserError),
}

pub struct ActionParser<'a, 'b, 'c>(pub &'a Context<'b, 'c>);

impl ActionParser<'_, '_, '_> {
    fn parse_simple_cmd(&self, span: Span, string: &str) -> ParseResult<Self> {
        use crate::config::SimpleCommand::*;
        use jay_config::Direction::*;
        if let Some(name) = string.strip_prefix("$") {
            return Ok(Action::NamedAction {
                name: name.to_string(),
            });
        }
        let cmd = match string {
            "focus-left" => Focus(Left),
            "focus-down" => Focus(Down),
            "focus-up" => Focus(Up),
            "focus-right" => Focus(Right),
            "move-left" => Move(Left),
            "move-down" => Move(Down),
            "move-up" => Move(Up),
            "move-right" => Move(Right),
            "split-horizontal" => Split(Horizontal),
            "split-vertical" => Split(Vertical),
            "split-major" => SplitRelative(Major),
            "split-minor" => SplitRelative(Minor),
            "toggle-split" => ToggleSplit(Parent),
            "tile-horizontal" => SetSplit(Parent, Horizontal),
            "tile-vertical" => SetSplit(Parent, Vertical),
            "tile-major" => SetSplitRelative(Parent, Major),
            "tile-minor" => SetSplitRelative(Parent, Minor),
            "toggle-mono" => ToggleMono(Parent),
            "show-single" => SetMono(Parent, true),
            "show-all" => SetMono(Parent, false),
            "toggle-mono-style" => ToggleMonoStyle(Parent),
            "mono-tabbed" => SetMonoStyle(Parent, MonoStyle::Tabbed),
            "mono-stacked" => SetMonoStyle(Parent, MonoStyle::Stacked),
            "toggle-fullscreen" => ToggleFullscreen,
            "enter-fullscreen" => SetFullscreen(true),
            "exit-fullscreen" => SetFullscreen(false),
            "focus-parent" => FocusParent,
            "close" => Close,
            "disable-pointer-constraint" => DisablePointerConstraint,
            "toggle-floating" => ToggleFloating,
            "float" => SetFloating(true),
            "tile" => SetFloating(false),
            "quit" => Quit,
            "reload-config-toml" => ReloadConfigToml,
            "reload-config-so" => ReloadConfigSo,
            "none" => None,
            "forward" => Forward(true),
            "consume" => Forward(false),
            "enable-window-management" => EnableWindowManagement(true),
            "disable-window-management" => EnableWindowManagement(false),
            "enable-float-above-fullscreen" => SetFloatAboveFullscreen(true),
            "disable-float-above-fullscreen" => SetFloatAboveFullscreen(false),
            "toggle-float-above-fullscreen" => ToggleFloatAboveFullscreen,
            "pin-float" => SetFloatPinned(true),
            "unpin-float" => SetFloatPinned(false),
            "toggle-float-pinned" => ToggleFloatPinned,
            "kill-client" => KillClient,
            "show-bar" => ShowBar(true),
            "hide-bar" => ShowBar(false),
            "toggle-bar" => ToggleBar,
            "show-titles" => ShowTitles(true),
            "hide-titles" => ShowTitles(false),
            "toggle-titles" => ToggleTitles,
            "focus-prev" => FocusHistory(Timeline::Older),
            "focus-next" => FocusHistory(Timeline::Newer),
            "focus-below" => FocusLayerRel(LayerDirection::Below),
            "focus-above" => FocusLayerRel(LayerDirection::Above),
            "focus-tiles" => FocusTiles,
            "create-mark" => CreateMark,
            "jump-to-mark" => JumpToMark,
            "clear-modes" => PopMode(false),
            "pop-mode" => PopMode(true),
            "enable-simple-im" => EnableSimpleIm(true),
            "disable-simple-im" => EnableSimpleIm(false),
            "toggle-simple-im-enabled" => ToggleSimpleImEnabled,
            "reload-simple-im" => ReloadSimpleIm,
            "enable-unicode-input" => EnableUnicodeInput,
            "open-control-center" => OpenControlCenter,
            "warp-mouse-to-focus" => WarpMouseToFocus(WarpTarget::Window),
            "hide-overlays" => HideOverlays,
            "enable-visualize-compositing" => SetVisualizeCompositing(true),
            "disable-visualize-compositing" => SetVisualizeCompositing(false),
            "toggle-visualize-compositing" => ToggleVisualizeCompositing,
            "enable-split-reuses-container" => SetSplitReusesContainer(true),
            "disable-split-reuses-container" => SetSplitReusesContainer(false),
            "toggle-split-reuses-container" => ToggleSplitReusesContainer,
            "reset-window-theme" => ResetWindowTheme,
            _ => {
                return Err(
                    ActionParserError::UnknownSimpleAction(string.to_string()).spanned(span)
                );
            }
        };
        Ok(Action::SimpleCommand { cmd })
    }

    fn parse_container_target(
        &mut self,
        ext: &mut Extractor<'_, '_, '_>,
    ) -> Result<ContainerTarget, Spanned<ActionParserError>> {
        let target = ext.extract(recover(opt(str("target"))))?;
        let mut container_target = Parent;
        if let Some(target) = target {
            match target.value {
                "parent" => container_target = Parent,
                "self" => container_target = Itself,
                "auto" => container_target = Auto,
                _ => log::error!("Unknown target: {}", self.0.error3(target.span)),
            }
        }
        Ok(container_target)
    }

    fn parse_targeted(
        &mut self,
        ext: &mut Extractor<'_, '_, '_>,
        f: impl FnOnce(ContainerTarget) -> SimpleCommand,
    ) -> ParseResult<Self> {
        let container_target = self.parse_container_target(ext)?;
        Ok(Action::SimpleCommand {
            cmd: f(container_target),
        })
    }

    fn parse_set_window_theme(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let theme = ext
            .extract(val("theme"))?
            .parse_map(&mut WindowThemeParser {
                cx: self.0,
                container: false,
            })
            .map_spanned_err(ActionParserError::WindowTheme)?;
        Ok(Action::SetWindowTheme {
            theme: Box::new(theme),
        })
    }

    fn parse_set_container_theme(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let target = self.parse_container_target(ext)?;
        let theme = ext
            .extract(val("theme"))?
            .parse_map(&mut WindowThemeParser {
                cx: self.0,
                container: true,
            })
            .map_spanned_err(ActionParserError::ContainerTheme)?;
        Ok(Action::SetContainerTheme {
            target,
            theme: Box::new(theme),
        })
    }

    fn parse_reset_container_theme(
        &mut self,
        ext: &mut Extractor<'_, '_, '_>,
    ) -> ParseResult<Self> {
        let target = self.parse_container_target(ext)?;
        Ok(Action::ResetContainerTheme { target })
    }

    fn parse_multi(&mut self, _span: Span, array: &[Spanned<Value>]) -> ParseResult<Self> {
        let mut actions = vec![];
        for el in array {
            actions.push(el.parse(self)?);
        }
        Ok(Action::Multi { actions })
    }

    fn parse_exec(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let exec = ext
            .extract(val("exec"))?
            .parse_map(&mut ExecParser(self.0))
            .map_spanned_err(ActionParserError::Exec)?;
        Ok(Action::Exec { exec })
    }

    fn parse_switch_to_vt(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let num = ext.extract(n32("num"))?.value;
        Ok(Action::SwitchToVt { num })
    }

    fn parse_show_workspace_(
        &mut self,
        ext: &mut Extractor<'_, '_, '_>,
        map_err: &dyn Fn(ShowWorkspaceError) -> ActionParserError,
        defaults: ShowWorkspaceDefaults,
    ) -> ParseResult<Self> {
        let ShowWorkspaceDefaults {
            mut move_to_output,
            mut toggle,
            ty,
        } = defaults;
        let (name, output, fallback_output_mode, focus) = ext.extract((
            str("name"),
            opt(val("output")),
            opt(val("fallback-output-mode")),
            opt(bol("focus")),
        ))?;
        if move_to_output.is_none() {
            move_to_output = ext.extract(opt(bol("move-to-output")))?.despan();
        }
        if toggle.is_none() {
            toggle = ext.extract(opt(bol("toggle")))?.despan();
        }
        let ws = self.0.get_workspace_slot(name.value);
        if let Some(ty) = ty {
            ws.implicit_ty.set(ty);
        }
        let output = output
            .map(|o| {
                o.parse_map(&mut OutputMatchParser(self.0))
                    .map_spanned_err(ShowWorkspaceError::OutputMatchParser)
                    .map_spanned_err(map_err)
            })
            .transpose()?
            .map(Rc::new);
        let fallback_output_mode = fallback_output_mode
            .map(|o| {
                o.parse(&mut FallbackOutputModeParser)
                    .map_spanned_err(ShowWorkspaceError::FallbackOutputModeParser)
                    .map_spanned_err(map_err)
            })
            .transpose()?;
        if let Some(v) = &output {
            *ws.implicit_output.borrow_mut() = Some(v.clone());
        }
        Ok(Action::ShowWorkspace {
            ws,
            output,
            move_to_output,
            fallback_output_mode,
            focus: focus.despan(),
            toggle,
        })
    }

    fn parse_show_workspace(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let def = ShowWorkspaceDefaults {
            move_to_output: None,
            toggle: None,
            ty: None,
        };
        self.parse_show_workspace_(ext, &ActionParserError::ShowWorkspace, def)
    }

    fn parse_show_overlay(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let def = ShowWorkspaceDefaults {
            move_to_output: Some(true),
            toggle: Some(false),
            ty: Some(WorkspaceType::Overlay),
        };
        self.parse_show_workspace_(ext, &ActionParserError::ShowOverlay, def)
    }

    fn parse_toggle_overlay(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let def = ShowWorkspaceDefaults {
            move_to_output: Some(false),
            toggle: Some(true),
            ty: Some(WorkspaceType::Overlay),
        };
        self.parse_show_workspace_(ext, &ActionParserError::ToggleOverlay, def)
    }

    fn parse_move_to_workspace(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let name = ext.extract(str("name"))?.value;
        let ws = self.0.get_workspace_slot(name);
        Ok(Action::MoveToWorkspace { ws })
    }

    fn parse_configure_connector(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let con = ext
            .extract(val("connector"))?
            .parse_map(&mut ConnectorParser(self.0))
            .map_spanned_err(ActionParserError::ConfigureConnector)?;
        Ok(Action::ConfigureConnector { con })
    }

    fn parse_configure_input(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let input = ext
            .extract(val("input"))?
            .parse_map(&mut InputParser {
                cx: self.0,
                is_inputs_array: false,
            })
            .map_spanned_err(ActionParserError::ConfigureInput)?;
        Ok(Action::ConfigureInput {
            input: Box::new(input),
        })
    }

    fn parse_configure_idle(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let idle = ext
            .extract(val("idle"))?
            .parse_map(&mut IdleParser(self.0))
            .map_spanned_err(ActionParserError::ConfigureIdle)?;
        Ok(Action::ConfigureIdle {
            idle: idle.timeout,
            grace_period: idle.grace_period,
            fade_period: idle.fade_period,
        })
    }

    fn parse_configure_output(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let out = ext
            .extract(val("output"))?
            .parse_map(&mut OutputParser {
                cx: self.0,
                name_ok: false,
            })
            .map_spanned_err(ActionParserError::ConfigureOutput)?;
        Ok(Action::ConfigureOutput { out })
    }

    fn parse_set_env(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let env = ext
            .extract(val("env"))?
            .parse_map(&mut EnvParser)
            .map_spanned_err(ActionParserError::Env)?;
        Ok(Action::SetEnv { env })
    }

    fn parse_unset_env(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        struct P;
        impl Parser for P {
            type Value = Vec<String>;
            type Error = ActionParserError;
            const EXPECTED: &'static [DataType] = &[DataType::Array, DataType::String];

            fn parse_string(&mut self, _span: Span, string: &str) -> ParseResult<Self> {
                Ok(vec![string.to_string()])
            }

            fn parse_array(&mut self, _span: Span, array: &[Spanned<Value>]) -> ParseResult<Self> {
                let mut res = vec![];
                for v in array {
                    res.push(v.parse_map(&mut StringParser)?);
                }
                Ok(res)
            }
        }
        let env = ext.extract(val("env"))?.parse_map(&mut P)?;
        Ok(Action::UnsetEnv { env })
    }

    fn parse_set_keymap(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let map = ext
            .extract(val("map"))?
            .parse_map(&mut KeymapParser {
                cx: self.0,
                definition: false,
            })
            .map_spanned_err(ActionParserError::SetKeymap)?;
        Ok(Action::SetKeymap { map })
    }

    fn parse_set_status(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let status = match ext.extract(opt(val("status")))? {
            None => None,
            Some(v) => Some(
                v.parse_map(&mut StatusParser(self.0))
                    .map_spanned_err(ActionParserError::Status)?,
            ),
        };
        Ok(Action::SetStatus { status })
    }

    fn parse_set_theme(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let theme = ext
            .extract(val("theme"))?
            .parse_map(&mut ThemeParser(self.0))
            .map_spanned_err(ActionParserError::Theme)?;
        Ok(Action::SetTheme {
            theme: Box::new(theme),
        })
    }

    fn parse_set_log_level(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let level = ext
            .extract(val("level"))?
            .parse_map(&mut LogLevelParser)
            .map_spanned_err(ActionParserError::SetLogLevel)?;
        Ok(Action::SetLogLevel { level })
    }

    fn parse_warp_mouse_to_focus(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let mut target = WarpTarget::Window;
        if let Some(value) = ext.extract(opt(val("target")))? {
            target = value
                .parse(&mut WarpTargetParser)
                .map_spanned_err(ActionParserError::WarpTarget)?;
        }
        Ok(Action::SimpleCommand {
            cmd: SimpleCommand::WarpMouseToFocus(target),
        })
    }

    fn parse_set_gfx_api(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let api = ext
            .extract(val("api"))?
            .parse_map(&mut GfxApiParser)
            .map_spanned_err(ActionParserError::GfxApi)?;
        Ok(Action::SetGfxApi { api })
    }

    fn parse_set_render_device(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let dev = ext
            .extract(val("dev"))?
            .parse_map(&mut DrmDeviceMatchParser(self.0))
            .map_spanned_err(ActionParserError::SetRenderDevice)?;
        Ok(Action::SetRenderDevice { dev: Box::new(dev) })
    }

    fn parse_configure_direct_scanout(
        &mut self,
        ext: &mut Extractor<'_, '_, '_>,
    ) -> ParseResult<Self> {
        let enabled = ext.extract(bol("enabled"))?.value;
        Ok(Action::ConfigureDirectScanout { enabled })
    }

    fn parse_configure_drm_device(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let dev = ext
            .extract(val("dev"))?
            .parse_map(&mut DrmDeviceParser {
                cx: self.0,
                name_ok: false,
            })
            .map_spanned_err(ActionParserError::DrmDevice)?;
        Ok(Action::ConfigureDrmDevice { dev })
    }

    fn parse_direction(v: Spanned<&str>) -> Result<Direction, Spanned<ActionParserError>> {
        use Direction::*;
        match v.value {
            "left" => Ok(Left),
            "right" => Ok(Right),
            "up" => Ok(Up),
            "down" => Ok(Down),
            _ => Err(ActionParserError::UnknownDirection(v.value.to_string()).spanned(v.span)),
        }
    }

    fn parse_move_to_output(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let (ws, output_val, direction_val) = ext.extract((
            opt(str("workspace")),
            opt(val("output")),
            opt(str("direction")),
        ))?;

        // Validate that exactly one of output or direction is specified
        if output_val.is_some() == direction_val.is_some() {
            return Err(ActionParserError::OutputAndDirectionMutuallyExclusive.spanned(ext.span()));
        }

        let output = output_val
            .map(|v| {
                v.parse(&mut OutputMatchParser(self.0))
                    .map_spanned_err(ActionParserError::MoveToOutput)
            })
            .transpose()?;
        let direction = direction_val.map(Self::parse_direction).transpose()?;
        Ok(Action::MoveToOutput {
            workspace: ws.despan().map(|ws| self.0.get_workspace_slot(ws)),
            output,
            direction,
        })
    }

    fn parse_set_repeat_rate(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let rate = ext
            .extract(val("rate"))?
            .parse_map(&mut RepeatRateParser(self.0))
            .map_spanned_err(ActionParserError::RepeatRate)?;
        Ok(Action::SetRepeatRate { rate })
    }

    fn parse_undefine_action(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let (name,) = ext.extract((str("name"),))?;
        Ok(Action::UndefineAction {
            name: name.value.to_string(),
        })
    }

    fn parse_define_action(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let (
            name, //
            action,
        ) = ext.extract((
            str("name"), //
            val("action"),
        ))?;
        Ok(Action::DefineAction {
            name: name.value.to_string(),
            action: Box::new(action.parse(&mut ActionParser(self.0))?),
        })
    }

    fn parse_named_action(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let (name,) = ext.extract((str("name"),))?;
        Ok(Action::NamedAction {
            name: name.value.to_string(),
        })
    }

    fn parse_create_mark(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let (id,) = ext.extract((opt(val("id")),))?;
        let Some(id) = id else {
            return Ok(Action::SimpleCommand {
                cmd: SimpleCommand::CreateMark,
            });
        };
        let id = id
            .parse(&mut MarkIdParser(self.0))
            .map_spanned_err(ActionParserError::CreateMark)?;
        Ok(Action::CreateMark(id))
    }

    fn parse_jump_to_mark(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let (id,) = ext.extract((opt(val("id")),))?;
        let Some(id) = id else {
            return Ok(Action::SimpleCommand {
                cmd: SimpleCommand::JumpToMark,
            });
        };
        let id = id
            .parse(&mut MarkIdParser(self.0))
            .map_spanned_err(ActionParserError::JumpToMark)?;
        Ok(Action::JumpToMark(id))
    }

    fn parse_copy_mark(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let (
            src, //
            dst,
        ) = ext.extract((
            val("src"), //
            val("dst"),
        ))?;
        let src = src
            .parse(&mut MarkIdParser(self.0))
            .map_spanned_err(ActionParserError::CopyMark)?;
        let dst = dst
            .parse(&mut MarkIdParser(self.0))
            .map_spanned_err(ActionParserError::CopyMark)?;
        Ok(Action::CopyMark(src, dst))
    }

    fn parse_push_mode(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let (name,) = ext.extract((str("name"),))?;
        Ok(Action::SetMode {
            name: name.value.to_string(),
            latch: false,
        })
    }

    fn parse_latch_mode(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let (name,) = ext.extract((str("name"),))?;
        Ok(Action::SetMode {
            name: name.value.to_string(),
            latch: true,
        })
    }

    fn parse_create_virtual_output(
        &mut self,
        ext: &mut Extractor<'_, '_, '_>,
    ) -> ParseResult<Self> {
        let (name,) = ext.extract((str("name"),))?;
        Ok(Action::CreateVirtualOutput {
            name: name.value.to_string(),
        })
    }

    fn parse_remove_virtual_output(
        &mut self,
        ext: &mut Extractor<'_, '_, '_>,
    ) -> ParseResult<Self> {
        let (name,) = ext.extract((str("name"),))?;
        Ok(Action::RemoveVirtualOutput {
            name: name.value.to_string(),
        })
    }

    fn parse_resize(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let (dx1, dy1, dx2, dy2) = ext.extract((
            opt(s32("dx1")),
            opt(s32("dy1")),
            opt(s32("dx2")),
            opt(s32("dy2")),
        ))?;
        Ok(Action::Resize {
            dx1: dx1.despan().unwrap_or(0),
            dy1: dy1.despan().unwrap_or(0),
            dx2: dx2.despan().unwrap_or(0),
            dy2: dy2.despan().unwrap_or(0),
        })
    }

    fn parse_hide_overlay(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let (name,) = ext.extract((str("name"),))?;
        let ws = self.0.get_workspace_slot(name.value);
        Ok(Action::HideOverlay { ws })
    }

    fn parse_adj_counter(
        &mut self,
        ext: &mut Extractor<'_, '_, '_>,
        dec: bool,
    ) -> ParseResult<Self> {
        let (
            name, //
            delta,
        ) = ext.extract((
            str("name"), //
            opt(int("delta")),
        ))?;
        let counter = self.0.get_counter_slot(name.value);
        let mut delta = delta.despan().unwrap_or(1);
        if dec {
            delta = delta.wrapping_neg();
        }
        Ok(Action::AdjCounter { counter, delta })
    }

    fn parse_set_counter(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let (
            name, //
            value,
        ) = ext.extract((
            str("name"), //
            int("value"),
        ))?;
        let counter = self.0.get_counter_slot(name.value);
        Ok(Action::SetCounter {
            counter,
            value: value.value,
        })
    }

    fn parse_global_shortcut(&mut self, ext: &mut Extractor<'_, '_, '_>) -> ParseResult<Self> {
        let (
            app_id, //
            shortcut_id,
        ) = ext.extract((
            str("app-id"), //
            str("shortcut-id"),
        ))?;
        Ok(Action::GlobalShortcut {
            app_id: app_id.value.to_string(),
            shortcut_id: shortcut_id.value.to_string(),
        })
    }
}

struct ShowWorkspaceDefaults {
    move_to_output: Option<bool>,
    toggle: Option<bool>,
    ty: Option<WorkspaceType>,
}

impl Parser for ActionParser<'_, '_, '_> {
    type Value = Action;
    type Error = ActionParserError;
    const EXPECTED: &'static [DataType] = &[DataType::String, DataType::Array, DataType::Table];

    fn parse_string(&mut self, span: Span, string: &str) -> ParseResult<Self> {
        if let Some(rest) = string.strip_prefix("global-shortcut:") {
            let Some((app_id, shortcut_id)) = rest.split_once(':') else {
                return Err(
                    ActionParserError::InvalidGlobalShortcut(string.to_string()).spanned(span)
                );
            };
            if shortcut_id.is_empty() {
                return Err(
                    ActionParserError::InvalidGlobalShortcut(string.to_string()).spanned(span)
                );
            }
            return Ok(Action::GlobalShortcut {
                app_id: app_id.to_string(),
                shortcut_id: shortcut_id.to_string(),
            });
        }
        self.parse_simple_cmd(span, string)
    }

    fn parse_array(&mut self, span: Span, array: &[Spanned<Value>]) -> ParseResult<Self> {
        self.parse_multi(span, array)
    }

    fn parse_table(
        &mut self,
        span: Span,
        table: &IndexMap<Spanned<String>, Spanned<Value>>,
    ) -> ParseResult<Self> {
        let mut ext = Extractor::new(self.0, span, table);
        let ty = ext.extract_or_ignore(str("type"))?;
        let res = match ty.value {
            "simple" => {
                let cmd = ext.extract(str("cmd"))?;
                self.parse_simple_cmd(cmd.span, cmd.value)
            }
            "multi" => {
                let actions = ext.extract(arr("actions"))?;
                self.parse_multi(actions.span, actions.value)
            }
            "exec" => self.parse_exec(&mut ext),
            "switch-to-vt" => self.parse_switch_to_vt(&mut ext),
            "show-workspace" => self.parse_show_workspace(&mut ext),
            "move-to-workspace" => self.parse_move_to_workspace(&mut ext),
            "configure-connector" => self.parse_configure_connector(&mut ext),
            "configure-input" => self.parse_configure_input(&mut ext),
            "configure-output" => self.parse_configure_output(&mut ext),
            "set-env" => self.parse_set_env(&mut ext),
            "unset-env" => self.parse_unset_env(&mut ext),
            "set-keymap" => self.parse_set_keymap(&mut ext),
            "set-status" => self.parse_set_status(&mut ext),
            "set-theme" => self.parse_set_theme(&mut ext),
            "set-log-level" => self.parse_set_log_level(&mut ext),
            "set-gfx-api" => self.parse_set_gfx_api(&mut ext),
            "configure-direct-scanout" => self.parse_configure_direct_scanout(&mut ext),
            "configure-drm-device" => self.parse_configure_drm_device(&mut ext),
            "set-render-device" => self.parse_set_render_device(&mut ext),
            "configure-idle" => self.parse_configure_idle(&mut ext),
            "move-to-output" => self.parse_move_to_output(&mut ext),
            "set-repeat-rate" => self.parse_set_repeat_rate(&mut ext),
            "define-action" => self.parse_define_action(&mut ext),
            "undefine-action" => self.parse_undefine_action(&mut ext),
            "named" => self.parse_named_action(&mut ext),
            "create-mark" => self.parse_create_mark(&mut ext),
            "jump-to-mark" => self.parse_jump_to_mark(&mut ext),
            "copy-mark" => self.parse_copy_mark(&mut ext),
            "push-mode" => self.parse_push_mode(&mut ext),
            "latch-mode" => self.parse_latch_mode(&mut ext),
            "create-virtual-output" => self.parse_create_virtual_output(&mut ext),
            "remove-virtual-output" => self.parse_remove_virtual_output(&mut ext),
            "resize" => self.parse_resize(&mut ext),
            "hide-overlay" => self.parse_hide_overlay(&mut ext),
            "toggle-split" => self.parse_targeted(&mut ext, SimpleCommand::ToggleSplit),
            "tile-horizontal" => {
                self.parse_targeted(&mut ext, |t| SimpleCommand::SetSplit(t, Horizontal))
            }
            "tile-vertical" => {
                self.parse_targeted(&mut ext, |t| SimpleCommand::SetSplit(t, Vertical))
            }
            "tile-major" => {
                self.parse_targeted(&mut ext, |t| SimpleCommand::SetSplitRelative(t, Major))
            }
            "tile-minor" => {
                self.parse_targeted(&mut ext, |t| SimpleCommand::SetSplitRelative(t, Minor))
            }
            "toggle-mono" => self.parse_targeted(&mut ext, SimpleCommand::ToggleMono),
            "show-single" => self.parse_targeted(&mut ext, |t| SimpleCommand::SetMono(t, true)),
            "show-all" => self.parse_targeted(&mut ext, |t| SimpleCommand::SetMono(t, false)),
            "toggle-mono-style" => self.parse_targeted(&mut ext, SimpleCommand::ToggleMonoStyle),
            "mono-tabbed" => self.parse_targeted(&mut ext, |t| {
                SimpleCommand::SetMonoStyle(t, MonoStyle::Tabbed)
            }),
            "mono-stacked" => self.parse_targeted(&mut ext, |t| {
                SimpleCommand::SetMonoStyle(t, MonoStyle::Stacked)
            }),
            "show-overlay" => self.parse_show_overlay(&mut ext),
            "toggle-overlay" => self.parse_toggle_overlay(&mut ext),
            "inc-counter" => self.parse_adj_counter(&mut ext, false),
            "dec-counter" => self.parse_adj_counter(&mut ext, true),
            "set-counter" => self.parse_set_counter(&mut ext),
            "set-window-theme" => self.parse_set_window_theme(&mut ext),
            "set-container-theme" => self.parse_set_container_theme(&mut ext),
            "reset-container-theme" => self.parse_reset_container_theme(&mut ext),
            "warp-mouse-to-focus" => self.parse_warp_mouse_to_focus(&mut ext),
            "global-shortcut" => self.parse_global_shortcut(&mut ext),
            v => {
                ext.ignore_unused();
                return Err(ActionParserError::UnknownType(v.to_string()).spanned(ty.span));
            }
        };
        drop(ext);
        res
    }
}
