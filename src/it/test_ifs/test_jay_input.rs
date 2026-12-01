use crate::client::Client;
use crate::globals::Singleton;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestError;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::wire::JayCompositorId;
use crate::wire::JayInputId;
use crate::wire::jay_compositor::GetInput;
use crate::wire::jay_input::*;
use std::cell::RefCell;
use std::rc::Rc;
use uapi::OwnedFd;

pub struct TestJayInput {
    pub id: JayInputId,
    pub client: Rc<Client>,
    pub seats: RefCell<Vec<TestJayInputSeat>>,
    pub devices: RefCell<Vec<TestJayInputDevice>>,
    pub errors: RefCell<Vec<String>>,
    pub keymaps: RefCell<Vec<TestJayInputKeymap>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TestJayInputSeat {
    pub name: String,
    pub repeat_rate: i32,
    pub repeat_delay: i32,
    pub hardware_cursor: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TestJayInputDevice {
    pub id: u32,
    pub name: String,
    pub seat: String,
    pub syspath: String,
    pub devnode: String,
    pub capabilities: Vec<i32>,
    pub accel_available: bool,
    pub accel_profile: i32,
    pub accel_speed: f64,
    pub tap_available: bool,
    pub tap_enabled: bool,
    pub tap_drag_enabled: bool,
    pub tap_drag_lock_enabled: bool,
    pub left_handed_available: bool,
    pub left_handed: bool,
    pub natural_scrolling_available: bool,
    pub natural_scrolling_enabled: bool,
    pub px_per_wheel_scroll: f64,
    pub transform_matrix: Vec<u8>,
    pub output: Option<String>,
    pub calibration_matrix: Option<[[f32; 3]; 2]>,
    pub click_method: Option<i32>,
    pub middle_button_emulation_enabled: Option<bool>,
    pub scroll_methods: Option<u32>,
    pub scroll_method: Option<i32>,
    pub scroll_button: Option<u32>,
    pub scroll_button_lock: Option<bool>,
    pub disable_while_typing: Option<bool>,
}

pub struct TestJayInputKeymap {
    pub keymap: Rc<OwnedFd>,
    pub keymap_len: u32,
}

impl TestClient {
    pub fn get_jay_input(&self) -> Rc<TestJayInput> {
        let id = self.client.send_jay_compositor_get_input();
        self.create_test_jay_input(id)
    }

    pub fn get_jay_input_with_version(&self, version: u32) -> Rc<TestJayInput> {
        let info = self.state.globals.singletons[Singleton::JayCompositor];
        let compositor: JayCompositorId =
            self.client
                .bind_global(info.name, Singleton::JayCompositor.interface(), version);
        let id = self.client.new_synthetic_id();
        self.client.request(GetInput {
            self_id: compositor,
            id,
        });
        self.create_test_jay_input(id)
    }

    fn create_test_jay_input(&self, id: JayInputId) -> Rc<TestJayInput> {
        let slf = Rc::new(TestJayInput {
            id,
            client: self.client.clone(),
            seats: Default::default(),
            devices: Default::default(),
            errors: Default::default(),
            keymaps: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }
}

impl TestJayInput {
    pub fn take_seats(&self) -> Vec<TestJayInputSeat> {
        self.seats.take()
    }

    pub fn take_devices(&self) -> Vec<TestJayInputDevice> {
        self.devices.take()
    }

    pub fn take_errors(&self) -> Vec<String> {
        self.errors.take()
    }

    pub fn take_keymaps(&self) -> TestResult<Vec<String>> {
        let mut res = vec![];
        for keymap in self.keymaps.take() {
            let mut buf = vec![0u8; keymap.keymap_len as usize];
            let n = uapi::pread(keymap.keymap.raw(), &mut buf[..], 0)?.len();
            if n != buf.len() {
                bail!("Short read from keymap fd: {} < {}", n, buf.len());
            }
            res.push(String::from_utf8(buf)?);
        }
        Ok(res)
    }

    fn last_device<T>(
        &self,
        f: impl FnOnce(&mut TestJayInputDevice) -> T,
    ) -> Result<T, TestErrorError> {
        match self.devices.borrow_mut().last_mut() {
            Some(d) => Ok(f(d)),
            None => Err(TestErrorError(TestError::new(
                "Device property event without a preceding input_device event",
            ))),
        }
    }
}

synthetic_event_handler!(TestJayInput);

impl JayInputEventHandler for TestJayInput {
    type Error = TestErrorError;

    fn seat(&self, ev: Seat<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.seats.borrow_mut().push(TestJayInputSeat {
            name: ev.name.to_string(),
            repeat_rate: ev.repeat_rate,
            repeat_delay: ev.repeat_delay,
            hardware_cursor: ev.hardware_cursor,
        });
        Ok(())
    }

    fn input_device(&self, ev: InputDevice<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.devices.borrow_mut().push(TestJayInputDevice {
            id: ev.id,
            name: ev.name.to_string(),
            seat: ev.seat.to_string(),
            syspath: ev.syspath.to_string(),
            devnode: ev.devnode.to_string(),
            capabilities: ev.capabilities.to_vec(),
            accel_available: ev.accel_available,
            accel_profile: ev.accel_profile,
            accel_speed: ev.accel_speed,
            tap_available: ev.tap_available,
            tap_enabled: ev.tap_enabled,
            tap_drag_enabled: ev.tap_drag_enabled,
            tap_drag_lock_enabled: ev.tap_drag_lock_enabled,
            left_handed_available: ev.left_handed_available,
            left_handed: ev.left_handed,
            natural_scrolling_available: ev.natural_scrolling_available,
            natural_scrolling_enabled: ev.natural_scrolling_enabled,
            px_per_wheel_scroll: ev.px_per_wheel_scroll,
            transform_matrix: ev.transform_matrix.to_vec(),
            ..Default::default()
        });
        Ok(())
    }

    fn error(&self, ev: Error<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.errors.borrow_mut().push(ev.msg.to_string());
        Ok(())
    }

    fn keymap(&self, ev: Keymap, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.keymaps.borrow_mut().push(TestJayInputKeymap {
            keymap: ev.keymap,
            keymap_len: ev.keymap_len,
        });
        Ok(())
    }

    fn input_device_output(
        &self,
        ev: InputDeviceOutput<'_>,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        let id = ev.id;
        let output = ev.output.to_string();
        self.last_device(|d| {
            if d.id == id {
                d.output = Some(output);
                Ok(())
            } else {
                Err(TestErrorError(TestError::new(
                    "input_device_output refers to a different device",
                )))
            }
        })?
    }

    fn calibration_matrix(
        &self,
        ev: CalibrationMatrix,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.last_device(|d| {
            d.calibration_matrix = Some([[ev.m00, ev.m01, ev.m02], [ev.m10, ev.m11, ev.m12]]);
        })
    }

    fn click_method(&self, ev: ClickMethod, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.last_device(|d| d.click_method = Some(ev.click_method))
    }

    fn middle_button_emulation(
        &self,
        ev: MiddleButtonEmulation,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.last_device(|d| {
            d.middle_button_emulation_enabled = Some(ev.middle_button_emulation_enabled);
        })
    }

    fn scroll_methods(&self, ev: ScrollMethods, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.last_device(|d| d.scroll_methods = Some(ev.scroll_methods))
    }

    fn scroll_method(&self, ev: ScrollMethod, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.last_device(|d| d.scroll_method = Some(ev.scroll_method))
    }

    fn scroll_button(&self, ev: ScrollButton, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.last_device(|d| d.scroll_button = Some(ev.scroll_button))
    }

    fn scroll_button_lock(&self, ev: ScrollButtonLock, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.last_device(|d| d.scroll_button_lock = Some(ev.enabled))
    }

    fn disable_while_typing(
        &self,
        ev: DisableWhileTyping,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.last_device(|d| d.disable_while_typing = Some(ev.enabled))
    }
}
