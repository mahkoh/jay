use crate::backend::HardwareCursor;
use crate::gfx_api::ScalingFilter;
use crate::ifs::wl_output::BlendSpace;
use crate::ifs::wl_output::PersistentOutputState;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::scale::Scale;
use crate::theme::Color;
use crate::theme::ThemeColored;
use crate::tree::NodeBase;
use crate::tree::NodeLayerLink;
use crate::tree::NodeLocation;
use crate::tree::NodeVisitorBase;
use crate::tree::OutputNode;
use crate::tree::OutputNodeId;
use crate::tree::OutputNodeOrPersistent;
use crate::tree::TearingMode;
use crate::tree::TearingSurfaceRequirements;
use crate::tree::Transform;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::VrrContentTypeRequirements;
use crate::tree::VrrMode;
use crate::tree::VrrSurfaceRequirements;
use crate::tree::WorkspaceNode;
use jay_config::video::TearingMode as ConfigTearingMode;
use jay_config::video::VrrMode as ConfigVrrMode;
use std::cell::Cell;
use std::rc::Rc;

testcase!();

#[derive(Debug, Default)]
struct TestHardwareCursor {
    damaged: Cell<u32>,
}

impl HardwareCursor for TestHardwareCursor {
    fn damage(&self) {
        self.damaged.set(self.damaged.get() + 1);
    }
}

#[derive(Default)]
struct Visitor {
    outputs: Vec<OutputNodeId>,
    workspaces: Vec<String>,
}

impl NodeVisitorBase for Visitor {
    fn visit_output(&mut self, node: &Rc<OutputNode>) {
        self.outputs.push(node.id);
    }

    fn visit_workspace(&mut self, node: &Rc<WorkspaceNode>) {
        self.workspaces.push(node.name.to_string());
    }
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;
    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    client.sync().await;

    let output = &ds.output;
    let Some(dummy) = run.state.dummy_output.get() else {
        bail!("no dummy output");
    };

    tassert!(format!("{:?}", **output).starts_with("OutputNode"));
    let Some(same) = run.state.root.outputs.get(&ds.connector.id) else {
        bail!("output does not exist");
    };
    tassert!(**output == *same);
    tassert!(**output != *dummy);

    tassert_eq!(output.node_output().map(|o| o.id), Some(output.id));
    tassert!(output.node_workspace().is_none());
    tassert!(matches!(
        output.node_location(),
        Some(NodeLocation::Output(id)) if id == output.id,
    ));
    tassert!(matches!(output.node_layer(), NodeLayerLink::Output));
    let _ = output.clone().node_debugfs();

    let overlay = run.state.create_overlay_workspace("o");
    run.state.show_workspace2(None, output, &overlay);
    client.sync().await;
    let mut visitor = Visitor::default();
    output.node_visit(&mut visitor);
    tassert_eq!(&visitor.outputs, &[output.id]);
    tassert_eq!(visitor.workspaces.len(), 0);
    output.node_visit_children(&mut visitor);
    tassert_eq!(visitor.workspaces, ["1", "o"]);
    output.hide_overlay();
    client.sync().await;

    let connector = &output.global.connector;
    connector.damaged.set(false);
    let damage_calls = ds.connector.damage_calls.get();
    output.damage();
    tassert!(connector.damaged.get());
    tassert_eq!(ds.connector.damage_calls.get(), damage_calls + 1);

    output.set_flip_margin(1234);
    tassert_eq!(output.flip_margin_ns.get(), Some(1234));

    let without_hc = run.state.outputs_without_hc.get();
    let hc = Rc::new(TestHardwareCursor::default());
    output.set_hardware_cursor(Some(hc.clone()));
    tassert_eq!(run.state.outputs_without_hc.get(), without_hc - 1);
    output.hardware_cursor_needs_render.set(false);
    output.damage_hardware_cursor(false);
    tassert_eq!(hc.damaged.get(), 1);
    tassert!(!output.hardware_cursor_needs_render.get());
    output.damage_hardware_cursor(true);
    tassert_eq!(hc.damaged.get(), 2);
    tassert!(output.hardware_cursor_needs_render.get());
    output.set_hardware_cursor(None);
    tassert_eq!(run.state.outputs_without_hc.get(), without_hc);

    let color = Color::from_srgba_straight(1, 2, 3, 255);
    run.state.set_color(ThemeColored::bar_background, color);
    client.sync().await;
    tassert_eq!(
        output.node_state[LiveTL].theme.colors.bar_background.get(),
        color
    );

    test_config_modes()?;
    test_node_or_persistent(&run, output)?;

    Ok(())
}

