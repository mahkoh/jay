//! This crate allows you to configure the Jay compositor.
//!
//! A minimal example configuration looks as follows:
//!
//! ```rust
//! use jay_config::{config, quit, reload};
//! use jay_config::input::get_default_seat;
//! use jay_config::keyboard::mods::ALT;
//! use jay_config::keyboard::syms::{SYM_q, SYM_r};
//!
//! fn configure() {
//!     let seat = get_default_seat();
//!     // Create a key binding to exit the compositor.
//!     seat.bind(ALT | SYM_q, || quit());
//!     // Reload the configuration.
//!     seat.bind(ALT | SYM_r, || reload());
//! }
//!
//! config!(configure);
//! ```
//!
//! You should configure your crate to be compiled as a shared library:
//!
//! ```toml
//! [lib]
//! crate-type = ["cdylib"]
//! ```
//!
//! After compiling it, copy the shared library to `$HOME/.config/jay/config.so` and restart
//! the compositor. It should then use your configuration file.
//!
//! Note that you do not have to restart the compositor every time you want to reload your
//! configuration afterwards. Instead, simply invoke the [`reload`] function via a shortcut.

#![allow(
    clippy::zero_prefixed_literal,
    clippy::manual_range_contains,
    clippy::uninlined_format_args,
    clippy::len_zero,
    clippy::single_char_pattern,
    clippy::single_char_add_str,
    clippy::single_match
)]
#![warn(unsafe_op_in_unsafe_fn)]

use crate::_private::WorkspaceShowOpV1;
use crate::_private::WorkspaceShowOpV2;
use crate::_private::ipc::WorkspaceSource;
use crate::input::FallbackOutputMode;
use crate::input::Seat;
use crate::keyboard::ModifiedKeySym;
use crate::video::Connector;
use crate::window::MonoStyle;
use crate::window::Window;
use jay_proc::PrivateEnum;
use serde::Deserialize;
use serde::Serialize;
use std::fmt::Debug;
use std::fmt::Display;
use std::fmt::Formatter;
use std::time::Duration;

#[macro_use]
mod macros;
#[doc(hidden)]
pub mod _private;
pub mod client;
pub mod embedded;
pub mod exec;
pub mod input;
pub mod io;
pub mod keyboard;
pub mod logging;
pub mod status;
pub mod tasks;
pub mod theme;
pub mod timer;
pub mod video;
pub mod window;
pub mod workspace;
pub mod xwayland;

/// A planar direction.
#[derive(Serialize, Deserialize, Copy, Clone, Debug, Eq, PartialEq)]
pub enum Direction {
    Left,
    Down,
    Up,
    Right,
}

/// Configures how single-child containers are flattened.
#[derive(Serialize, Deserialize, Copy, Clone, Debug, Hash, Eq, PartialEq, PrivateEnum)]
#[non_exhaustive]
pub enum FlattenContainer {
    /// Never flatten single-child containers.
    Never,
    /// Flattens containers when the second-to-last child is removed, e.g., when it
    /// is closed or moved out of the container.
    OnRemove,
}

/// A planar axis.
#[derive(Serialize, Deserialize, Copy, Clone, Debug, Hash, Eq, PartialEq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    /// Returns the axis orthogonal to `self`.
    pub fn other(self) -> Self {
        match self {
            Self::Horizontal => Self::Vertical,
            Self::Vertical => Self::Horizontal,
        }
    }
}

/// A planar axis relative to the dimensions of a node.
///
/// If the node is exactly as wide as it is high, `Major` is `Axis::Horizontal` and
/// `Minor` is `Axis::Vertical`.
#[derive(Serialize, Deserialize, Copy, Clone, Debug, Hash, Eq, PartialEq, PrivateEnum)]
#[non_exhaustive]
pub enum RelativeAxis {
    /// The axis along the larger dimension of the node.
    Major,
    /// The axis along the smaller dimension of the node.
    Minor,
}

/// The container that an action operates on.
#[derive(Serialize, Deserialize, Copy, Clone, Debug, Hash, Eq, PartialEq, Default, PrivateEnum)]
#[non_exhaustive]
pub enum ContainerTarget {
    /// The parent container of the window. This is the default.
    #[default]
    Parent,
    /// The window itself.
    ///
    /// The action has no effect if the window is not a container.
    Itself,
    /// The window itself if it is a container, otherwise its parent container.
    Auto,
}

/// Exits the compositor.
pub fn quit() {
    get!().quit()
}

/// Switches to a different VT.
pub fn switch_to_vt(n: u32) {
    get!().switch_to_vt(n)
}

