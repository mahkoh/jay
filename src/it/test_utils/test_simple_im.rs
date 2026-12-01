use crate::evdev::input_event_codes::InputEventCode;
use crate::it::test_backend::TestBackendKb;
use crate::it::test_client::DefaultSeat;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_text_input::TestPreeditString;
use crate::it::test_ifs::test_text_input::TestTextInput;
use crate::it::test_utils::test_expected_event::TestExpectedEvent;
use crate::it::test_utils::test_window::TestWindow;
use crate::it::testrun::DefaultSetup;
use crate::it::testrun::TestRun;
use crate::wire::wl_keyboard;
use crate::wire::zwp_text_input_v3;
use std::rc::Rc;

pub const KEY_UPPER_A: InputEventCode = InputEventCode::KEY_Q;
pub const KEY_UPPER_F: InputEventCode = InputEventCode::KEY_E;
pub const KEY_KP_SPACE: InputEventCode = InputEventCode::KEY_KP5;

const SIMPLE_IM_KEYMAP: &str = r#"
xkb_keymap {
    xkb_keycodes {
        <ESC> = 9;
        <AE01> = 10;
        <AE02> = 11;
        <AE04> = 13;
        <AE08> = 17;
        <AE10> = 19;
        <BKSP> = 22;
        <AD01> = 24;
        <AD02> = 25;
        <AD03> = 26;
        <RTRN> = 36;
        <LCTL> = 37;
        <AC01> = 38;
        <AC03> = 40;
        <AC04> = 41;
        <AC05> = 42;
        <AC07> = 44;
        <AB01> = 52;
        <AB03> = 54;
        <AB05> = 56;
        <SPCE> = 65;
        <FK01> = 67;
        <FK02> = 68;
        <KP5> = 84;
        <KPEN> = 104;
    };
    xkb_types {
    };
    xkb_compatibility {
        interpret Control_L {
            action = SetMods(modifiers = Control);
        };
    };
    xkb_symbols {
        key <ESC> { [ Escape ] };
        key <AE01> { [ 1 ] };
        key <AE02> { [ 2 ] };
        key <AE04> { [ 4 ] };
        key <AE08> { [ 8 ] };
        key <AE10> { [ 0 ] };
        key <BKSP> { [ BackSpace ] };
        key <AD01> { [ A ] };
        key <AD02> { [ w ] };
        key <AD03> { [ F ] };
        key <RTRN> { [ Return ] };
        key <LCTL> { [ Control_L ] };
        key <AC01> { [ a ] };
        key <AC03> { [ d ] };
        key <AC04> { [ f ] };
        key <AC05> { [ g ] };
        key <AC07> { [ j ] };
        key <AB01> { [ z ] };
        key <AB03> { [ c ] };
        key <AB05> { [ b ] };
        key <SPCE> { [ space ] };
        key <FK01> { [ F1 ] };
        key <FK02> { [ F2 ] };
        key <KP5> { [ KP_Space ] };
        key <KPEN> { [ KP_Enter ] };
        modifier_map Control { <LCTL> };
    };
};
"#;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct TextEvents {
    pub preedit: Vec<TestPreeditString>,
    pub commit: Vec<String>,
    pub done: usize,
    pub forwarded: Vec<u32>,
    pub modifiers: usize,
}

impl TextEvents {
    pub fn preedit(mut self, text: &str, cursor: i32) -> Self {
        self.preedit.push(TestPreeditString {
            text: Some(text.to_string()),
            cursor_begin: cursor,
            cursor_end: cursor,
        });
        self
    }

    pub fn no_preedit(mut self) -> Self {
        self.preedit.push(TestPreeditString {
            text: None,
            cursor_begin: 0,
            cursor_end: 0,
        });
        self
    }

    pub fn commit(mut self, text: &str) -> Self {
        self.commit.push(text.to_string());
        self
    }

    pub fn done(mut self, n: usize) -> Self {
        self.done = n;
        self
    }

    pub fn forwarded(mut self, keys: &[InputEventCode]) -> Self {
        self.forwarded = keys.iter().map(|k| k.raw()).collect();
        self
    }

    pub fn modifiers(mut self, n: usize) -> Self {
        self.modifiers = n;
        self
    }
}

pub struct SimpleImConsumer {
    run: Rc<TestRun>,
    kb: Rc<TestBackendKb>,
    pub client: TestClient,
    _seat: DefaultSeat,
    _window: Rc<TestWindow>,
    pub text: Rc<TestTextInput>,
    preedit: TestExpectedEvent<TestPreeditString>,
    commit: TestExpectedEvent<String>,
    done: TestExpectedEvent<zwp_text_input_v3::Done>,
    key: TestExpectedEvent<(usize, wl_keyboard::Key)>,
    modifiers: TestExpectedEvent<(usize, wl_keyboard::Modifiers)>,
}

impl SimpleImConsumer {
    pub async fn new(run: &Rc<TestRun>, ds: &DefaultSetup) -> TestResult<Self> {
        let keymap = run.cfg.parse_keymap(SIMPLE_IM_KEYMAP)?;
        run.cfg.set_keymap(ds.seat.id(), keymap)?;
        drop(ds.kb.press(InputEventCode::KEY_LEFTSHIFT.raw()));
        run.sync().await;
        let client = run.create_client()?;
        let seat = client.get_default_seat().await?;
        let text = client.get_text_input(&seat.seat);
        let window = client.create_window().await?;
        window.map2().await?;
        client.sync().await;
        Ok(Self {
            run: run.clone(),
            kb: ds.kb.clone(),
            preedit: text.preedit_string.expect()?,
            commit: text.commit_string.expect()?,
            done: text.done.expect()?,
            key: seat.kb.key.expect()?,
            modifiers: seat.kb.modifiers.expect()?,
            client,
            _seat: seat,
            _window: window,
            text,
        })
    }

    pub fn press(&self, key: InputEventCode) {
        drop(self.kb.press(key.raw()));
    }

    pub fn press_ctrl(&self, key: InputEventCode) {
        let ctrl = self.kb.press(InputEventCode::KEY_LEFTCTRL.raw());
        self.press(key);
        drop(ctrl);
    }

    pub async fn take(&self) -> TextEvents {
        self.run.sync().await;
        self.client.sync().await;
        let mut events = TextEvents::default();
        while let Ok(preedit) = self.preedit.next() {
            events.preedit.push(preedit);
        }
        while let Ok(commit) = self.commit.next() {
            events.commit.push(commit);
        }
        while self.done.next().is_ok() {
            events.done += 1;
        }
        while let Ok((_, key)) = self.key.next() {
            if key.state == 1 {
                events.forwarded.push(key.key);
            }
        }
        while self.modifiers.next().is_ok() {
            events.modifiers += 1;
        }
        events
    }
}
