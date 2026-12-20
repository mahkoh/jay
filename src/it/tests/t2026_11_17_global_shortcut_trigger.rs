use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::wire::hyprland_global_shortcut_v1::*;
use std::cell::Cell;
use std::rc::Rc;

testcase!();

#[derive(Default)]
struct TestGlobalShortcut {
    pressed_count: Cell<u32>,
    released_count: Cell<u32>,
}

impl HyprlandGlobalShortcutV1EventHandler for TestGlobalShortcut {
    type Error = TestErrorError;

    fn pressed(&self, _ev: Pressed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pressed_count.set(self.pressed_count.get() + 1);
        Ok(())
    }

    fn released(&self, _ev: Released, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.released_count.set(self.released_count.get() + 1);
        Ok(())
    }
}

synthetic_event_handler!(TestGlobalShortcut);

const APP: &str = "com.discordapp.Discord";
const MUTE: &str = "discord-toggle-mute";
const DEAFEN: &str = "discord-toggle-deafen";

/// Global shortcuts are triggered exclusively by the config.
async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;
    let client = run.create_client()?;

    let mute = Rc::new(TestGlobalShortcut::default());
    let mute_id = client.send_hyprland_global_shortcuts_manager_v1_register_shortcut(
        MUTE,
        APP,
        "Toggle Mute",
        "CTRL+M",
    );
    client.set_synthetic_event_handler(mute_id, &mute);

    let deafen = Rc::new(TestGlobalShortcut::default());
    let deafen_id = client.send_hyprland_global_shortcuts_manager_v1_register_shortcut(
        DEAFEN,
        APP,
        "Toggle Deafen",
        "",
    );
    client.set_synthetic_event_handler(deafen_id, &deafen);
    run.sync().await;

    let check = |sc: &TestGlobalShortcut, pressed: u32, released: u32| -> TestResult {
        tassert_eq!(
            (sc.pressed_count.get(), sc.released_count.get()),
            (pressed, released)
        );
        Ok(())
    };

    // Press + release.
    run.cfg.trigger_global_shortcut(APP, MUTE, true)?;
    run.sync().await;
    check(&mute, 1, 0)?;
    check(&deafen, 0, 0)?;
    run.cfg.trigger_global_shortcut(APP, MUTE, false)?;
    run.sync().await;
    check(&mute, 1, 1)?;

    // Redundant state changes are ignored.
    run.cfg.trigger_global_shortcut(APP, MUTE, false)?;
    run.cfg.trigger_global_shortcut(APP, DEAFEN, true)?;
    run.cfg.trigger_global_shortcut(APP, DEAFEN, true)?;
    run.sync().await;
    check(&mute, 1, 1)?;
    check(&deafen, 1, 0)?;
    run.cfg.trigger_global_shortcut(APP, DEAFEN, false)?;
    run.cfg.trigger_global_shortcut(APP, DEAFEN, false)?;
    run.sync().await;
    check(&deafen, 1, 1)?;

    // Unknown shortcuts are ignored.
    run.cfg.trigger_global_shortcut(APP, "unknown", true)?;
    run.cfg.trigger_global_shortcut("unknown", MUTE, false)?;
    run.sync().await;
    check(&mute, 1, 1)?;
    check(&deafen, 1, 1)?;

    // Hints are recorded without binding anything.
    run.cfg.set_global_shortcut_hint(APP, MUTE, "KP_Divide")?;
    run.cfg
        .set_global_shortcut_hint("org.example.App", "id", "Super+X")?;
    let (registered, hints) = run.state.global_shortcuts.snapshot();
    tassert_eq!(registered.len(), 2);
    let mute_info = registered.iter().find(|s| s.shortcut_id == MUTE).unwrap();
    tassert_eq!(mute_info.trigger_hint.as_str(), "KP_Divide");
    tassert_eq!(mute_info.preferred_trigger.as_str(), "CTRL+M");
    let deafen_info = registered.iter().find(|s| s.shortcut_id == DEAFEN).unwrap();
    tassert_eq!(deafen_info.trigger_hint.as_str(), "");
    tassert_eq!(hints.len(), 2);
    run.cfg.set_global_shortcut_hint(APP, MUTE, "")?;
    tassert_eq!(run.state.global_shortcuts.snapshot().1.len(), 1);
    run.cfg.clear_global_shortcut_hints()?;
    tassert_eq!(run.state.global_shortcuts.snapshot().1.len(), 0);

    // Unloading the config releases all pressed shortcuts.
    run.cfg.set_global_shortcut_hint(APP, MUTE, "KP_Divide")?;
    run.cfg.trigger_global_shortcut(APP, MUTE, true)?;
    run.sync().await;
    check(&mute, 2, 1)?;
    run.state
        .global_shortcuts
        .config_unloaded(run.state.now_usec());
    run.sync().await;
    check(&mute, 2, 2)?;
    check(&deafen, 1, 1)?;
    tassert_eq!(run.state.global_shortcuts.snapshot().1.len(), 0);

    // Re-registering a shortcut starts in the released state.
    client.send_hyprland_global_shortcut_v1_destroy(mute_id);
    run.sync().await;
    run.cfg.trigger_global_shortcut(APP, MUTE, true)?;
    run.sync().await;
    check(&mute, 2, 2)?;

    Ok(())
}