/// Reloads the configuration.
///
/// If the configuration cannot be reloaded, this function has no effect.
pub fn reload() {
    get!().reload()
}

/// Returns whether this execution of the configuration function is due to a reload.
///
/// This can be used to decide whether the configuration should auto-start programs.
pub fn is_reload() -> bool {
    get!(false).is_reload()
}

/// Sets whether new workspaces are captured by default.
///
/// The default is `true`.
pub fn set_default_workspace_capture(capture: bool) {
    get!().set_default_workspace_capture(capture)
}

/// Returns whether new workspaces are captured by default.
pub fn get_default_workspace_capture() -> bool {
    get!(true).get_default_workspace_capture()
}

/// Toggles whether new workspaces are captured by default.
pub fn toggle_default_workspace_capture() {
    let get = get!();
    get.set_default_workspace_capture(!get.get_default_workspace_capture());
}

/// A workspace.
#[derive(Serialize, Deserialize, Copy, Clone, Debug, Hash, Eq, PartialEq)]
pub struct Workspace(pub u64);

impl Workspace {
    /// Returns whether this workspace existed at the time `Seat::get_workspace` was called.
    pub fn exists(self) -> bool {
        self.0 != 0
    }

    /// Sets whether the workspaces is captured.
    ///
    /// The default is determined by `set_default_workspace_capture`.
    pub fn set_capture(self, capture: bool) {
        get!().set_workspace_capture(self, capture)
    }

    /// Returns whether the workspaces is captured.
    pub fn get_capture(self) -> bool {
        get!(true).get_workspace_capture(self)
    }

    /// Toggles whether the workspaces is captured.
    pub fn toggle_capture(self) {
        let get = get!();
        get.set_workspace_capture(self, !get.get_workspace_capture(self));
    }

    /// Moves this workspace to another output.
    ///
    /// This has no effect if the workspace is not currently being shown.
    pub fn move_to_output(self, output: Connector) {
        get!().move_to_output(WorkspaceSource::Explicit(self), output);
    }

    /// Returns the root container of this workspace.
    ///
    /// If no such container exists, [`Window::exists`] returns false.
    pub fn window(self) -> Window {
        get!(Window(0)).get_workspace_window(self)
    }

    /// Returns the connector that contains this workspace.
    ///
    /// If no such connector exists, [`Connector::exists`] returns false.
    pub fn connector(self) -> Connector {
        get!(Connector(0)).get_workspace_connector(self)
    }

    /// Creates an operation to show this workspace.
    ///
    /// Does nothing until [`WorkspaceShowOp::exec`] is called.
    pub fn show(self) -> WorkspaceShowOp {
        WorkspaceShowOp {
            v1: WorkspaceShowOpV1 {
                workspace: self,
                connector: None,
                move_to_connector: false,
                seat: None,
                fallback_output_mode: None,
                focus: true,
            },
            v2: Default::default(),
        }
    }

    /// Returns the kind of this workspace.
    pub fn kind(self) -> WorkspaceKind {
        get!(WorkspaceKind::Normal)
            .get_workspace_kind(self)
            .to_public()
    }

    /// Hides this workspace.
    ///
    /// This has no effect for normal workspaces.
    pub fn hide(self) {
        get!().hide_workspace(self);
    }

    /// Sets the connector on which this workspace is initially created.
    ///
    /// This setting can be overwritten with [`WorkspaceShowOp::connector`]. If that
    /// function is not used or the workspace is created via some other mechanism, it will
    /// be created on the connector set via this function, if possible.
    pub fn set_initial_connector(self, connector: Option<Connector>) {
        get!().set_workspace_initial_connector(self, connector);
    }

    /// Returns the position of the workspace in the global compositor space.
    ///
    /// This value is only accurate for visible workspaces.
    pub fn position(self) -> (i32, i32) {
        let (x, y, _, _) = get!((0, 0)).get_workspace_position(self);
        (x, y)
    }

    /// Returns the size of the workspace.
    ///
    /// This value is only accurate for visible workspaces.
    pub fn size(self) -> (i32, i32) {
        let (_, _, width, height) = get!((0, 0)).get_workspace_position(self);
        (width, height)
    }
}

/// Returns the workspace with the given name.
///
/// Workspaces are identified by their name. Calling this function alone does not create the
/// workspace if it doesn't already exist.
///
/// Workspaces and overlays share the same namespace. If an overlay with the same name
/// already exists, this request changes the pending kind of the workspace from `Overlay`
/// to `Normal`.
pub fn get_workspace(name: &str) -> Workspace {
    get!(Workspace(0)).get_workspace(name)
}

