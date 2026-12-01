use crate::client::CAP_LAYER_SHELL;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::_private::ClientCriterionIpc;
use jay_config::_private::ClientCriterionStringField;
use jay_config::_private::GenericCriterionIpc;
use jay_config::_private::WindowCriterionIpc;
use jay_config::_private::WindowCriterionStringField;
use jay_config::_private::ipc::ClientMessage;
use jay_config::Workspace;
use jay_config::client::CC_DATA_CONTROL;
use jay_config::client::CC_LAYER_SHELL;
use jay_config::client::Client;
use jay_config::client::ClientMatcher;
use jay_config::input::Seat;
use jay_config::window::JcTileState;
use jay_config::window::NO_CONTENT_TYPE;
use jay_config::window::Window;
use jay_config::window::WindowMatcher;
use jay_config::window::XDG_TOPLEVEL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = Seat(ds.seat.id().raw() as _);
    let cfg = &run.cfg;
    let none_w: Vec<Window> = vec![];
    let none_c: Vec<Client> = vec![];

    let create_cm = |criterion| -> TestResult<ClientMatcher> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::CreateClientMatcher { criterion },
            CreateClientMatcher { matcher }
        ))
    };
    let client_string = |field, string: &str, regex| ClientCriterionIpc::String {
        string: string.to_string(),
        field,
        regex,
    };
    let missing_cm = ClientMatcher(u64::MAX);

    let client = run.create_client()?;
    let xclient = run.create_xwayland_client()?;
    let client_id = Client(client.client.id.raw());
    let xclient_id = Client(xclient.client.id.raw());
    let mut both = vec![client_id, xclient_id];
    both.sort_by_key(|c| c.0);

    let pid = create_cm(ClientCriterionIpc::Pid(uapi::getpid()))?;
    let uid = create_cm(ClientCriterionIpc::Uid(uapi::getuid() as i32))?;
    let xwayland = create_cm(ClientCriterionIpc::IsXwayland)?;
    let sandboxed = create_cm(ClientCriterionIpc::Sandboxed)?;
    let comm = create_cm(client_string(ClientCriterionStringField::Comm, ".*", true))?;
    let exe = create_cm(client_string(ClientCriterionStringField::Exe, ".+", true))?;
    let tag = create_cm(client_string(ClientCriterionStringField::Tag, "tag", false))?;
    let engine = create_cm(client_string(
        ClientCriterionStringField::SandboxEngine,
        "engine",
        false,
    ))?;
    let app_id = create_cm(client_string(
        ClientCriterionStringField::SandboxAppId,
        "app",
        false,
    ))?;
    let instance_id = create_cm(client_string(
        ClientCriterionStringField::SandboxInstanceId,
        "instance",
        false,
    ))?;
    let pid2 = create_cm(ClientCriterionIpc::Pid(uapi::getpid()))?;
    tassert_ne!(pid, pid2);
    let not_xwayland = create_cm(ClientCriterionIpc::Generic(GenericCriterionIpc::Not(
        xwayland,
    )))?;
    let same = create_cm(ClientCriterionIpc::Generic(GenericCriterionIpc::Matcher(
        xwayland,
    )))?;
    let all = create_cm(ClientCriterionIpc::Generic(GenericCriterionIpc::List {
        list: vec![xwayland, pid],
        all: true,
    }))?;
    let all2 = create_cm(ClientCriterionIpc::Generic(GenericCriterionIpc::List {
        list: vec![pid, xwayland],
        all: true,
    }))?;
    let exactly = create_cm(ClientCriterionIpc::Generic(GenericCriterionIpc::Exactly {
        list: vec![xwayland, pid, sandboxed],
        num: 1,
    }))?;
    cfg.send(ClientMessage::CreateClientMatcher {
        criterion: client_string(ClientCriterionStringField::Comm, "(", true),
    })?;
    tassert!(!cfg.has_pending_response());
    for generic in [
        GenericCriterionIpc::Matcher(missing_cm),
        GenericCriterionIpc::Not(missing_cm),
        GenericCriterionIpc::List {
            list: vec![pid, missing_cm],
            all: false,
        },
        GenericCriterionIpc::Exactly {
            list: vec![pid, missing_cm],
            num: 1,
        },
    ] {
        cfg.send(ClientMessage::CreateClientMatcher {
            criterion: ClientCriterionIpc::Generic(generic),
        })?;
        tassert!(!cfg.has_pending_response());
    }

    let expectations = [
        (pid, both.clone()),
        (uid, both.clone()),
        (xwayland, vec![xclient_id]),
        (sandboxed, none_c.clone()),
        (comm, both.clone()),
        (exe, both.clone()),
        (tag, none_c.clone()),
        (engine, none_c.clone()),
        (app_id, none_c.clone()),
        (instance_id, none_c.clone()),
        (pid2, both.clone()),
        (not_xwayland, vec![client_id]),
        (same, vec![xclient_id]),
        (all, vec![xclient_id]),
        (all2, vec![xclient_id]),
        (exactly, vec![client_id]),
    ];
    for (matcher, _) in &expectations {
        cfg.send(ClientMessage::EnableClientMatcherEvents { matcher: *matcher })?;
    }
    cfg.send(ClientMessage::EnableClientMatcherEvents { matcher: pid })?;
    cfg.send(ClientMessage::EnableClientMatcherEvents {
        matcher: missing_cm,
    })?;
    client.sync().await;
    for (matcher, expected) in &expectations {
        tassert_eq!(&cfg.matched_clients(*matcher), expected);
    }

    let client_exists = |client| -> TestResult<bool> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::ClientExists { client },
            ClientExists { exists }
        ))
    };
    let is_xwayland = |client| -> TestResult<bool> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::ClientIsXwayland { client },
            ClientIsXwayland { is_xwayland }
        ))
    };
    let clients = cfg_reply!(cfg, ClientMessage::GetClients, GetClients { clients });
    tassert!(clients.contains(&client_id));
    tassert!(clients.contains(&xclient_id));
    tassert!(client_exists(client_id)?);
    tassert!(!client_exists(Client(u64::MAX))?);
    tassert!(!is_xwayland(client_id)?);
    tassert!(is_xwayland(xclient_id)?);
    cfg.send(ClientMessage::ClientIsXwayland {
        client: Client(u64::MAX),
    })?;
    tassert!(!cfg.has_pending_response());

    cfg.send(ClientMessage::ClientKill { client: xclient_id })?;
    cfg.send(ClientMessage::ClientKill {
        client: Client(u64::MAX),
    })?;
    client.sync().await;
    tassert!(!client_exists(xclient_id)?);
    tassert_eq!(cfg.matched_clients(pid), vec![client_id]);

    cfg.send(ClientMessage::DestroyClientMatcher { matcher: pid2 })?;
    cfg.send(ClientMessage::EnableClientMatcherEvents { matcher: pid2 })?;
    cfg.send(ClientMessage::SetClientMatcherCapabilities {
        matcher: missing_cm,
        caps: CC_DATA_CONTROL,
    })?;
    cfg.send(ClientMessage::SetClientMatcherBoundingCapabilities {
        matcher: missing_cm,
        caps: CC_LAYER_SHELL,
    })?;
    cfg.send(ClientMessage::SetClientMatcherCapabilities {
        matcher: pid,
        caps: CC_DATA_CONTROL,
    })?;
    cfg.send(ClientMessage::SetClientMatcherBoundingCapabilities {
        matcher: pid,
        caps: CC_LAYER_SHELL,
    })?;
    cfg.send(ClientMessage::SetClientMatcherCapabilities {
        matcher: sandboxed,
        caps: CC_LAYER_SHELL,
    })?;
    cfg.send(ClientMessage::SetClientMatcherBoundingCapabilities {
        matcher: sandboxed,
        caps: CC_DATA_CONTROL,
    })?;
    let restricted = run.create_client()?;
    tassert_eq!(
        restricted.client.bounding_caps_for_children.get(),
        CAP_LAYER_SHELL,
    );

    let create_wm = |criterion| -> TestResult<WindowMatcher> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::CreateWindowMatcher { criterion },
            CreateWindowMatcher { matcher }
        ))
    };
    let window_string = |field, string: &str| WindowCriterionIpc::String {
        string: string.to_string(),
        field,
        regex: false,
    };
    let missing_wm = WindowMatcher(u64::MAX);

    let nofocus = create_wm(window_string(WindowCriterionStringField::Title, "nofocus"))?;
    let floater = create_wm(window_string(WindowCriterionStringField::Title, "floater"))?;
    cfg.send(ClientMessage::SetWindowMatcherAutoFocus {
        matcher: nofocus,
        auto_focus: false,
    })?;
    cfg.send(ClientMessage::SetWindowMatcherAutoFocus {
        matcher: floater,
        auto_focus: true,
    })?;
    cfg.send(ClientMessage::SetWindowMatcherInitialTileState {
        matcher: floater,
        tile_state: JcTileState::Floating,
    })?;
    cfg.send(ClientMessage::SetWindowMatcherInitialFloatingSize {
        matcher: floater,
        width: 0,
        height: 100,
    })?;
    cfg.send(ClientMessage::SetWindowMatcherInitialFloatingSize {
        matcher: floater,
        width: 150,
        height: 0,
    })?;
    cfg.send(ClientMessage::SetWindowMatcherInitialFloatingSize {
        matcher: floater,
        width: 150,
        height: 120,
    })?;
    cfg.send(ClientMessage::SetWindowMatcherInitialFloatingPosition {
        matcher: floater,
        x: 30,
        y: 40,
    })?;
    cfg.send(ClientMessage::SetWindowMatcherAutoFocus {
        matcher: missing_wm,
        auto_focus: false,
    })?;
    cfg.send(ClientMessage::SetWindowMatcherInitialTileState {
        matcher: missing_wm,
        tile_state: JcTileState::Tiled,
    })?;
    cfg.send(ClientMessage::SetWindowMatcherInitialFloatingSize {
        matcher: missing_wm,
        width: 1,
        height: 1,
    })?;
    cfg.send(ClientMessage::SetWindowMatcherInitialFloatingPosition {
        matcher: missing_wm,
        x: 1,
        y: 1,
    })?;

    let w1 = client.create_window().await?;
    w1.tl.core.set_title("first");
    client.send_xdg_toplevel_set_app_id(w1.tl.core.id, "first-app");
    w1.map2().await?;
    client.sync().await;
    let window1 = cfg.get_keyboard_window(ds.seat.id())?;

    let w2 = client.create_window().await?;
    w2.tl.core.set_title("nofocus");
    w2.map2().await?;
    client.sync().await;
    tassert_eq!(cfg.get_keyboard_window(ds.seat.id())?, window1);
    tassert!(w2.tl.server.tl_data().parent.get().is_some());

    let w3 = client.create_window().await?;
    w3.tl.core.set_title("floater");
    w3.map2().await?;
    client.sync().await;
    let window3 = cfg.get_keyboard_window(ds.seat.id())?;
    tassert_ne!(window3, window1);
    w3.tl.float_parent()?;
    let output_pos = ds.output.node_absolute_position(LiveTL);
    let w3_pos = w3.tl.server.node_absolute_position(LiveTL);
    tassert_eq!(w3_pos.x1(), output_pos.x1() + 30);
    tassert_eq!(w3_pos.y1(), output_pos.y1() + 40);
    tassert_eq!(w3_pos.width(), 150);
    tassert_eq!(w3_pos.height(), 120);

    cfg.send(ClientMessage::SeatFocusWindow {
        seat,
        window: window1,
    })?;
    client.sync().await;
    let window2 = cfg.get_window_parent(window1)?;
    let window2 = {
        let children = cfg_reply!(
            cfg,
            ClientMessage::GetWindowChildren { window: window2 },
            GetWindowChildren { windows }
        );
        match children.into_iter().find(|w| *w != window1) {
            Some(w) => w,
            None => bail!("nofocus window not found"),
        }
    };

    let ws_name = match w1.tl.server.tl_data().workspace[LiveTL].get() {
        Some(ws) => ws.name.to_string(),
        None => bail!("window has no workspace"),
    };
    let workspace = cfg.get_workspace(&ws_name)?;

    let title = create_wm(window_string(WindowCriterionStringField::Title, "first"))?;
    let app = create_wm(window_string(
        WindowCriterionStringField::AppId,
        "first-app",
    ))?;
    let wtag = create_wm(window_string(WindowCriterionStringField::Tag, "tag"))?;
    let class = create_wm(window_string(WindowCriterionStringField::XClass, "class"))?;
    let instance = create_wm(window_string(
        WindowCriterionStringField::XInstance,
        "instance",
    ))?;
    let role = create_wm(window_string(WindowCriterionStringField::XRole, "role"))?;
    let ws_string = create_wm(window_string(
        WindowCriterionStringField::Workspace,
        &ws_name,
    ))?;
    let types = create_wm(WindowCriterionIpc::Types(XDG_TOPLEVEL))?;
    let by_client = create_wm(WindowCriterionIpc::Client(not_xwayland))?;
    let floating = create_wm(WindowCriterionIpc::Floating)?;
    let visible = create_wm(WindowCriterionIpc::Visible)?;
    let urgent = create_wm(WindowCriterionIpc::Urgent)?;
    let focus = create_wm(WindowCriterionIpc::SeatFocus(seat))?;
    let fullscreen = create_wm(WindowCriterionIpc::Fullscreen)?;
    let just_mapped = create_wm(WindowCriterionIpc::JustMapped)?;
    let ws_container = create_wm(WindowCriterionIpc::IsWorkspaceContainer)?;
    let ws = create_wm(WindowCriterionIpc::Workspace(workspace))?;
    let content = create_wm(WindowCriterionIpc::ContentTypes(NO_CONTENT_TYPE))?;
    let title2 = create_wm(window_string(WindowCriterionStringField::Title, "first"))?;
    tassert_ne!(title, title2);
    let not_floating = create_wm(WindowCriterionIpc::Generic(GenericCriterionIpc::Not(
        floating,
    )))?;
    let same_title = create_wm(WindowCriterionIpc::Generic(GenericCriterionIpc::Matcher(
        title,
    )))?;
    let any = create_wm(WindowCriterionIpc::Generic(GenericCriterionIpc::List {
        list: vec![floating, title],
        all: false,
    }))?;
    let any2 = create_wm(WindowCriterionIpc::Generic(GenericCriterionIpc::List {
        list: vec![title, floating],
        all: false,
    }))?;
    let exactly = create_wm(WindowCriterionIpc::Generic(GenericCriterionIpc::Exactly {
        list: vec![floating, title, app],
        num: 2,
    }))?;
    for criterion in [
        WindowCriterionIpc::Client(missing_cm),
        WindowCriterionIpc::SeatFocus(Seat(u64::MAX)),
        WindowCriterionIpc::Workspace(Workspace(u64::MAX)),
        WindowCriterionIpc::Generic(GenericCriterionIpc::Not(missing_wm)),
    ] {
        cfg.send(ClientMessage::CreateWindowMatcher { criterion })?;
        tassert!(!cfg.has_pending_response());
    }

    let mut all_windows = vec![window1, window2, window3];
    all_windows.sort_by_key(|w| w.0);
    let mut tiled = vec![window1, window2];
    tiled.sort_by_key(|w| w.0);
    let expectations = [
        (title, vec![window1]),
        (app, vec![window1]),
        (wtag, none_w.clone()),
        (class, none_w.clone()),
        (instance, none_w.clone()),
        (role, none_w.clone()),
        (ws_string, all_windows.clone()),
        (types, all_windows.clone()),
        (by_client, all_windows.clone()),
        (floating, vec![window3]),
        (visible, all_windows.clone()),
        (urgent, none_w.clone()),
        (focus, vec![window1]),
        (fullscreen, none_w.clone()),
        (ws_container, none_w.clone()),
        (ws, all_windows.clone()),
        (content, all_windows.clone()),
        (title2, vec![window1]),
        (not_floating, tiled.clone()),
        (same_title, vec![window1]),
        (any, vec![window1, window3]),
        (any2, vec![window1, window3]),
        (exactly, vec![window1]),
    ];
    for (matcher, _) in &expectations {
        cfg.enable_window_matcher_events(*matcher)?;
    }
    cfg.enable_window_matcher_events(just_mapped)?;
    cfg.enable_window_matcher_events(title)?;
    cfg.send(ClientMessage::EnableWindowMatcherEvents {
        matcher: missing_wm,
    })?;
    client.sync().await;
    for (matcher, expected) in &expectations {
        tassert_eq!(&cfg.matched_windows(*matcher), expected);
    }

    cfg.send(ClientMessage::SetWindowFullscreen {
        window: window1,
        fullscreen: true,
    })?;
    client.sync().await;
    tassert_eq!(cfg.matched_windows(fullscreen), vec![window1]);

    cfg.send(ClientMessage::DestroyWindowMatcher { matcher: title2 })?;
    cfg.send(ClientMessage::SetWindowMatcherAutoFocus {
        matcher: title2,
        auto_focus: false,
    })?;
    cfg.send(ClientMessage::DestroyWindowMatcher { matcher: floater })?;
    let w4 = client.create_window().await?;
    w4.tl.core.set_title("floater");
    w4.map2().await?;
    client.sync().await;
    tassert!(w4.tl.container_parent().is_ok());

    Ok(())
}
