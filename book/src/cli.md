# Command-Line Interface

Jay provides a comprehensive CLI for controlling the compositor, managing
displays, input devices, clients, and more. All subcommands communicate with
the running compositor over the Wayland protocol unless otherwise noted.

> [!TIP]
> Generate shell completions for tab-completion support:
>
> ```shell
> ~$ jay generate-completion bash > ~/.local/share/bash-completion/completions/jay
> ~$ jay generate-completion zsh > ~/.zfunc/_jay
> ~$ jay generate-completion fish > ~/.config/fish/completions/jay.fish
> ~$ jay generate-completion elvish  # pipe to appropriate location
> ~$ jay generate-completion powershell  # pipe to appropriate location
> ```

## Global Options

These options are accepted by every subcommand and must be passed before the
subcommand name (for example `jay --log-level debug randr`).

`--log-level <LEVEL>`
: Verbosity of the compositor or the CLI tool itself. One of `trace`, `debug`,
  `info`, `warn`, `error`, or `off`. When omitted, Jay falls back to the
  [`JAY_LOG_LEVEL`](environment-variables.md) environment variable, defaulting
  to `info`.

`--config-dir <DIR>`
: Overrides the [configuration directory](configuration/index.md) for this
  invocation, taking precedence over `JAY_CONFIG_DIR`, `XDG_CONFIG_HOME`, and
  `HOME`.