/// An operation to show a workspace.
///
/// Create this using [`Workspace::show`].
#[must_use]
pub struct WorkspaceShowOp {
    v1: WorkspaceShowOpV1,
    v2: WorkspaceShowOpV2,
}

impl WorkspaceShowOp {
    /// Runs this operation.
    pub fn exec(self) {
        get!().show_workspace_3(self);
    }

    /// The connector on which to show the workspace.
    ///
    /// If the workspace does not already exist, it will be shown on this connector.
    /// Otherwise, see [`WorkspaceShowOp::move_to_connector`].
    ///
    /// By default, this workspace is determined via the [`WorkspaceShowOp::seat`].
    pub fn connector(mut self, c: Connector) -> Self {
        self.v1.connector = Some(c);
        self
    }

    /// Whether to move the workspace to the target connector if it already exists.
    ///
    /// The default is `false`.
    pub fn move_to_connector(mut self, move_to_connector: bool) -> Self {
        self.v1.move_to_connector = move_to_connector;
        self
    }

    /// The reference seat.
    ///
    /// If no connector was explicitly set, this seat will be used to determine the target
    /// output.
    pub fn seat(mut self, s: Seat) -> Self {
        self.v1.seat = Some(s);
        self
    }

    /// The fallback output mode to use when the target output is determined via the
    /// [WorkspaceShowOp::seat].
    ///
    /// The default is determined via [`Seat::set_fallback_output_mode`].
    pub fn fallback_output_mode(mut self, mode: FallbackOutputMode) -> Self {
        self.v1.fallback_output_mode = Some(mode.to_private());
        self
    }

    /// Whether the workspace should grab the focus of the [`WorkspaceShowOp::seat`].
    ///
    /// The default is `true`.
    pub fn focus(mut self, focus: bool) -> Self {
        self.v1.focus = focus;
        self
    }

    /// Whether this operation should hide the workspace if it is already visible.
    ///
    /// This has no effect for normal workspaces.
    pub fn toggle(mut self, toggle: bool) -> Self {
        self.v2.toggle = Some(toggle);
        self
    }
}

/// The kind of a workspace.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, PrivateEnum)]
#[non_exhaustive]
pub enum WorkspaceKind {
    /// A normal workspace.
    Normal,
    /// An overlay workspace.
    Overlay,
}

/// Returns the overlay with the given name.
///
/// Overlays are identified by their name. Calling this function alone does not create the
/// overlay if it doesn't already exist.
///
/// Workspaces and overlays share the same namespace. If a workspace with the same name
/// already exists, this request changes the pending kind of the workspace from `Normal`
/// to `Overlay`.
pub fn get_overlay(name: &str) -> Workspace {
    get!(Workspace(0)).get_overlay(name)
}

/// Hides all overlays.
pub fn hide_overlays() {
    get!().hide_overlays();
}

/// A PCI ID.
///
/// PCI IDs can be used to identify a hardware component. See the Debian [documentation][pci].
///
/// [pci]: https://wiki.debian.org/HowToIdentifyADevice/PCI
#[derive(Serialize, Deserialize, Debug, Copy, Clone, Hash, Eq, PartialEq, Default)]
pub struct PciId {
    pub vendor: u32,
    pub model: u32,
}

impl Display for PciId {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04x}:{:04x}", self.vendor, self.model)
    }
}

/// Triggers a global shortcut registered by an application.
///
/// Applications register global shortcuts via the `hyprland-global-shortcuts-v1`
/// protocol or the `org.freedesktop.portal.GlobalShortcuts` portal. Each shortcut is
/// identified by the application ID and the shortcut ID chosen by the application.
///
/// The compositor never activates global shortcuts on its own. Instead, the
/// configuration decides when and why a shortcut is activated, for example, from a
/// key binding, a timer, or a switch event.
///
/// If `pressed` is `true`, the application receives a `pressed` event, otherwise it
/// receives a `released` event. Pressing a shortcut that is already pressed or
/// releasing a shortcut that is not pressed has no effect. To activate a shortcut
/// once, call this function with `pressed = true` followed by `pressed = false`.
///
/// If no application has registered the shortcut, this function has no effect.
///
/// All shortcuts pressed via this function are released when the configuration is
/// unloaded.
///
/// # Example
///
/// ```rust,ignore
/// use jay_config::input::get_default_seat;
/// use jay_config::keyboard::syms::SYM_KP_Divide;
/// use jay_config::trigger_global_shortcut;
///
/// let seat = get_default_seat();
/// seat.bind(SYM_KP_Divide, move || {
///     trigger_global_shortcut("com.discordapp.Discord", "discord-toggle-mute", true);
///     seat.latch(|| {
///         trigger_global_shortcut("com.discordapp.Discord", "discord-toggle-mute", false);
///     });
/// });
/// ```
pub fn trigger_global_shortcut(app_id: &str, shortcut_id: &str, pressed: bool) {
    get!().trigger_global_shortcut(app_id, shortcut_id, pressed)
}