fn test_config_modes() -> TestResult {
    let vrr = [
        (ConfigVrrMode::NEVER, VrrMode::NEVER),
        (ConfigVrrMode::ALWAYS, VrrMode::ALWAYS),
        (ConfigVrrMode::VARIANT_1, VrrMode::VARIANT_1),
        (ConfigVrrMode::VARIANT_2, VrrMode::VARIANT_2),
        (ConfigVrrMode::VARIANT_3, VrrMode::VARIANT_3),
    ];
    for (config, mode) in vrr {
        tassert_eq!(VrrMode::from_config(config), Some(mode));
        tassert_eq!(mode.to_config(), config);
    }
    tassert_eq!(VrrMode::from_config(ConfigVrrMode(1000)), None);
    let unrepresentable = VrrMode::Fullscreen {
        surface: Some(VrrSurfaceRequirements {
            content_type: Some(VrrContentTypeRequirements::default()),
        }),
    };
    tassert_eq!(unrepresentable.to_config(), ConfigVrrMode::NEVER);

    let tearing = [
        (ConfigTearingMode::NEVER, TearingMode::NEVER),
        (ConfigTearingMode::ALWAYS, TearingMode::ALWAYS),
        (ConfigTearingMode::VARIANT_1, TearingMode::VARIANT_1),
        (ConfigTearingMode::VARIANT_2, TearingMode::VARIANT_2),
        (ConfigTearingMode::VARIANT_3, TearingMode::VARIANT_3),
    ];
    for (config, mode) in tearing {
        tassert_eq!(TearingMode::from_config(config), Some(mode));
        tassert_eq!(mode.to_config(), config);
    }
    tassert_eq!(TearingMode::from_config(ConfigTearingMode(1000)), None);
    tassert_eq!(
        TearingSurfaceRequirements::default(),
        TearingSurfaceRequirements {
            tearing_requested: true,
        }
    );
    tassert_eq!(
        VrrContentTypeRequirements::default(),
        VrrContentTypeRequirements {
            photo: true,
            video: true,
            game: true,
        }
    );
    Ok(())
}

fn test_node_or_persistent(run: &TestRun, output: &Rc<OutputNode>) -> TestResult {
    let state = &run.state;

    let persistent = Rc::new(PersistentOutputState::default());
    let p = OutputNodeOrPersistent::Persistent(persistent.clone());
    p.set_position(10, 20);
    p.set_preferred_scale(Scale::from_int(2));
    p.set_scaling_filter(ScalingFilter::Nearest);
    p.update_transform(Transform::Rotate90);
    p.set_vrr_mode(VrrMode::ALWAYS);
    p.set_tearing_mode(TearingMode::ALWAYS);
    p.set_brightness(Some(100.0));
    p.set_blend_space(BlendSpace::Linear);
    p.set_use_native_gamut(true);
    p.set_cursor_hz(state, Some(30.0));
    tassert_eq!(persistent.pos.get(), (10, 20));
    tassert_eq!(persistent.scale.get(), Scale::from_int(2));
    tassert_eq!(persistent.scaling_filter.get(), ScalingFilter::Nearest);
    tassert_eq!(persistent.transform.get(), Transform::Rotate90);
    tassert_eq!(persistent.vrr_mode.get(), VrrMode::Always);
    tassert_eq!(persistent.tearing_mode.get(), TearingMode::Always);
    tassert_eq!(persistent.brightness.get(), Some(100.0));
    tassert_eq!(persistent.blend_space.get(), BlendSpace::Linear);
    tassert!(persistent.use_native_gamut.get());
    tassert_eq!(persistent.vrr_cursor_hz.get(), Some(30.0));

    let persistent = &output.global.persistent;
    let n = OutputNodeOrPersistent::Node(output.clone());
    n.set_position(5, 6);
    n.set_scaling_filter(ScalingFilter::Nearest);
    n.set_vrr_mode(VrrMode::ALWAYS);
    n.set_tearing_mode(TearingMode::ALWAYS);
    n.set_blend_space(BlendSpace::Linear);
    n.set_use_native_gamut(true);
    n.set_cursor_hz(state, Some(30.0));
    tassert_eq!(output.node_state[LiveTL].pos.get().position(), (5, 6));
    tassert_eq!(persistent.pos.get(), (5, 6));
    tassert_eq!(persistent.scaling_filter.get(), ScalingFilter::Nearest);
    tassert_eq!(persistent.vrr_mode.get(), VrrMode::Always);
    tassert_eq!(persistent.tearing_mode.get(), TearingMode::Always);
    tassert_eq!(persistent.blend_space.get(), BlendSpace::Linear);
    tassert!(persistent.use_native_gamut.get());
    tassert_eq!(persistent.vrr_cursor_hz.get(), Some(30.0));
    n.set_vrr_mode(VrrMode::NEVER);
    n.set_tearing_mode(TearingMode::NEVER);
    n.set_cursor_hz(state, None);
    tassert_eq!(persistent.vrr_mode.get(), VrrMode::Never);
    tassert_eq!(persistent.tearing_mode.get(), TearingMode::Never);
    Ok(())
}
