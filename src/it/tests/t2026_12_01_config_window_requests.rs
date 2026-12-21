use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::_private::ipc::ClientMessage;
use jay_config::Axis;
use jay_config::Direction;
use jay_config::JcContainerTarget;
use jay_config::JcRelativeAxis;
use jay_config::Workspace;
use jay_config::client::Client;
use jay_config::input::Seat;
use jay_config::window::CONTAINER;
use jay_config::window::JcMonoStyle;
use jay_config::window::NO_CONTENT_TYPE;
use jay_config::window::Window;
use jay_config::window::XDG_TOPLEVEL;
use std::rc::Rc;

testcase!();

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct Rect {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = Seat(ds.seat.id().raw() as _);
    let cfg = &run.cfg;

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.tl.core.set_title("first");
    w1.map2().await?;
    client.sync().await;
    let window1 = cfg.get_keyboard_window(ds.seat.id())?;
    let w2 = client.create_window().await?;
    w2.tl.core.set_title("second");
    w2.map2().await?;
    client.sync().await;
    let window2 = cfg.get_keyboard_window(ds.seat.id())?;
    tassert_ne!(window1, window2);

    let missing = Window(u64::MAX);

    let title = |window| -> TestResult<String> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetWindowTitle { window },
            GetWindowTitle { title }
        ))
    };
    tassert_eq!(title(window1)?, "first");
    tassert_eq!(title(window2)?, "second");
    cfg.send(ClientMessage::GetWindowTitle { window: missing })?;
    tassert!(!cfg.has_pending_response());

    tassert_eq!(cfg.get_window_type(window1)?, XDG_TOPLEVEL);
    let kind = cfg_reply!(
        cfg,
        ClientMessage::GetContentType { window: window1 },
        GetContentType { kind }
    );
    tassert_eq!(kind, NO_CONTENT_TYPE);

    let id = cfg_reply!(
        cfg,
        ClientMessage::GetWindowId { window: window1 },
        GetWindowId { id }
    );
    tassert_eq!(
        id,
        w1.tl
            .server
            .tl_data()
            .identifier
            .get()
            .to_string()
            .to_string()
    );

    let exists = |window| -> TestResult<bool> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::WindowExists { window },
            WindowExists { exists }
        ))
    };
    tassert!(exists(window1)?);
    tassert!(!exists(missing)?);

    let visible = |window| -> TestResult<bool> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetWindowIsVisible { window },
            GetWindowIsVisible { visible }
        ))
    };
    tassert!(visible(window1)?);

    let window_client = |window| -> TestResult<Client> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetWindowClient { window },
            GetWindowClient { client }
        ))
    };
    tassert_eq!(window_client(window1)?, Client(client.client.id.raw()));

    let container = cfg.get_window_parent(window1)?;
    tassert_eq!(cfg.get_window_parent(window2)?, container);
    tassert_eq!(cfg.get_window_type(container)?, CONTAINER);
    tassert_eq!(window_client(container)?, Client(0));
    tassert_eq!(cfg.get_window_parent(container)?, Window(0));

    let children = |window| -> TestResult<Vec<Window>> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetWindowChildren { window },
            GetWindowChildren { windows }
        ))
    };
    tassert_eq!(children(container)?, vec![window1, window2]);
    tassert_eq!(children(window1)?, vec![]);

    let ws_name = match w1.tl.server.tl_data().workspace[LiveTL].get() {
        Some(ws) => ws.name.clone(),
        None => bail!("window has no workspace"),
    };
    let ws_node = match run.state.workspaces.get(ws_name.as_str()) {
        Some(ws) => ws,
        None => bail!("workspace does not exist"),
    };
    let workspace = cfg.get_workspace(&ws_name)?;
    let window_workspace = |window| -> TestResult<Workspace> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetWindowWorkspace { window },
            GetWindowWorkspace { workspace }
        ))
    };
    tassert_eq!(window_workspace(window1)?, workspace);

    let workspace_window = |workspace| -> TestResult<Window> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetWorkspaceWindow { workspace },
            GetWorkspaceWindow { window }
        ))
    };
    tassert_eq!(workspace_window(workspace)?, container);
    let unused = cfg.get_workspace("config-window-requests-unused")?;
    tassert_eq!(workspace_window(unused)?, Window(0));
    cfg.send(ClientMessage::GetWorkspaceWindow {
        workspace: Workspace(u64::MAX),
    })?;
    tassert!(!cfg.has_pending_response());

    let workspace_position = |workspace| -> TestResult<Rect> {
        let (x, y, width, height) = cfg_reply!(
            cfg,
            ClientMessage::GetWorkspacePosition { workspace },
            GetWorkspacePosition {
                x,
                y,
                width,
                height
            }
        );
        Ok(Rect {
            x,
            y,
            width,
            height,
        })
    };
    let ws_pos = ws_node.node_absolute_position(LiveTL);
    tassert_eq!(
        workspace_position(workspace)?,
        Rect {
            x: ws_pos.x1(),
            y: ws_pos.y1(),
            width: ws_pos.width(),
            height: ws_pos.height(),
        },
    );
    tassert_eq!(
        workspace_position(unused)?,
        Rect {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        },
    );

    let window_position = |window| -> TestResult<Rect> {
        let (x, y, width, height) = cfg_reply!(
            cfg,
            ClientMessage::GetWindowPosition { window },
            GetWindowPosition {
                x,
                y,
                width,
                height
            }
        );
        Ok(Rect {
            x,
            y,
            width,
            height,
        })
    };
    let pos1 = w1.tl.server.node_absolute_position(LiveTL);
    let rect1 = window_position(window1)?;
    tassert_eq!(
        rect1,
        Rect {
            x: pos1.x1(),
            y: pos1.y1(),
            width: pos1.width(),
            height: pos1.height(),
        },
    );
    cfg.send(ClientMessage::WindowResize {
        window: window1,
        dx1: 0,
        dy1: 0,
        dx2: 20,
        dy2: 0,
    })?;
    client.sync().await;
    tassert_eq!(window_position(window1)?.width, rect1.width + 20);
    cfg.send(ClientMessage::WindowResize {
        window: missing,
        dx1: 0,
        dy1: 0,
        dx2: 20,
        dy2: 0,
    })?;

    let floating = |window| -> TestResult<bool> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetWindowFloating { window },
            GetWindowFloating { floating }
        ))
    };
    tassert!(!floating(window1)?);
    cfg.send(ClientMessage::SetWindowFloating {
        window: window1,
        floating: true,
    })?;
    client.sync().await;
    tassert!(floating(window1)?);
    w1.tl.float_parent()?;
    cfg.send(ClientMessage::SetWindowFloating {
        window: window1,
        floating: false,
    })?;
    client.sync().await;
    tassert!(!floating(window1)?);
    cfg.send(ClientMessage::SetWindowFloating {
        window: missing,
        floating: true,
    })?;
    let container = cfg.get_window_parent(window1)?;
    tassert_eq!(cfg.get_window_parent(window2)?, container);

    let window_split = |window| -> TestResult<Axis> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetWindowSplit { window },
            GetWindowSplit { axis }
        ))
    };
    let window_container_split = |window, target| -> TestResult<Axis> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetWindowContainerSplit { window, target },
            GetWindowSplit { axis }
        ))
    };
    tassert_eq!(window_split(window1)?, Axis::Horizontal);
    cfg.send(ClientMessage::SetWindowSplit {
        window: window1,
        axis: Axis::Vertical,
    })?;
    tassert_eq!(window_split(window1)?, Axis::Vertical);
    cfg.send(ClientMessage::SetWindowContainerSplit {
        window: container,
        target: JcContainerTarget::Itself,
        axis: Axis::Horizontal,
    })?;
    tassert_eq!(
        window_container_split(container, JcContainerTarget::Itself)?,
        Axis::Horizontal,
    );
    tassert_eq!(
        window_container_split(window1, JcContainerTarget::Auto)?,
        Axis::Horizontal,
    );

    cfg.send(ClientMessage::CreateWindowSplit {
        window: window2,
        axis: Axis::Vertical,
    })?;
    client.sync().await;
    let inner = cfg.get_window_parent(window2)?;
    tassert_ne!(inner, container);
    tassert_eq!(cfg.get_window_parent(inner)?, container);
    tassert_eq!(window_split(window2)?, Axis::Vertical);
    tassert_eq!(children(container)?, vec![inner, window1]);
    cfg.send(ClientMessage::CreateWindowSplit {
        window: missing,
        axis: Axis::Vertical,
    })?;

    let inner_pos = w2.tl.server.node_absolute_position(LiveTL);
    tassert!(inner_pos.height() > inner_pos.width());
    cfg.send(ClientMessage::SetWindowContainerSplitRelative {
        window: window2,
        target: JcContainerTarget::Parent,
        axis: JcRelativeAxis::Minor,
    })?;
    tassert_eq!(window_split(window2)?, Axis::Horizontal);
    cfg.send(ClientMessage::SetWindowContainerSplitRelative {
        window: window2,
        target: JcContainerTarget::Parent,
        axis: JcRelativeAxis::Major,
    })?;
    tassert_eq!(window_split(window2)?, Axis::Vertical);

    cfg.send(ClientMessage::CreateWindowSplitRelative {
        window: window1,
        axis: JcRelativeAxis::Major,
    })?;
    client.sync().await;
    let inner1 = cfg.get_window_parent(window1)?;
    tassert_ne!(inner1, container);
    tassert_eq!(window_split(window1)?, Axis::Vertical);
    cfg.send(ClientMessage::CreateWindowSplitRelative {
        window: missing,
        axis: JcRelativeAxis::Major,
    })?;

    let window_mono = |window| -> TestResult<bool> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetWindowMono { window },
            GetWindowMono { mono }
        ))
    };
    let window_container_mono = |window, target| -> TestResult<bool> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetWindowContainerMono { window, target },
            GetWindowMono { mono }
        ))
    };
    tassert!(!window_mono(inner1)?);
    cfg.send(ClientMessage::SetWindowMono {
        window: inner1,
        mono: true,
    })?;
    client.sync().await;
    tassert!(window_mono(inner1)?);
    tassert!(window_container_mono(inner, JcContainerTarget::Parent)?);
    cfg.send(ClientMessage::SetWindowContainerMono {
        window: container,
        target: JcContainerTarget::Itself,
        mono: false,
    })?;
    client.sync().await;
    tassert!(!window_container_mono(
        container,
        JcContainerTarget::Itself
    )?);

    let window_mono_style = |window, target| -> TestResult<JcMonoStyle> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetWindowContainerMonoStyle { window, target },
            GetWindowMonoStyle { style }
        ))
    };
    tassert_eq!(
        window_mono_style(container, JcContainerTarget::Itself)?,
        JcMonoStyle::Tabbed,
    );
    cfg.send(ClientMessage::SetWindowContainerMonoStyle {
        window: inner1,
        target: JcContainerTarget::Parent,
        style: JcMonoStyle::Stacked,
    })?;
    tassert_eq!(
        window_mono_style(container, JcContainerTarget::Itself)?,
        JcMonoStyle::Stacked,
    );
    cfg.send(ClientMessage::SetWindowContainerMonoStyle {
        window: missing,
        target: JcContainerTarget::Parent,
        style: JcMonoStyle::Stacked,
    })?;

    tassert_eq!(children(container)?, vec![inner, inner1]);
    cfg.send(ClientMessage::WindowMove {
        window: inner1,
        direction: Direction::Left,
    })?;
    client.sync().await;
    // The root is left with only `inner`, which replaces it.
    tassert!(!exists(container)?);
    tassert_eq!(cfg.get_window_parent(inner)?, Window(0));
    tassert_eq!(cfg.get_window_parent(inner1)?, inner);
    cfg.send(ClientMessage::WindowMove {
        window: inner,
        direction: Direction::Right,
    })?;
    cfg.send(ClientMessage::WindowMove {
        window: missing,
        direction: Direction::Right,
    })?;

    let fullscreen = |window| -> TestResult<bool> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetWindowFullscreen { window },
            GetWindowFullscreen { fullscreen }
        ))
    };
    tassert!(!fullscreen(window1)?);
    cfg.send(ClientMessage::SetWindowFullscreen {
        window: window1,
        fullscreen: true,
    })?;
    client.sync().await;
    tassert!(fullscreen(window1)?);
    cfg.send(ClientMessage::SetWindowFullscreen {
        window: window1,
        fullscreen: false,
    })?;
    client.sync().await;
    tassert!(!fullscreen(window1)?);

    cfg.send(ClientMessage::SeatFocusWindow {
        seat,
        window: window2,
    })?;
    client.sync().await;
    tassert_eq!(cfg.get_keyboard_window(ds.seat.id())?, window2);
    cfg.send(ClientMessage::SeatFocusWindow {
        seat,
        window: window1,
    })?;
    client.sync().await;
    tassert_eq!(cfg.get_keyboard_window(ds.seat.id())?, window1);

    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;
    let window3 = cfg.get_keyboard_window(ds.seat.id())?;
    cfg.set_window_workspace(window3, "config-window-requests-hidden")?;
    client.sync().await;
    tassert!(!visible(window3)?);
    let hidden = cfg.get_workspace("config-window-requests-hidden")?;
    tassert_eq!(window_workspace(window3)?, hidden);
    tassert_eq!(workspace_window(hidden)?, cfg.get_window_parent(window3)?);
    cfg.send(ClientMessage::SeatFocusWindow {
        seat,
        window: window3,
    })?;
    client.sync().await;
    tassert_ne!(cfg.get_keyboard_window(ds.seat.id())?, window3);
    cfg.send(ClientMessage::SeatFocusWindow {
        seat,
        window: missing,
    })?;

    tassert!(!w1.tl.core.close_requested.get());
    cfg.send(ClientMessage::WindowClose { window: window1 })?;
    client.sync().await;
    tassert!(w1.tl.core.close_requested.get());
    cfg.send(ClientMessage::WindowClose { window: missing })?;

    w3.tl.core.destroy();
    client.sync().await;
    tassert!(!exists(window3)?);
    tassert_eq!(window_workspace(window2)?, workspace);

    Ok(())
}