/// Sets a human-readable description of how the configuration triggers a global
/// shortcut, for example, `Super+M`.
///
/// This hint is purely informational. It does not bind any keys or otherwise cause the
/// shortcut to be triggered. It is displayed by tools such as `jay global-shortcuts`.
///
/// Setting an empty description removes the hint.
///
/// All hints are removed when the configuration is unloaded.
pub fn set_global_shortcut_hint(app_id: &str, shortcut_id: &str, trigger_description: &str) {
    get!().set_global_shortcut_hint(app_id, shortcut_id, trigger_description)
}

/// Removes all hints set via [`set_global_shortcut_hint`].
pub fn clear_global_shortcut_hints() {
    get!().clear_global_shortcut_hints()
}

/// Sets the callback to be called when the display goes idle.
pub fn on_idle<F: FnMut() + 'static>(f: F) {
    get!().on_idle(f)
}

/// Sets the callback to be called when all devices have been enumerated.
///
/// This callback is only invoked once during the lifetime of the compositor. This is a
/// good place to select the DRM device used for rendering.
pub fn on_devices_enumerated<F: FnOnce() + 'static>(f: F) {
    get!().on_devices_enumerated(f)
}

/// Returns the Jay config directory.
pub fn config_dir() -> String {
    get!().config_dir()
}

/// Returns all visible workspaces.
pub fn workspaces() -> Vec<Workspace> {
    get!().workspaces()
}

/// Configures the idle timeout.
///
/// `None` disables the timeout.
///
/// The default is 10 minutes.
pub fn set_idle(timeout: Option<Duration>) {
    get!().set_idle(timeout.unwrap_or_default())
}

/// Configures the idle grace period.
///
/// The grace period starts after the idle timeout expires. During the grace period, the
/// screen goes black but the displays are not yet disabled and the idle callback (set
/// with [`on_idle`]) is not yet called. This is a purely visual effect to inform the user
/// that the machine will soon go idle.
///
/// The default is 5 seconds.
pub fn set_idle_grace_period(timeout: Duration) {
    get!().set_idle_grace_period(timeout)
}

/// Configures the idle fade period.
///
/// The fade period starts after the idle timeout expires. It is bounded above by the
/// length of the grace period. During this period, the screen fades to black.
///
/// The default is 1 second.
pub fn set_idle_fade_period(timeout: Duration) {
    get!().set_idle_fade_period(timeout)
}

/// Enables or disables explicit sync.
///
/// Calling this after the compositor has started has no effect.
///
/// The default is `true`.
pub fn set_explicit_sync_enabled(enabled: bool) {
    get!().set_explicit_sync_enabled(enabled);
}

/// Enables or disables dragging of tiles and workspaces.
///
/// The default is `true`.
pub fn set_ui_drag_enabled(enabled: bool) {
    get!().set_ui_drag_enabled(enabled);
}

/// Sets the distance at which ui dragging starts.
///
/// The default is `10`.
pub fn set_ui_drag_threshold(threshold: i32) {
    get!().set_ui_drag_threshold(threshold);
}

/// Enables or disables the color-management protocol.
///
/// The default is `false`.
///
/// Affected applications must be restarted for this to take effect.
pub fn set_color_management_enabled(enabled: bool) {
    get!().set_color_management_enabled(enabled);
}

/// Enables or disables the session-management protocol.
///
/// The default is `true`.
///
/// Affected applications must be restarted for this to take effect.
pub fn set_session_management_enabled(enabled: bool) {
    get!().set_session_management_enabled(enabled);
}

/// Sets whether floating windows are shown above fullscreen windows.
///
/// The default is `false`.
pub fn set_float_above_fullscreen(above: bool) {
    get!().set_float_above_fullscreen(above);
}

/// Gets whether floating windows are shown above fullscreen windows.
pub fn get_float_above_fullscreen() -> bool {
    get!().get_float_above_fullscreen()
}

/// Toggles whether floating windows are shown above fullscreen windows.
///
/// The default is `false`.
pub fn toggle_float_above_fullscreen() {
    set_float_above_fullscreen(!get_float_above_fullscreen())
}

