use crate::evdev::input_event_codes::InputEventCode::*;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_simple_im::SimpleImConsumer;
use crate::it::test_utils::test_simple_im::TextEvents;
use crate::it::testrun::TestRun;
use jay_config::Direction;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = ds.seat.id();
    let c = SimpleImConsumer::new(&run, &ds).await?;

    c.text.enable();
    c.text.set_surrounding_text("abc", 1, 1);
    c.text.set_content_type(1, 2);
    c.text.commit();
    c.take().await;
    run.cfg.enable_unicode_input(seat)?;
    c.press(KEY_F1);
    tassert_eq!(c.take().await, TextEvents::default().forwarded(&[KEY_F1]));

    run.cfg.reload_simple_im(seat)?;
    tassert_eq!(c.take().await, TextEvents::default());
    run.cfg.enable_unicode_input(seat)?;
    tassert_eq!(
        c.take().await,
        TextEvents::default().preedit("U+", 2).done(1)
    );
    c.press(KEY_ESC);
    tassert_eq!(c.take().await, TextEvents::default().no_preedit().done(1));

    c.text.set_text_change_cause(1);
    c.text.set_content_type(3, 4);
    c.text.set_surrounding_text("def", 2, 2);
    c.text.set_cursor_rectangle(10, 10, 10, 10);
    c.text.commit();
    tassert_eq!(c.take().await, TextEvents::default());
    run.cfg.set_repeat_rate(seat, 30, 300)?;
    c.press(KEY_F1);
    tassert_eq!(
        c.take().await,
        TextEvents::default().preedit("·", 2).done(1)
    );

    c.text.enable();
    c.text.commit();
    tassert_eq!(c.take().await, TextEvents::default());
    c.press(KEY_A);
    tassert_eq!(c.take().await, TextEvents::default().forwarded(&[KEY_A]));

    run.cfg.enable_unicode_input(seat)?;
    tassert_eq!(
        c.take().await,
        TextEvents::default().preedit("U+", 2).done(1)
    );
    c.text.enable();
    c.text.commit();
    tassert_eq!(c.take().await, TextEvents::default());
    c.press(KEY_1);
    tassert_eq!(c.take().await, TextEvents::default().forwarded(&[KEY_1]));

    c.text.disable();
    c.text.commit();
    tassert_eq!(c.take().await, TextEvents::default());
    run.cfg.enable_unicode_input(seat)?;
    c.press(KEY_F1);
    tassert_eq!(c.take().await, TextEvents::default().forwarded(&[KEY_F1]));

    c.text.enable();
    c.text.commit();
    tassert_eq!(c.take().await, TextEvents::default());
    c.press(KEY_F1);
    tassert_eq!(
        c.take().await,
        TextEvents::default().preedit("·", 2).done(1)
    );

    run.cfg.reload_simple_im(seat)?;
    tassert_eq!(
        c.take().await,
        TextEvents::default().no_preedit().commit("").done(1),
    );
    c.press(KEY_A);
    c.press(KEY_F1);
    tassert_eq!(
        c.take().await,
        TextEvents::default()
            .preedit("·", 2)
            .done(1)
            .forwarded(&[KEY_A]),
    );

    let other = run.create_client()?;
    let other_window = other.create_window().await?;
    other_window.map2().await?;
    run.cfg.focus(seat, Direction::Right)?;
    tassert_eq!(
        c.take().await,
        TextEvents::default().no_preedit().commit("").done(2),
    );
    c.press(KEY_F1);
    tassert_eq!(c.take().await, TextEvents::default());

    run.cfg.focus(seat, Direction::Left)?;
    tassert_eq!(c.take().await, TextEvents::default().done(1).modifiers(1));
    c.text.enable();
    c.text.commit();
    tassert_eq!(c.take().await, TextEvents::default());
    c.press(KEY_F1);
    tassert_eq!(
        c.take().await,
        TextEvents::default().preedit("·", 2).done(1)
    );

    run.cfg.set_simple_im_enabled(seat, false)?;
    tassert_eq!(
        c.take().await,
        TextEvents::default().no_preedit().commit("").done(1),
    );
    run.cfg.enable_unicode_input(seat)?;
    c.press(KEY_F1);
    tassert_eq!(c.take().await, TextEvents::default().forwarded(&[KEY_F1]));

    run.cfg.focus(seat, Direction::Right)?;
    tassert_eq!(c.take().await, TextEvents::default().done(1));
    run.cfg.set_simple_im_enabled(seat, true)?;
    run.cfg.enable_unicode_input(seat)?;
    run.cfg.set_simple_im_enabled(seat, false)?;
    tassert_eq!(c.take().await, TextEvents::default());

    Ok(())
}
