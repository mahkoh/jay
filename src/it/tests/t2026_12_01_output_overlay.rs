use crate::backend::BackendConnectorState;
use crate::backend::Connector;
use crate::backend::Mode;
use crate::backend::transaction::ConnectorTransaction;
use crate::format::XRGB8888;
use crate::ifs::wl_seat::BTN_LEFT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::ContainingNode;
use crate::tree::NodeBase;
use crate::tree::OutputNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::virtual_output::VirtualOutput;
use crate::wire::WlOutputId;
use std::rc::Rc;

testcase!();

async fn create_output(
    run: &TestRun,
    name: &str,
) -> TestResult<(Rc<VirtualOutput>, Rc<OutputNode>)> {
    let vo = run.state.virtual_outputs.get_or_create(&run.state, name);
    let mut ct = ConnectorTransaction::new(&run.state);
    ct.add(
        &(vo.clone() as _),
        BackendConnectorState {
            serial: run.state.backend_connector_state_serials.next(),
            enabled: true,
            active: true,
            mode: Mode {
                width: 800,
                height: 600,
                refresh_rate_millihz: 0,
            },
            non_desktop_override: None,
            vrr: true,
            tearing: false,
            format: XRGB8888,
            color_space: Default::default(),
            eotf: Default::default(),
            gamma_lut: Default::default(),
        },
    )?;
    ct.prepare()?.apply()?.commit();
    run.sync().await;
    let Some(node) = run.state.root.outputs.get(&vo.id()) else {
        bail!("Virtual output has no output node");
    };
    Ok((vo, node))
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let output = &ds.output;
    let seat = &ds.seat;
    run.cfg.show_workspace(seat.id(), "1")?;
    let client = run.create_client()?;
    let dummy = run.state.dummy_output.get().unwrap();

    let (_vo, vo_node) = create_output(&run, "second").await?;
    vo_node.set_position(800, 0);
    run.sync().await;
    tassert!(vo_node.node_state[LiveTL].workspace.is_none());

    let empty = run.state.create_overlay_workspace("empty");
    run.state.show_workspace2(None, &vo_node, &empty);
    tassert_eq!(vo_node.node_state[LiveTL].overlay.id(), Some(empty.id));
    tassert!(!vo_node.show_workspace(&empty));
    run.state.idle().await;
    {
        let rd = vo_node.render_data.borrow();
        tassert_eq!(rd.titles.len(), 1);
        tassert_eq!(rd.titles[0].icon_x, Some(0));
        tassert!(rd.overlay_workspace.is_some());
    }
    vo_node.hide_overlay();
    tassert!(vo_node.node_state[LiveTL].overlay.is_none());
    tassert!(vo_node.workspace().is_none());
    tassert!(!run.state.workspaces.contains("empty"));

    let (x, y) = vo_node.node_state[LiveTL].pos.get().center();
    ds.move_to(x, y);
    ds.mouse.click(BTN_LEFT);
    run.sync().await;
    let Some(generated) = vo_node.node_state[LiveTL].workspace.get() else {
        bail!("Clicking the output did not create a workspace");
    };
    tassert_eq!(generated.node_state[LiveTL].output.get().id, vo_node.id);
    let (x, y) = output.node_state[LiveTL].pos.get().center();
    ds.move_to(x, y);
    run.sync().await;

    let shared = run.state.create_overlay_workspace("shared");
    run.state.show_workspace2(Some(seat), output, &shared);
    let shared_window = client.create_window().await?;
    shared_window.map().await?;
    tassert_eq!(shared_window.workspace_id(), Some(shared.id));
    run.state.show_workspace2(None, &vo_node, &shared);
    tassert!(output.node_state[LiveTL].overlay.is_none());
    tassert_eq!(vo_node.node_state[LiveTL].overlay.id(), Some(shared.id));
    tassert_eq!(shared.node_state[LiveTL].output.get().id, vo_node.id);
    tassert!(shared_window.tl.server.node_visible(LiveTL));
    vo_node.hide_overlay();
    tassert!(!shared_window.tl.server.node_visible(LiveTL));

    let normal_window = client.create_window().await?;
    normal_window.map().await?;
    let Some(ws1) = output.node_state[LiveTL].workspace.get() else {
        bail!("Output has no workspace");
    };
    tassert_eq!(normal_window.workspace_id(), Some(ws1.id));
    run.cfg.set_fullscreen(seat.id(), true)?;
    tassert!(normal_window.tl.server.tl_data().is_fullscreen[LiveTL].get());
    run.cfg.show_workspace(seat.id(), "x")?;
    tassert!(!output.has_fullscreen(LiveTL));
    run.cfg.show_workspace(seat.id(), "1")?;
    tassert!(output.has_fullscreen(LiveTL));
    tassert_eq!(
        normal_window.tl.server.node_absolute_position(LiveTL),
        output.node_state[LiveTL].pos.get()
    );
    output.set_position(0, 100);
    tassert_eq!(
        normal_window.tl.server.node_absolute_position(LiveTL),
        output.node_state[LiveTL].pos.get()
    );
    tassert_eq!(output.node_state[LiveTL].pos.get().y1(), 100);
    output.set_position(0, 0);
    run.cfg.set_fullscreen(seat.id(), false)?;
    tassert!(!output.has_fullscreen(LiveTL));

    let fs = run.state.create_overlay_workspace("fs");
    run.state.show_workspace2(Some(seat), output, &fs);
    let fs_window = client.create_window().await?;
    fs_window.map().await?;
    tassert_eq!(fs_window.workspace_id(), Some(fs.id));
    run.cfg.set_fullscreen(seat.id(), true)?;
    tassert!(fs.node_state[LiveTL].fullscreen.is_some());
    tassert!(output.has_fullscreen(LiveTL));
    run.cfg.show_workspace(seat.id(), "x")?;
    tassert_eq!(output.node_state[LiveTL].overlay.id(), Some(fs.id));
    tassert!(output.has_fullscreen(LiveTL));
    output.hide_overlay();
    tassert!(!output.has_fullscreen(LiveTL));
    tassert_eq!(fs.node_state[LiveTL].output.get().id, dummy.id);
    run.state.show_workspace2(None, output, &fs);
    tassert!(output.has_fullscreen(LiveTL));
    tassert_eq!(
        fs_window.tl.server.node_absolute_position(LiveTL),
        output.node_state[LiveTL].pos.get()
    );
    output.hide_overlay();

    run.cfg.show_workspace(seat.id(), "1")?;
    normal_window.set_floating(true);
    client.sync().await;
    let float = normal_window.tl.float_parent()?;
    float.clone().cnode_set_pinned(true);
    client.sync().await;
    tassert!(output.pinned.is_not_empty());
    let p1 = run.state.create_overlay_workspace("p1");
    let p2 = run.state.create_overlay_workspace("p2");
    run.state.show_workspace2(None, output, &p1);
    run.state.show_workspace2(None, output, &p2);
    tassert!(!run.state.workspaces.contains("p1"));
    output.hide_overlay();
    tassert!(!run.state.workspaces.contains("p2"));
    tassert_eq!(normal_window.workspace_id(), Some(ws1.id));
    tassert!(float.node_visible(LiveTL));
    float.clone().cnode_set_pinned(false);
    client.sync().await;

    let hidden = run.state.create_overlay_workspace("hidden");
    run.state.show_workspace2(Some(seat), output, &hidden);
    let hidden1 = client.create_window().await?;
    hidden1.map().await?;
    let hidden2 = client.create_window().await?;
    hidden2.map().await?;
    tassert_eq!(hidden1.workspace_id(), Some(hidden.id));
    tassert_eq!(hidden2.workspace_id(), Some(hidden.id));
    output.hide_overlay();
    tassert_eq!(hidden.node_state[LiveTL].output.get().id, dummy.id);
    tassert!(dummy.workspaces.is_empty());
    client.send_xdg_toplevel_set_fullscreen(hidden1.tl.core.id, WlOutputId::NONE);
    client.sync().await;
    let Some(dummy_ws) = dummy.workspaces.iter_valid(LiveTL).last() else {
        bail!("Dummy output has no workspace");
    };
    tassert_eq!(hidden1.workspace_id(), Some(dummy_ws.id));
    client.send_xdg_toplevel_set_fullscreen(hidden2.tl.core.id, WlOutputId::NONE);
    client.sync().await;
    tassert_eq!(hidden2.workspace_id(), Some(hidden.id));
    tassert_eq!(dummy.workspaces.iter_valid(LiveTL).count(), 1);
    tassert!(dummy.node_state[LiveTL].workspace.is_none());

    Ok(())
}