/// Sets whether floating windows always show a pin icon.
///
/// Clicking on the pin icon toggles the pin mode. See [`Seat::toggle_float_pinned`].
///
/// The icon is always shown if the window is pinned. This setting only affects unpinned
/// windows.
pub fn set_show_float_pin_icon(show: bool) {
    get!().set_show_float_pin_icon(show);
}

/// Sets whether splitting a window that is the only child of its container reuses
/// that container.
///
/// If disabled, splitting such a window wraps it in another container. If enabled, the
/// split direction of the existing container is changed instead.
///
/// The default is `false`.
pub fn set_split_reuses_container(reuse: bool) {
    get!().set_split_reuses_container(reuse)
}

/// Returns whether splitting a window that is the only child of its container reuses
/// that container.
pub fn get_split_reuses_container() -> bool {
    get!(false).get_split_reuses_container()
}

/// Toggles whether splitting a window that is the only child of its container reuses
/// that container.
pub fn toggle_split_reuses_container() {
    let get = get!();
    get.set_split_reuses_container(!get.get_split_reuses_container());
}

/// Sets the default mono style of newly created containers.
///
/// Changing this does not affect existing containers.
///
/// The default is [`MonoStyle::Tabbed`].
pub fn set_default_mono_style(style: MonoStyle) {
    get!().set_default_mono_style(style.to_private())
}

/// Returns the default mono style of newly created containers.
pub fn get_default_mono_style() -> MonoStyle {
    get!(MonoStyle::Tabbed).get_default_mono_style().to_public()
}

/// Sets whether the built-in bar is shown.
///
/// The default is `true`.
pub fn set_show_bar(show: bool) {
    get!().set_show_bar(show)
}

/// Returns whether the built-in bar is shown.
pub fn get_show_bar() -> bool {
    get!(true).get_show_bar()
}

/// Toggles whether the built-in bar is shown.
pub fn toggle_show_bar() {
    let get = get!();
    get.set_show_bar(!get.get_show_bar());
}

/// Sets whether title bars on windows are shown.
///
/// The default is `true`.
pub fn set_show_titles(show: bool) {
    get!().set_show_titles(show)
}

/// Returns whether title bars on windows are shown.
pub fn get_show_titles() -> bool {
    get!(true).get_show_titles()
}

/// Toggles whether title bars on windows are shown.
pub fn toggle_show_titles() {
    let get = get!();
    get.set_show_titles(!get.get_show_titles());
}

/// Sets a callback to run when this config is unloaded.
///
/// Only one callback can be set at a time. If another callback is already set, it will be
/// dropped without being run.
///
/// This function can be used to terminate threads and clear reference cycles.
pub fn on_unload(f: impl FnOnce() + 'static) {
    get!().on_unload(f);
}

/// Enables or disables middle-click pasting.
///
/// This has no effect on applications that are already running.
///
/// The default is `true`.
#[doc(alias("primary-selection", "primary_selection"))]
pub fn set_middle_click_paste_enabled(enabled: bool) {
    get!().set_middle_click_paste_enabled(enabled);
}

/// Sets the container flattening mode.
///
/// The default is [`FlattenContainer::Never`].
pub fn set_flatten_container(mode: FlattenContainer) {
    get!().set_flatten_container(mode.to_private());
}

/// Opens the control center.
pub fn open_control_center() {
    get!().open_control_center();
}

/// Sets whether compositing is visualized with an overlay icon in the top left.
///
/// Regardless of this setting, the icon is hidden if direct scanout is active. This
/// allows detecting direct scanout.
///
/// The default is `false`.
pub fn set_visualize_compositing(visualize: bool) {
    get!().set_visualize_compositing(visualize);
}

/// Gets whether compositing is visualized with an overlay icon in the top left.
pub fn get_visualize_compositing() -> bool {
    get!().get_visualize_compositing()
}

/// Toggles whether compositing is visualized with an overlay icon in the top left.
pub fn toggle_visualize_compositing() {
    set_visualize_compositing(!get_visualize_compositing());
}

/// Sets the timeout for desktop transactions.
///
/// The default is 50 milliseconds.
///
/// See the book for details.
pub fn set_transaction_timeout(timeout: Duration) {
    get!().set_transaction_timeout(timeout);
}

/// Sets the timeout for configuration sequences.
///
/// The default is 50 milliseconds.
///
/// See the book for details.
pub fn set_configure_timeout(timeout: Duration) {
    get!().set_configure_timeout(timeout);
}

/// Sets the callback to be called when the screen is locked or unlocked.
///
/// When the config is reloaded and the screen is already locked, this callback is called
/// immediately after the initial configuration.
pub fn on_locked<F: FnMut(bool) + 'static>(f: F) {
    get!().on_locked(f)
}
