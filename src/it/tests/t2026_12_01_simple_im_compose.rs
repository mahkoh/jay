use crate::evdev::input_event_codes::InputEventCode::*;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_simple_im::SimpleImConsumer;
use crate::it::test_utils::test_simple_im::TextEvents;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let c = SimpleImConsumer::new(&run, &ds).await?;
    c.text.enable();
    c.text.commit();
    c.take().await;

    run.cfg.reload_simple_im(ds.seat.id())?;
    tassert_eq!(c.take().await, TextEvents::default());

    c.press(KEY_G);
    tassert_eq!(c.take().await, TextEvents::default().forwarded(&[KEY_G]));

    c.press(KEY_F1);
    tassert_eq!(
        c.take().await,
        TextEvents::default().preedit("·", 2).done(1)
    );
    c.press(KEY_A);
    tassert_eq!(
        c.take().await,
        TextEvents::default().preedit("a", 1).done(1)
    );
    c.press(KEY_B);
    tassert_eq!(
        c.take().await,
        TextEvents::default().no_preedit().commit("AB").done(1),
    );

    c.press(KEY_F1);
    c.press(KEY_A);
    c.press(KEY_C);
    tassert_eq!(
        c.take().await,
        TextEvents::default()
            .preedit("·", 2)
            .preedit("a", 1)
            .no_preedit()
            .commit("ç")
            .done(3),
    );

    c.press(KEY_F1);
    c.press(KEY_F2);
    tassert_eq!(
        c.take().await,
        TextEvents::default()
            .preedit("·", 2)
            .no_preedit()
            .commit("")
            .done(2),
    );

    c.press(KEY_F1);
    c.press(KEY_ESC);
    tassert_eq!(
        c.take().await,
        TextEvents::default().preedit("·", 2).no_preedit().done(2),
    );

    c.press(KEY_F1);
    c.press_ctrl(KEY_C);
    tassert_eq!(
        c.take().await,
        TextEvents::default()
            .preedit("·", 2)
            .no_preedit()
            .done(2)
            .forwarded(&[KEY_LEFTCTRL])
            .modifiers(2),
    );

    c.press(KEY_F1);
    c.press_ctrl(KEY_W);
    tassert_eq!(
        c.take().await,
        TextEvents::default()
            .preedit("·", 2)
            .no_preedit()
            .done(2)
            .forwarded(&[KEY_LEFTCTRL])
            .modifiers(2),
    );

    c.press(KEY_F1);
    c.press(KEY_Z);
    c.press(KEY_C);
    c.press_ctrl(KEY_Z);
    tassert_eq!(
        c.take().await,
        TextEvents::default()
            .preedit("·", 2)
            .done(1)
            .forwarded(&[KEY_LEFTCTRL])
            .modifiers(2),
    );
    c.press(KEY_A);
    c.press(KEY_B);
    tassert_eq!(
        c.take().await,
        TextEvents::default()
            .preedit("a", 1)
            .no_preedit()
            .commit("AB")
            .done(2),
    );

    c.press(KEY_F1);
    c.press(KEY_A);
    c.press(KEY_BACKSPACE);
    tassert_eq!(
        c.take().await,
        TextEvents::default()
            .preedit("·", 2)
            .preedit("a", 1)
            .preedit("·", 2)
            .done(3),
    );
    c.press(KEY_BACKSPACE);
    tassert_eq!(c.take().await, TextEvents::default().no_preedit().done(1));
    c.press(KEY_BACKSPACE);
    tassert_eq!(
        c.take().await,
        TextEvents::default().forwarded(&[KEY_BACKSPACE]),
    );

    c.press(KEY_ESC);
    c.press(KEY_A);
    tassert_eq!(
        c.take().await,
        TextEvents::default().forwarded(&[KEY_ESC, KEY_A]),
    );

    Ok(())
}