`--json`, `--all-json-fields`
: Emit machine-readable JSON. See [JSON Output](#json-output) below.

---

## JSON Output

Most query and status commands can output machine-readable JSON instead of
human-readable text. Pass the global `--json` flag before the subcommand:

```shell
~$ jay --json randr
~$ jay --json clients
~$ jay --json idle
```

Each command prints one or more JSON objects, one per line (JSONL format). This
makes it easy to process with tools like `jq`:

```shell
~$ jay --json randr | jq '.drm_devices[].connectors[].name'
~$ jay --json clients | jq 'select(.pid != null) | .pid'
```

By default, fields that are empty arrays, `null`, or `false` are omitted from
the output to reduce noise. To include every field, pass `--all-json-fields`:

```shell
~$ jay --all-json-fields --json randr
```

### Supported Commands

The following commands support `--json`:

`jay clients`
: One JSON object per client.

`jay color-management status`
: Color management enabled/available status.

`jay config path`
: The config file path as a JSON string.

`jay debugfs snapshot`
: The files inside the archive contain JSON instead of human-readable text.
  Nothing is printed to the terminal.

`jay idle status`
: Idle interval, grace period, and inhibitors.

`jay input show`, `jay input seat <seat> show`, `jay input device <id> show`
: Seats and input devices with all properties.

`jay log --path`
: The log file path as a JSON string.

`jay pid`
: The compositor PID as a JSON number.

`jay randr show`
: DRM devices, connectors, outputs, modes, and display properties.

`jay seat-test`
: Streaming JSONL -- one JSON object per input event (key, pointer, touch,
  gesture, tablet, switch).

`jay trace`
: Streaming JSONL -- one JSON object per traced Wayland message, plus one when
  a client is attached, one when it is detached, and one whenever messages are
  dropped. See [JSONL Format](tracing.md#jsonl-format).

`jay tree query`
: One JSON object per root node, with children nested recursively.

`jay version`
: The version string as a JSON value.

`jay xwayland status`
: Xwayland scaling mode and implied scale.

> [!TIP]
> Mutating commands (e.g., `jay idle set`, `jay randr output ... enable`)
> produce no output, so `--json` has no effect on them.

---

## Running

### `jay run`

Start the compositor.

```shell
~$ jay run
```

Optionally specify which backends to try (comma-separated, tried in order):

```shell
~$ jay run --backends wayland,x11,metal,headless
```

The default order is `wayland,x11,metal`. The first backend that can be started is
used. `metal` is the native DRM/KMS backend for bare-metal sessions.

### `jay quit`

Stop the running compositor.

```shell
~$ jay quit
```

### `jay pid`

Print the PID of the running compositor.

```shell
~$ jay pid
```

### `jay version`

Print the Jay version.

```shell
~$ jay version
```

---

## Configuration

### `jay config init`

Generate a configuration file pre-populated with all defaults.

```shell
~$ jay config init
```

If a config already exists, pass `--overwrite` to replace it (the old file is
backed up):

```shell
~$ jay config init --overwrite
```

> [!IMPORTANT]
> Once a config file exists, the entire built-in default configuration is
> replaced -- not merged. An empty config file means no shortcuts, no startup
> actions, nothing. Always use `jay config init` to start with a working
> configuration.

### `jay config path`

Print the path to the config file.

```shell
~$ jay config path
```

### `jay config open-dir`

Open the configuration directory with `xdg-open`.

```shell
~$ jay config open-dir
```

---

## Display & Graphics

All display and GPU commands live under `jay randr`.

### Showing Current Settings

```shell
~$ jay randr
~$ jay randr show
~$ jay randr show --modes      # include all available modes
~$ jay randr show --formats    # include all available framebuffer formats
```

### GPU / Card Commands

Set the primary (render) GPU:

```shell
~$ jay randr card card0 primary
```

Set the graphics API:

```shell
~$ jay randr card card0 api vulkan
~$ jay randr card card0 api opengl
```

Toggle direct scanout:

```shell
~$ jay randr card card0 direct-scanout enable
~$ jay randr card card0 direct-scanout disable
```

Toggle plane color pipelines (offloads color conversion to the display
hardware; only effective on supported devices):

```shell
~$ jay randr card card0 plane-color-pipelines enable
~$ jay randr card card0 plane-color-pipelines disable
```

Adjust the page-flip margin (in milliseconds, default 1.5):

```shell
~$ jay randr card card0 timing set-flip-margin 1.5
```

### Output Commands

Enable or disable an output:

```shell
~$ jay randr output DP-1 enable
~$ jay randr output DP-1 disable
```

Set the position:

```shell
~$ jay randr output DP-1 position 1920 0
```

Set the scale (fractional scaling supported):

```shell
~$ jay randr output DP-1 scale 1.5
~$ jay randr output DP-1 scale --round-to-float 1.333
```

Set the scaling filter (`linear` for smooth scaling, `nearest` for sharp,
blocky scaling):

```shell
~$ jay randr output DP-1 scaling-filter linear
~$ jay randr output DP-1 scaling-filter nearest
```

Set the mode (width, height, refresh rate in Hz):

```shell
~$ jay randr output DP-1 mode 2560 1440 144.0
```

Set the transform:

```shell
~$ jay randr output DP-1 transform rotate-90
~$ jay randr output DP-1 transform none
```

Available transforms: `none`, `rotate-90`, `rotate-180`, `rotate-270`, `flip`,
`flip-rotate-90`, `flip-rotate-180`, `flip-rotate-270`.

Override the non-desktop setting:

```shell
~$ jay randr output DP-1 non-desktop true
~$ jay randr output DP-1 non-desktop default
```

Configure VRR (variable refresh rate):

```shell
~$ jay randr output DP-1 vrr set-mode always
~$ jay randr output DP-1 vrr set-mode variant3
~$ jay randr output DP-1 vrr set-cursor-hz 240
~$ jay randr output DP-1 vrr set-cursor-hz none
```

VRR modes: `never`, `always`, `variant1` (one or more fullscreen apps),
`variant2` (single fullscreen app), `variant3` (single fullscreen app with
game/video content type). Pass `none` to `set-cursor-hz` to remove the cursor
Hz cap.

Configure tearing:

```shell
~$ jay randr output DP-1 tearing set-mode variant3
```

Tearing modes: `never`, `always`, `variant1` (one or more applications
displayed fullscreen), `variant2` (single application displayed fullscreen),
`variant3` (default -- single displayed application that requested tearing).

Set the framebuffer format:

```shell
~$ jay randr output DP-1 format set xrgb8888
```

Set the output color space and EOTF (for HDR):

```shell
~$ jay randr output DP-1 colors set bt2020 pq
~$ jay randr output DP-1 colors set default default
```

Set the brightness (in cd/m^2, or `default`):

```shell
~$ jay randr output DP-1 brightness 203
~$ jay randr output DP-1 brightness default
```

Set the blend space:

```shell
~$ jay randr output DP-1 blend-space linear
~$ jay randr output DP-1 blend-space srgb
```

Enable or disable native gamut usage:

```shell
~$ jay randr output DP-1 use-native-gamut true
~$ jay randr output DP-1 use-native-gamut false
```

### Virtual Outputs

```shell
~$ jay randr virtual-output create my-virtual-display
~$ jay randr virtual-output remove my-virtual-display
```

---

## Input

All input commands live under `jay input`.

### Showing Input Devices

```shell
~$ jay input
~$ jay input show
~$ jay input show -v    # verbose output with device details
```

### Seat Commands

Show seat information:

```shell
~$ jay input seat default show
~$ jay input seat default show -v
```

Set keyboard repeat rate (repeats per second, initial delay in ms):

```shell
~$ jay input seat default set-repeat-rate 25 600
```

Set the keymap from RMLVO names:

```shell
~$ jay input seat default set-keymap-from-names -l de
~$ jay input seat default set-keymap-from-names -l us -v intl -o compose:ralt
```

Set the keymap from a file (or stdin):

```shell
~$ jay input seat default set-keymap /path/to/keymap.xkb
```

Both `set-keymap` and `set-keymap-from-names` accept a `--shortcuts-group`
option to pin shortcut resolution to a specific group index:

```shell
~$ jay input seat default set-keymap-from-names -l us,ru -o grp:ctrl_space_toggle --shortcuts-group 0
```

Retrieve the current keymap:

```shell
~$ jay input seat default keymap > current.xkb
```

Toggle hardware cursor:

```shell
~$ jay input seat default use-hardware-cursor true
~$ jay input seat default use-hardware-cursor false
```

Set cursor size:

```shell
~$ jay input seat default set-cursor-size 24
```

Configure the simple (XCompose-based) input method:

```shell
~$ jay input seat default simple-im enable
~$ jay input seat default simple-im disable
~$ jay input seat default simple-im reload
```

### Device Commands

Show device information:

```shell
~$ jay input device 42 show
```

Set acceleration profile and speed:

```shell
~$ jay input device 42 set-accel-profile flat
~$ jay input device 42 set-accel-profile adaptive
~$ jay input device 42 set-accel-speed -0.5
```

Configure tap behavior:

```shell
~$ jay input device 42 set-tap-enabled true
~$ jay input device 42 set-tap-drag-enabled true
~$ jay input device 42 set-tap-drag-lock-enabled false
```

Set left-handed mode:

```shell
~$ jay input device 42 set-left-handed true
```

Set natural scrolling:

```shell
~$ jay input device 42 set-natural-scrolling true
```

Set pixels per scroll-wheel step:

```shell
~$ jay input device 42 set-px-per-wheel-scroll 30.0
```

Set the multiplier for non-wheel scroll events:

```shell
~$ jay input device 42 set-px-scroll-multiplier 2.0
```

Set the transform matrix (2x2):

```shell
~$ jay input device 42 set-transform-matrix 1.0 0.0 0.0 1.0
```

Set the calibration matrix (2x3, for touchscreens):

```shell
~$ jay input device 42 set-calibration-matrix 1.0 0.0 0.0 0.0 1.0 0.0
```

Set the click method:

```shell
~$ jay input device 42 set-click-method clickfinger
~$ jay input device 42 set-click-method button-areas
~$ jay input device 42 set-click-method none
```

Toggle middle button emulation:

```shell
~$ jay input device 42 set-middle-button-emulation true
```

Set the scroll method:

```shell
~$ jay input device 42 set-scroll-method two-fingers
~$ jay input device 42 set-scroll-method edge
~$ jay input device 42 set-scroll-method on-button-down
~$ jay input device 42 set-scroll-method no-scroll
```

Set the scroll button used by the `on-button-down` scroll method. The argument
is a button name from `input-event-codes.h`, or `none` to clear it:

```shell
~$ jay input device 42 set-scroll-button BTN_MIDDLE
~$ jay input device 42 set-scroll-button none
```

Toggle scroll button lock, so the scroll button starts and stops scrolling on
release instead of having to be held down:

```shell
~$ jay input device 42 set-scroll-button-lock true
~$ jay input device 42 set-scroll-button-lock false
```

Toggle disable-while-typing, so the touchpad is disabled while typing on the
keyboard:

```shell
~$ jay input device 42 set-disable-while-typing false
~$ jay input device 42 set-disable-while-typing true
```

Set a per-device keymap:

```shell
~$ jay input device 42 set-keymap /path/to/keymap.xkb
~$ jay input device 42 set-keymap-from-names -l de
~$ jay input device 42 keymap > device.xkb
```

The `--shortcuts-group` option is also available for per-device keymaps:

```shell
~$ jay input device 42 set-keymap-from-names -l us,de --shortcuts-group 0
```

Attach / detach a device from a seat:

```shell
~$ jay input device 42 attach default
~$ jay input device 42 detach
```

Map a device to a specific output:

```shell
~$ jay input device 42 map-to-output DP-1
~$ jay input device 42 remove-mapping
```

---

## Idle & Locking

### `jay idle`

Show idle status, including the current interval, grace period, and active
inhibitors:

```shell
~$ jay idle
~$ jay idle status
```

### `jay idle set`

Set the idle interval. Durations can be specified in flexible formats:

```shell
~$ jay idle set 10m
~$ jay idle set 1m 30s
~$ jay idle set disabled
```

### `jay idle set-grace-period`

Set the grace period (screens go black but are not locked/disabled):

```shell
~$ jay idle set-grace-period 30s
~$ jay idle set-grace-period disabled
```

### `jay idle set-fade-period`

Set the fade period (the screen fades to black):

```shell
~$ jay idle set-fade-period 2s
~$ jay idle set-fade-period disabled
```

### `jay unlock`

Unlock the compositor. This is useful when the screen locker crashes and the
session remains locked. Run it from another TTY or via SSH. You must set
`WAYLAND_DISPLAY` to the socket of the Jay compositor:

```shell
~$ WAYLAND_DISPLAY=wayland-1 jay unlock
```

---

## Logging

### `jay log`

Open the log file in `less`:

```shell
~$ jay log
~$ jay log -f        # follow mode (like tail -f)
~$ jay log -e        # jump to end of log
~$ jay log --path    # print the log file path instead
```

### `jay set-log-level`

Change the log level at runtime:

```shell
~$ jay set-log-level debug
~$ jay set-log-level info
```

Available levels: `trace`, `debug`, `info`, `warn`, `error`, `off`.

---

## Screenshots

### `jay screenshot`

Take a screenshot of the entire display:

```shell
~$ jay screenshot
~$ jay screenshot --format png
~$ jay screenshot --format qoi
~$ jay screenshot my-screenshot.png
```

If no filename is given, the screenshot is saved as
`%Y-%m-%d-%H%M%S_jay.<ext>` in the current directory. The filename supports
strftime format specifiers.

Capture in HDR10 instead of SDR:

```shell
~$ jay screenshot --hdr10
~$ jay screenshot --hdr10 my-screenshot.png
```

`--hdr10`
: Captures the screen with BT.2020 primaries and the PQ (SMPTE ST 2084)
  transfer function. The result is a 16-bit-per-channel PNG carrying a `cICP`
  chunk that identifies the HDR10 color space, so viewers that understand it
  display the image with the correct colors and brightness. Without this flag,
  screenshots are 8-bit sRGB.

This works whether or not your display is currently in HDR mode -- it controls
how the screenshot is encoded, not how the screen is driven. SDR content is
captured at the ITU reference level of 203 cd/m^2, leaving the range above it
for HDR content.

> [!IMPORTANT]
> `--hdr10` requires the Vulkan renderer. See
> [HDR & Color Management](hdr.md) for how to check which renderer is in use.

> [!NOTE]
> `--hdr10` cannot be combined with `--format qoi`; QOI has no way to describe
> a color space.

---

## Clients & Windows

### `jay clients`

List all connected clients:

```shell
~$ jay clients
~$ jay clients show all
```

Show a specific client by ID:

```shell
~$ jay clients show id 42
```

Interactively select a window and show its client:

```shell
~$ jay clients show select-window
```

Kill a client by ID:

```shell
~$ jay clients kill id 42
```

Interactively select a window and kill its client:

```shell
~$ jay clients kill select-window
```

Select clients by their properties instead of by ID, using a
[match expression](#match-expressions):

```shell
~$ jay clients show match -e 'comm = "chromium"'
~$ jay clients kill match -e 'sandbox-app-id = "com.spotify.Client"'
```

### `jay tree query`

Inspect the compositor's surface tree:

```shell
~$ jay tree query root
~$ jay tree query -r root                    # recursive
~$ jay tree query -r --all-clients root      # show client details for every node
~$ jay tree query workspace-name main
~$ jay tree query select-workspace
~$ jay tree query select-window
```

Use every window matching a [match expression](#match-expressions) as a query
root:

```shell
~$ jay tree query match-windows -e 'app-id = "firefox"'
```

### `jay trace`

Print the Wayland messages exchanged between the compositor and one or more
clients, like `strace -p` for Wayland connections:

```shell
~$ jay trace id 42            # the client with ID 42
~$ jay trace select-window    # click a window to trace its client
~$ jay trace all              # every client
```

Clients can also be selected by their properties, using a
[match expression](#match-expressions):

```shell
~$ jay trace match -e 'comm = "chromium"'
```

`--raw-ids` prints the object IDs that appear on the wire instead of Jay's
unique ones, `-o` redirects the output to files or a shell command, and the
global `--json` flag switches the output to JSONL. See
[Tracing Wayland Messages](tracing.md) for the output formats and more
examples.

### Match Expressions

`jay clients show`, `jay clients kill`, `jay trace`, and `jay tree query` can
select clients and windows by the same criteria that
[window and client rules](window-rules.md) use. The criteria are written in
TOML:

`-e <EXPR>`, `--expr <EXPR>`
: An inline TOML expression.

`-f <FILE>`, `--file <FILE>`
: A path to a TOML file, or `-` to read from standard input.

Exactly one of the two is required.

Unlike in the config file, the document *is* the match table -- it is not
nested under a `match` key:

```shell
~$ jay clients show match -e 'comm = "chromium"'
~$ jay tree query match-windows -e 'app-id-regex = "(?i)spotify"'
```

Multiple criteria are AND-combined. Jay's TOML parser treats newlines as
ordinary whitespace, so several of them fit on one line:

```shell
~$ jay clients show match -e 'uid = 1000 comm = "chromium"'
~$ jay tree query match-windows -e 'app-id = "firefox" floating = true'
```

Anything longer is more readable in a file:

```toml
# urgent-scratch.toml
urgent = true
not.workspace = "scratch"
```

```shell
~$ jay tree query -r match-windows -f urgent-scratch.toml
~$ echo 'uid = 1000' | jay clients kill match -f -
```

All fields and combinators from the config file are available, including
`not`, `all`, `any`, and `exactly`. See
[Client Match Criteria](window-rules.md#client-match-criteria),
[Window Match Criteria](window-rules.md#window-match-criteria), and
[Combining Criteria](window-rules.md#combining-criteria) for the full lists.
The one exception is `name`, which cross-references a named rule in the config
file: it has no meaning on the command line and is ignored with a warning.

> [!WARNING]
> A match with no criteria matches *everything*. Be careful with
> `jay clients kill match` -- an expression that turns out to be empty
> disconnects every client. As a safeguard, `jay clients kill match` refuses to
> do anything if parsing produced any warnings, such as a misspelled field name.

> [!NOTE]
> `jay tree query match-windows` matches containers as well as application
> windows. Config rules default to client windows only, but here you have to say
> so explicitly:
>
> ```shell
> ~$ jay tree query match-windows -e 'types = "client-window" title-regex = "VIM"'
> ```

> [!TIP]
> JSON Schemas for both match formats are available at
> [client-match.generated.json](https://github.com/mahkoh/jay/blob/master/toml-spec/spec/client-match.generated.json)
> and
> [window-match.generated.json](https://github.com/mahkoh/jay/blob/master/toml-spec/spec/window-match.generated.json).
> Reference one with a `$schema` key to get autocompletion in your editor:
>
> ```toml
> "$schema" = "https://raw.githubusercontent.com/mahkoh/jay/master/toml-spec/spec/window-match.generated.json"
> app-id = "firefox"
> ```
>
> Jay ignores `$schema` keys.

---

## Xwayland

### `jay xwayland`

Show Xwayland status (scaling mode, implied scale):

```shell
~$ jay xwayland
~$ jay xwayland status
```

### `jay xwayland set-scaling-mode`

```shell
~$ jay xwayland set-scaling-mode default
~$ jay xwayland set-scaling-mode downscaled
```

In `downscaled` mode, X11 windows are rendered at the highest integer scale and
then downscaled, which can improve sharpness on HiDPI displays.

---

## Color Management

### `jay color-management`

Show color management status:

```shell
~$ jay color-management
~$ jay color-management status
```

### `jay color-management enable / disable`

```shell
~$ jay color-management enable
~$ jay color-management disable
```

---

## Other Commands

### `jay control-center`

Open the [Control Center](control-center.md) GUI:

```shell
~$ jay control-center
```

### `jay portal`

Run the Jay desktop portal (provides screen sharing and other XDG desktop
portal interfaces):

```shell
~$ jay portal
```

Normally the portal is started automatically. This command is for running it
manually or debugging.

### `jay seat-test`

Test input events from a seat. Prints all keyboard, pointer, touch, gesture,
tablet, and switch events to stdout:

```shell
~$ jay seat-test
~$ jay seat-test default
~$ jay seat-test -a              # test all seats simultaneously
```

### `jay debugfs`

Expose the internal state of the compositor as a read-only filesystem. The
state is a tree of directories and text files that can be read with ordinary
tools.

Mount the filesystem and print its path:

```shell
~$ jay debugfs mount
/run/user/1000/wayland-1-jay/debugfs
```

The filesystem stays mounted after the command exits, so it can be browsed like
any other directory:

```shell
~$ cat /run/user/1000/wayland-1-jay/debugfs/version
```

Running `jay debugfs mount` again prints the path of the existing mount. Unmount
the filesystem with:

```shell
~$ jay debugfs unmount
```

The whole filesystem can also be written to a gzipped tar archive without
mounting it, for example to attach the state to a bug report:

```shell
~$ jay debugfs snapshot                 # jay-debugfs-<timestamp>.tar.gz
~$ jay debugfs snapshot state.tar.gz
~$ jay debugfs snapshot - | tar tvz     # standard output
```

The filename must end in `.tar.gz`. With the global `--json` flag, the files in
the archive contain JSON instead of human-readable text:

```shell
~$ jay --json debugfs snapshot state.tar.gz
```

> [!NOTE]
> Mounting requires the `fusermount3` program from the FUSE 3 userspace tools.
> `jay debugfs snapshot` works without it.

> [!WARNING]
> The layout of the filesystem and the contents of its files are debugging aids.
> They can change in any release.

### `jay run-privileged`

Run a program with access to a privileged Wayland socket:

```shell
~$ jay run-privileged my-program --arg1
```

### `jay run-tagged`

Run a program with a tagged Wayland connection. All Wayland connections from the
spawned process tree will carry the specified tag, which can be matched in
[client rules](window-rules.md):

```shell
~$ jay run-tagged my-tag firefox
```

### `jay generate-completion`

Generate shell completion scripts:

```shell
~$ jay generate-completion bash
~$ jay generate-completion zsh
~$ jay generate-completion fish
~$ jay generate-completion elvish
~$ jay generate-completion powershell
```
