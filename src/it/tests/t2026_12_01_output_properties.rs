use crate::backend::BackendColorSpace;
use crate::backend::BackendEotfs;
use crate::backend::ConnectorEvent;
use crate::backend::Mode;
use crate::cmm::cmm_eotf::Eotf;
use crate::gfx_api::ScalingFilter;
use crate::ifs::wl_output::BlendSpace;
use crate::it::test_backend::TestConnector;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::OutputNode;
use crate::tree::PF_HW_CLOCK;
use crate::tree::PF_LOCKED;
use crate::tree::PF_VSYNC;
use crate::tree::Transform;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::VblankListener;
use crate::utils::event_listener::EventListener;
use crate::utils::numcell::NumCell;
use std::rc::Rc;

testcase!();

struct VblankCounter {
    count: NumCell<u32>,
}

impl VblankListener for VblankCounter {
    fn after_vblank(self: Rc<Self>, _on: &Rc<OutputNode>) {
        self.count.fetch_add(1);
    }
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let output = &ds.output;
    let connector = &output.global.connector;
    let head = connector.head_manager.state();

    connector.damaged.set(false);
    let damage_calls = ds.connector.damage_calls.get();
    output.set_scaling_filter(ScalingFilter::Nearest);
    tassert_eq!(
        output.global.persistent.scaling_filter.get(),
        ScalingFilter::Nearest
    );
    tassert_eq!(head.borrow().scaling_filter, ScalingFilter::Nearest);
    run.sync().await;
    tassert!(ds.connector.damage_calls.get() > damage_calls);
    connector.damaged.set(false);
    run.sync().await;
    connector.damaged.set(false);
    let damage_calls = ds.connector.damage_calls.get();
    output.set_scaling_filter(ScalingFilter::Nearest);
    run.sync().await;
    tassert_eq!(ds.connector.damage_calls.get(), damage_calls);
    output.set_scaling_filter(ScalingFilter::Linear);
    tassert_eq!(head.borrow().scaling_filter, ScalingFilter::Linear);

    tassert!(!head.borrow().use_native_gamut);
    output.set_use_native_gamut(true);
    tassert!(output.global.persistent.use_native_gamut.get());
    tassert!(head.borrow().use_native_gamut);
    output.set_use_native_gamut(true);
    tassert!(head.borrow().use_native_gamut);
    output.set_use_native_gamut(false);
    tassert!(!head.borrow().use_native_gamut);

    let blend_space = output.global.persistent.blend_space.get();
    let other_blend_space = match blend_space {
        BlendSpace::Linear => BlendSpace::Srgb,
        BlendSpace::Srgb => BlendSpace::Linear,
    };
    output.set_blend_space(other_blend_space);
    tassert_eq!(head.borrow().blend_space, other_blend_space);
    output.set_blend_space(other_blend_space);
    tassert_eq!(
        output.global.persistent.blend_space.get(),
        other_blend_space
    );
    output.set_blend_space(blend_space);
    tassert_eq!(head.borrow().blend_space, blend_space);

    output.set_brightness(Some(100.0));
    tassert_eq!(head.borrow().brightness, Some(100.0));
    let cd = output.node_state[LiveTL].color_description.get();
    output.set_brightness(Some(100.0));
    tassert!(Rc::ptr_eq(
        &cd,
        &output.node_state[LiveTL].color_description.get()
    ));
    output.set_brightness(None);
    tassert_eq!(head.borrow().brightness, None);

    let scale = output.global.persistent.scale.get();
    output.set_preferred_scale(scale);
    tassert_eq!(output.node_state[LiveTL].scale.get(), scale);
    tassert_eq!(head.borrow().scale, scale);

    let pos = output.node_state[LiveTL].pos.get();
    output.update_transform(Transform::None);
    tassert_eq!(output.node_state[LiveTL].pos.get(), pos);
    output.update_transform(Transform::Rotate180);
    tassert_eq!(
        output.node_state[LiveTL].transform.get(),
        Transform::Rotate180
    );
    tassert_eq!(output.node_state[LiveTL].pos.get(), pos);
    tassert_eq!(head.borrow().transform, Transform::Rotate180);
    output.update_transform(Transform::None);
    tassert_eq!(head.borrow().transform, Transform::None);

    tassert_eq!(
        output.node_state[LiveTL].color_description.get().eotf,
        Eotf::Gamma22
    );
    send_state(&run, &ds.connector, |s| {
        s.eotf = BackendEotfs::Pq;
        s.color_space = BackendColorSpace::Bt2020;
    });
    run.sync().await;
    tassert_eq!(output.node_state[LiveTL].btf.get(), BackendEotfs::Pq);
    tassert_eq!(
        output.node_state[LiveTL].bcs.get(),
        BackendColorSpace::Bt2020
    );
    tassert_eq!(
        output.node_state[LiveTL].color_description.get().eotf,
        Eotf::St2084Pq
    );
    send_state(&run, &ds.connector, |s| {
        s.eotf = BackendEotfs::Default;
        s.color_space = BackendColorSpace::Default;
    });
    run.sync().await;
    tassert_eq!(
        output.node_state[LiveTL].color_description.get().eotf,
        Eotf::Gamma22
    );

    send_state(&run, &ds.connector, |s| {
        s.mode = Mode {
            width: 1024,
            height: 768,
            refresh_rate_millihz: 60_000,
        };
    });
    run.sync().await;
    let pos = output.node_state[LiveTL].pos.get();
    tassert_eq!((pos.width(), pos.height()), (1024, 768));
    tassert_eq!(head.borrow().mode.width, 1024);

    output.presented(0, 0, 0, 0, PF_HW_CLOCK, 0);
    tassert!(head.borrow().tearing_active);
    output.presented(0, 0, 0, 1, PF_HW_CLOCK, 0);
    tassert!(head.borrow().tearing_active);
    output.presented(0, 0, 0, 2, PF_HW_CLOCK | PF_VSYNC | PF_LOCKED, 0);
    tassert!(!head.borrow().tearing_active);

    connector.needs_vblank_emulation.set(true);
    tassert!(!output.vblank_event.has_listeners());
    connector.damaged.set(false);
    let damage_calls = ds.connector.damage_calls.get();
    output.vblank();
    tassert_eq!(ds.connector.damage_calls.get(), damage_calls);
    let counter = Rc::new(VblankCounter {
        count: NumCell::new(0),
    });
    let listener = EventListener::new(Rc::downgrade(&counter) as _);
    listener.attach(&output.vblank_event);
    tassert_eq!(ds.connector.damage_calls.get(), damage_calls + 1);
    connector.damaged.set(false);
    output.vblank();
    tassert_eq!(counter.count.get(), 1);
    tassert_eq!(ds.connector.damage_calls.get(), damage_calls + 2);
    listener.detach();
    connector.needs_vblank_emulation.set(false);

    Ok(())
}

fn send_state(
    run: &TestRun,
    connector: &TestConnector,
    f: impl FnOnce(&mut crate::backend::BackendConnectorState),
) {
    let mut state = connector.state.borrow().clone();
    state.serial = run.state.backend_connector_state_serials.next();
    f(&mut state);
    *connector.state.borrow_mut() = state.clone();
    connector.events.send_event(ConnectorEvent::State(state));
}
