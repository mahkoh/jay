use crate::backend::ConnectorEvent;
use crate::backend::Mode;
use crate::format::ARGB8888;
use crate::format::XRGB8888;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::state::OutputEventListener;
use crate::state::PrimeModifier;
use crate::state::PrimeModifiers;
use crate::state::ThemeChangeListener;
use crate::tree::Direction;
use crate::tree::OutputNode;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::VrrMode;
use crate::utils::event_listener::EventListener;
use crate::video::LINEAR_MODIFIER;
use jay_config::theme::Color;
use jay_config::theme::colors::BORDER_COLOR;
use jay_config::video::Transform;
use std::rc::Rc;

testcase!();

struct DefaultListener;

impl OutputEventListener for DefaultListener {}

impl ThemeChangeListener for DefaultListener {}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let state = &run.state;
    let first = ds.output.clone();
    let Some(dummy) = state.dummy_output.get() else {
        bail!("no dummy output");
    };
    let second = run.create_second_output().await?;
    let (_third_vo, third) = run.create_virtual_output("third", 0).await?;
    third.set_position(1600, 0);
    let (_below_vo, below) = run.create_virtual_output("below", 0).await?;
    below.set_position(0, 600);
    run.sync().await;

    let find = |source: &OutputNode, direction: Direction| {
        state.find_output_in_direction(source, direction)
    };
    tassert!(find(&dummy, Direction::Right).is_none());
    tassert_eq!(
        find(&first, Direction::Right).map(|o| o.id),
        Some(second.id)
    );
    tassert!(find(&first, Direction::Left).is_none());
    tassert!(find(&first, Direction::Up).is_none());
    tassert_eq!(find(&first, Direction::Down).map(|o| o.id), Some(below.id));
    tassert_eq!(find(&below, Direction::Up).map(|o| o.id), Some(first.id));
    tassert!(find(&first, Direction::Unspecified).is_none());

    tassert_eq!(state.find_closest_output(100, 100).id, first.id);
    tassert_eq!(state.find_closest_output(3000, 100).id, third.id);
    tassert_eq!(state.find_closest_output(-500, 900).id, below.id);

    let ws = first.ensure_workspace();
    state.move_ws_to_output(&ws, &dummy);
    tassert_eq!(ws.node_state[LiveTL].output.get().id, first.id);
    state.move_ws_to_output(&ws, &first);
    tassert_eq!(ws.node_state[LiveTL].output.get().id, first.id);

    tassert!(!second.schedule.defer_cursor_updates());
    second.set_vrr_mode(&VrrMode::Always);
    second.schedule.set_cursor_hz(state, 30.0);
    run.sync().await;
    tassert!(second.schedule.defer_cursor_updates());
    let damage_rect = Rect::new_sized_saturating(810, 10, 10, 10);
    state.damage2(true, false, damage_rect);
    state.damage2(false, false, damage_rect);

    let Some(cd) = state.connectors.get(&ds.connector.id) else {
        bail!("no connector data");
    };
    cd.modify_state(state, |s| s.active = false)?;
    tassert!(!cd.state.borrow().active);
    cd.modify_state(state, |s| s.active = true)?;
    tassert!(cd.state.borrow().active);
    cd.modify_state(state, |s| s.non_desktop_override = Some(false))?;
    tassert_eq!(cd.state.borrow().non_desktop_override, Some(false));
    cd.modify_state(state, |s| s.non_desktop_override = None)?;
    cd.modify_state(state, |s| s.format = ARGB8888)?;
    tassert_eq!(cd.state.borrow().format, ARGB8888);
    tassert_eq!(first.global.format.get(), ARGB8888);
    cd.modify_state(state, |s| s.format = XRGB8888)?;

    let linear = PrimeModifier {
        modifier: LINEAR_MODIFIER,
        max_width: 4096,
        max_height: 4096,
    };
    let other = PrimeModifier {
        modifier: 1234,
        max_width: 4096,
        max_height: 4096,
    };
    let base: PrimeModifiers = Rc::new([(XRGB8888.drm, vec![linear, other])].into_iter().collect());
    let prime = |id| state.render_ctx_prime_modifiers.get(&Some(id));
    let connector = &ds.connector;
    state.update_prime_scanout_modifiers_id(connector.id);
    tassert!(prime(connector.id).is_none());
    state.render_ctx_prime_modifiers.set(None, base.clone());
    connector.scanout_formats.set(None);
    state.update_prime_scanout_modifiers_id(connector.id);
    tassert!(prime(connector.id).is_some_and(|p| Rc::ptr_eq(&p, &base)));
    connector
        .scanout_formats
        .set(Some(Rc::new(vec![(XRGB8888, LINEAR_MODIFIER)])));
    state.update_prime_scanout_modifiers_id(connector.id);
    let Some(filtered) = prime(connector.id) else {
        bail!("no prime modifiers");
    };
    tassert!(!Rc::ptr_eq(&filtered, &base));
    tassert!(filtered.get(&XRGB8888.drm) == Some(&vec![linear]));
    connector.scanout_formats.set(Some(Rc::new(vec![
        (XRGB8888, LINEAR_MODIFIER),
        (XRGB8888, 1234),
    ])));
    state.update_prime_scanout_modifiers_id(connector.id);
    tassert!(prime(connector.id).is_some_and(|p| Rc::ptr_eq(&p, &base)));
    connector
        .scanout_formats
        .set(Some(Rc::new(vec![(ARGB8888, LINEAR_MODIFIER)])));
    state.update_prime_scanout_modifiers_id(connector.id);
    tassert!(prime(connector.id).is_some_and(|p| Rc::ptr_eq(&p, &base)));
    connector.scanout_formats.set(None);
    state.render_ctx_prime_modifiers.clear();

    let listener = Rc::new(DefaultListener);
    let _output_listener = EventListener::attached(
        Rc::downgrade(&(listener.clone() as Rc<dyn OutputEventListener>)),
        &cd.listeners,
    );
    let _theme_listener = EventListener::attached(
        Rc::downgrade(&(listener.clone() as Rc<dyn ThemeChangeListener>)),
        &state.theme_listeners,
    );
    run.cfg.set_color(BORDER_COLOR, Color::new(1, 2, 3))?;
    state.idle().await;
    cd.modify_state(state, |s| {
        s.mode = Mode {
            width: 1024,
            height: 768,
            refresh_rate_millihz: 60_000,
        }
    })?;
    tassert_eq!(first.node_state[LiveTL].pos.get().size(), (1024, 768));
    run.cfg.set_scale(&first, 2.0)?;
    run.cfg.set_output_transform(&first, Transform::Rotate90)?;
    state.idle().await;
    connector.events.send_event(ConnectorEvent::Disconnected);
    state.idle().await;
    tassert!(state.root.outputs.get(&connector.id).is_none());

    Ok(())
}
