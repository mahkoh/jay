use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainerMonoStyle;
use crate::tree::ContainerSplit;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::_private::ipc::ClientMessage;
use jay_config::Axis;
use jay_config::Direction;
use jay_config::JcContainerTarget;
use jay_config::JcRelativeAxis;
use jay_config::window::JcMonoStyle;
use jay_config::window::Window;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let cfg = &run.cfg;
    let seat = ds.seat.id();
    let missing = Window(9999);

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    client.sync().await;
    let win1 = cfg.get_keyboard_window(seat)?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    client.sync().await;
    let win2 = cfg.get_keyboard_window(seat)?;
    tassert_ne!(win1, win2);
    let container = w1.tl.container_parent()?;

    let get_fullscreen = |window| -> TestResult<bool> {
        Ok(tresponse!(
            cfg.reply(ClientMessage::GetWindowFullscreen { window })?,
            GetWindowFullscreen { fullscreen }
        ))
    };
    let get_mono = |window, target: Option<JcContainerTarget>| -> TestResult<bool> {
        let msg = match target {
            None => ClientMessage::GetWindowMono { window },
            Some(target) => ClientMessage::GetWindowContainerMono { window, target },
        };
        Ok(tresponse!(cfg.reply(msg)?, GetWindowMono { mono }))
    };
    let get_split = |window, target: Option<JcContainerTarget>| -> TestResult<Axis> {
        let msg = match target {
            None => ClientMessage::GetWindowSplit { window },
            Some(target) => ClientMessage::GetWindowContainerSplit { window, target },
        };
        Ok(tresponse!(cfg.reply(msg)?, GetWindowSplit { axis }))
    };
    let get_mono_style = |window, target| -> TestResult<JcMonoStyle> {
        Ok(tresponse!(
            cfg.reply(ClientMessage::GetWindowContainerMonoStyle { window, target })?,
            GetWindowMonoStyle { style }
        ))
    };

    tassert!(!get_fullscreen(win1)?);
    cfg.send_msg(ClientMessage::SetWindowFullscreen {
        window: win1,
        fullscreen: true,
    })?;
    client.sync().await;
    tassert!(get_fullscreen(win1)?);
    cfg.send_msg(ClientMessage::SetWindowFullscreen {
        window: win1,
        fullscreen: false,
    })?;
    client.sync().await;
    tassert!(!get_fullscreen(win1)?);

    tassert_eq!(
        container.child_ids(),
        vec![w1.tl.server.node_id(), w2.tl.server.node_id()]
    );
    cfg.send_msg(ClientMessage::WindowMove {
        window: win2,
        direction: Direction::Left,
    })?;
    client.sync().await;
    tassert_eq!(
        container.child_ids(),
        vec![w2.tl.server.node_id(), w1.tl.server.node_id()]
    );

    tassert!(!get_mono(win1, None)?);
    cfg.send_msg(ClientMessage::SetWindowMono {
        window: win1,
        mono: true,
    })?;
    client.sync().await;
    tassert!(get_mono(win1, None)?);
    tassert!(container.node_state[LiveTL].mono_child.is_some());
    cfg.send_msg(ClientMessage::SetWindowContainerMono {
        window: win1,
        target: JcContainerTarget::Parent,
        mono: false,
    })?;
    client.sync().await;
    tassert!(!get_mono(win1, Some(JcContainerTarget::Parent))?);
    tassert!(container.node_state[LiveTL].mono_child.is_none());

    tassert_eq!(get_split(win1, None)?, Axis::Horizontal);
    cfg.send_msg(ClientMessage::SetWindowSplit {
        window: win1,
        axis: Axis::Vertical,
    })?;
    client.sync().await;
    tassert_eq!(get_split(win1, None)?, Axis::Vertical);
    tassert_eq!(
        container.node_state[LiveTL].split.get(),
        ContainerSplit::Vertical
    );
    cfg.send_msg(ClientMessage::SetWindowContainerSplit {
        window: win1,
        target: JcContainerTarget::Parent,
        axis: Axis::Horizontal,
    })?;
    client.sync().await;
    tassert_eq!(
        get_split(win1, Some(JcContainerTarget::Parent))?,
        Axis::Horizontal
    );

    tassert_eq!(
        get_mono_style(win1, JcContainerTarget::Parent)?,
        JcMonoStyle::Tabbed
    );
    cfg.send_msg(ClientMessage::SetWindowContainerMonoStyle {
        window: win1,
        target: JcContainerTarget::Parent,
        style: JcMonoStyle::Stacked,
    })?;
    client.sync().await;
    tassert_eq!(
        get_mono_style(win1, JcContainerTarget::Parent)?,
        JcMonoStyle::Stacked
    );
    tassert_eq!(
        container.node_state[LiveTL].mono_style.get(),
        ContainerMonoStyle::Stacked
    );

    let rect = w1.tl.server.node_absolute_position(LiveTL);
    tassert!(rect.height() > rect.width());
    cfg.send_msg(ClientMessage::CreateWindowSplitRelative {
        window: win1,
        axis: JcRelativeAxis::Minor,
    })?;
    client.sync().await;
    let nested = w1.tl.container_parent()?;
    tassert_ne!(nested.node_id(), container.node_id());
    tassert_eq!(
        nested.node_state[LiveTL].split.get(),
        ContainerSplit::Horizontal
    );
    cfg.send_msg(ClientMessage::SetWindowContainerSplitRelative {
        window: win1,
        target: JcContainerTarget::Parent,
        axis: JcRelativeAxis::Major,
    })?;
    client.sync().await;
    tassert_eq!(
        nested.node_state[LiveTL].split.get(),
        ContainerSplit::Vertical
    );

    w2.set_floating(true);
    client.sync().await;
    tassert!(!get_mono(win2, None)?);
    tassert_eq!(get_split(win2, None)?, Axis::Horizontal);
    tassert_eq!(
        get_mono_style(win2, JcContainerTarget::Parent)?,
        JcMonoStyle::Tabbed
    );
    cfg.send_msg(ClientMessage::SetWindowSplit {
        window: win2,
        axis: Axis::Vertical,
    })?;
    cfg.send_msg(ClientMessage::SetWindowMono {
        window: win2,
        mono: true,
    })?;
    cfg.send_msg(ClientMessage::SetWindowContainerMonoStyle {
        window: win2,
        target: JcContainerTarget::Parent,
        style: JcMonoStyle::Stacked,
    })?;
    cfg.send_msg(ClientMessage::SetWindowContainerSplitRelative {
        window: win2,
        target: JcContainerTarget::Parent,
        axis: JcRelativeAxis::Major,
    })?;
    let float = w2.tl.float_parent()?;
    cfg.send_msg(ClientMessage::WindowMove {
        window: win2,
        direction: Direction::Left,
    })?;
    client.sync().await;
    tassert_eq!(w2.tl.float_parent()?.node_id(), float.node_id());

    cfg.send_msg(ClientMessage::WindowClose { window: win2 })?;
    client.sync().await;
    tassert!(w2.tl.core.close_requested.get());
    tassert!(!w1.tl.core.close_requested.get());

    for msg in [
        ClientMessage::GetWindowFullscreen { window: missing },
        ClientMessage::SetWindowFullscreen {
            window: missing,
            fullscreen: true,
        },
        ClientMessage::WindowClose { window: missing },
        ClientMessage::WindowMove {
            window: missing,
            direction: Direction::Left,
        },
        ClientMessage::GetWindowMono { window: missing },
        ClientMessage::SetWindowMono {
            window: missing,
            mono: true,
        },
        ClientMessage::GetWindowSplit { window: missing },
        ClientMessage::SetWindowSplit {
            window: missing,
            axis: Axis::Vertical,
        },
        ClientMessage::CreateWindowSplitRelative {
            window: missing,
            axis: JcRelativeAxis::Major,
        },
        ClientMessage::SetWindowContainerSplitRelative {
            window: missing,
            target: JcContainerTarget::Parent,
            axis: JcRelativeAxis::Major,
        },
        ClientMessage::GetWindowContainerMonoStyle {
            window: missing,
            target: JcContainerTarget::Parent,
        },
        ClientMessage::SetWindowContainerMonoStyle {
            window: missing,
            target: JcContainerTarget::Parent,
            style: JcMonoStyle::Tabbed,
        },
        ClientMessage::GetWindowFloatPinned { window: missing },
        ClientMessage::SetWindowFloatPinned {
            window: missing,
            pinned: true,
        },
    ] {
        cfg.send_msg(msg)?;
    }

    Ok(())
}
