use crate::evdev::input_event_codes::InputEventCode::*;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_simple_im::KEY_KP_SPACE;
use crate::it::test_utils::test_simple_im::KEY_UPPER_A;
use crate::it::test_utils::test_simple_im::KEY_UPPER_F;
use crate::it::test_utils::test_simple_im::SimpleImConsumer;
use crate::it::test_utils::test_simple_im::TextEvents;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = ds.seat.id();
    let c = SimpleImConsumer::new(&run, &ds).await?;
    c.text.enable();
    c.text.commit();
    c.take().await;
    run.cfg.reload_simple_im(seat)?;
    tassert_eq!(c.take().await, TextEvents::default());

    let enabled = || TextEvents::default().preedit("U+", 2);

    run.cfg.enable_unicode_input(seat)?;
    tassert_eq!(c.take().await, enabled().done(1));
    c.press(KEY_0);
    c.press(KEY_ENTER);
    tassert_eq!(c.take().await, TextEvents::default());
    c.press(KEY_4);
    c.press(KEY_1);
    tassert_eq!(
        c.take().await,
        TextEvents::default()
            .preedit("U+4 = \u{4}", 3)
            .preedit("U+41 = A", 4)
            .done(2),
    );
    c.press(KEY_G);
    c.press_ctrl(KEY_1);
    c.press_ctrl(KEY_D);
    tassert_eq!(c.take().await, TextEvents::default().modifiers(4));
    c.press(KEY_ENTER);
    tassert_eq!(
        c.take().await,
        TextEvents::default().no_preedit().commit("A").done(1),
    );
    c.press(KEY_1);
    tassert_eq!(c.take().await, TextEvents::default().forwarded(&[KEY_1]));

    run.cfg.enable_unicode_input(seat)?;
    c.press(KEY_A);
    c.press_ctrl(KEY_J);
    tassert_eq!(
        c.take().await,
        enabled()
            .preedit("U+a = \\n", 3)
            .no_preedit()
            .commit("\n")
            .done(3)
            .modifiers(2),
    );

    run.cfg.enable_unicode_input(seat)?;
    c.press(KEY_UPPER_A);
    c.press(KEY_UPPER_F);
    c.press(KEY_KPENTER);
    tassert_eq!(
        c.take().await,
        enabled()
            .preedit("U+a = \\n", 3)
            .preedit("U+af = ¯", 4)
            .no_preedit()
            .commit("¯")
            .done(4),
    );

    run.cfg.enable_unicode_input(seat)?;
    c.press(KEY_2);
    c.press(KEY_0);
    c.press(KEY_SPACE);
    tassert_eq!(
        c.take().await,
        enabled()
            .preedit("U+2 = \u{2}", 3)
            .preedit("U+20 =  ", 4)
            .no_preedit()
            .commit(" ")
            .done(4),
    );

    run.cfg.enable_unicode_input(seat)?;
    c.press(KEY_2);
    c.press(KEY_1);
    c.press(KEY_KP_SPACE);
    tassert_eq!(
        c.take().await,
        enabled()
            .preedit("U+2 = \u{2}", 3)
            .preedit("U+21 = !", 4)
            .no_preedit()
            .commit("!")
            .done(4),
    );

    run.cfg.enable_unicode_input(seat)?;
    c.press(KEY_D);
    c.press(KEY_8);
    c.press(KEY_0);
    c.press(KEY_0);
    tassert_eq!(
        c.take().await,
        enabled()
            .preedit("U+d = \r", 3)
            .preedit("U+d8 = Ø", 4)
            .preedit("U+d80 = \u{d80}", 5)
            .preedit("U+d800", 6)
            .done(5),
    );
    c.press(KEY_ENTER);
    c.press(KEY_SPACE);
    c.press_ctrl(KEY_J);
    tassert_eq!(c.take().await, TextEvents::default().modifiers(2));
    c.press(KEY_BACKSPACE);
    c.press_ctrl(KEY_W);
    c.press_ctrl(KEY_W);
    tassert_eq!(
        c.take().await,
        TextEvents::default()
            .preedit("U+d80 = \u{d80}", 5)
            .preedit("U+", 2)
            .no_preedit()
            .done(3)
            .modifiers(4),
    );

    run.cfg.enable_unicode_input(seat)?;
    c.press(KEY_BACKSPACE);
    tassert_eq!(c.take().await, enabled().no_preedit().done(2));

    run.cfg.enable_unicode_input(seat)?;
    c.press_ctrl(KEY_D);
    tassert_eq!(c.take().await, enabled().no_preedit().done(2).modifiers(2),);

    run.cfg.enable_unicode_input(seat)?;
    c.press(KEY_1);
    c.press(KEY_ESC);
    tassert_eq!(
        c.take().await,
        enabled().preedit("U+1 = \u{1}", 3).no_preedit().done(3),
    );

    run.cfg.enable_unicode_input(seat)?;
    c.press(KEY_1);
    c.press_ctrl(KEY_C);
    tassert_eq!(
        c.take().await,
        enabled()
            .preedit("U+1 = \u{1}", 3)
            .no_preedit()
            .done(3)
            .modifiers(2),
    );

    run.cfg.enable_unicode_input(seat)?;
    for key in [KEY_1, KEY_0, KEY_F, KEY_F, KEY_F, KEY_F, KEY_1, KEY_ENTER] {
        c.press(key);
    }
    tassert_eq!(
        c.take().await,
        enabled()
            .preedit("U+1 = \u{1}", 3)
            .preedit("U+10 = \u{10}", 4)
            .preedit("U+10f = \u{10f}", 5)
            .preedit("U+10ff = \u{10ff}", 6)
            .preedit("U+10fff = \u{10fff}", 7)
            .preedit("U+10ffff = \u{10ffff}", 8)
            .no_preedit()
            .commit("\u{10ffff}")
            .done(8),
    );

    run.cfg.enable_unicode_input(seat)?;
    run.cfg.enable_unicode_input(seat)?;
    tassert_eq!(c.take().await, enabled().done(1));
    c.press(KEY_ESC);
    tassert_eq!(c.take().await, TextEvents::default().no_preedit().done(1));

    c.press(KEY_F1);
    tassert_eq!(
        c.take().await,
        TextEvents::default().preedit("·", 2).done(1)
    );
    run.cfg.enable_unicode_input(seat)?;
    tassert_eq!(c.take().await, enabled().done(1));
    c.press(KEY_ESC);
    c.press(KEY_A);
    tassert_eq!(
        c.take().await,
        TextEvents::default()
            .no_preedit()
            .done(1)
            .forwarded(&[KEY_A]),
    );

    Ok(())
}
