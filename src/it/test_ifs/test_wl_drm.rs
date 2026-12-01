use crate::client::Client;
use crate::globals::Singleton;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_buffer::TestBuffer;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::WlBufferId;
use crate::wire::WlDrmId;
use crate::wire::wl_drm::*;
use bstr::BString;
use std::cell::Cell;
use std::rc::Rc;
use uapi::OwnedFd;

pub const WL_DRM_CAPABILITY_PRIME: u32 = 1;

pub struct TestWlDrm {
    pub client: Rc<Client>,
    pub device: TEEH<BString>,
    pub authenticated: TEEH<()>,
    pub capabilities: TEEH<u32>,
}

pub struct TestWlDrmPrimeBuffer<'a> {
    pub fd: &'a Rc<OwnedFd>,
    pub width: i32,
    pub height: i32,
    pub format: u32,
    pub offset: i32,
    pub stride: i32,
}

impl TestClient {
    pub fn new_wl_drm(&self) -> Rc<TestWlDrm> {
        let id: WlDrmId = self.client.get_synthetic_singleton(Singleton::WlDrm);
        let slf = Rc::new(TestWlDrm {
            client: self.client.clone(),
            device: Default::default(),
            authenticated: Default::default(),
            capabilities: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }
}

impl TestWlDrm {
    pub fn authenticate(&self, id: u32) {
        self.client.send_wl_drm_authenticate(id);
    }

    pub fn create_buffer(&self, name: u32, width: i32, height: i32, stride: u32, format: u32) {
        let id = self.client.new_synthetic_id();
        self.client
            .send_wl_drm_create_buffer(id, name, width, height, stride, format);
    }

    pub fn create_planar_buffer(&self, name: u32, width: i32, height: i32, format: u32) {
        let id = self.client.new_synthetic_id();
        self.client.send_wl_drm_create_planar_buffer(
            id,
            name,
            width,
            height,
            format,
            0,
            width * 4,
            0,
            0,
            0,
            0,
        );
    }

    pub fn create_prime_buffer(&self, buffer: &TestWlDrmPrimeBuffer<'_>) -> Rc<TestBuffer> {
        let id: WlBufferId = self.client.new_synthetic_id();
        self.client.send_wl_drm_create_prime_buffer(
            id,
            buffer.fd,
            buffer.width,
            buffer.height,
            buffer.format,
            buffer.offset,
            buffer.stride,
            0,
            0,
            0,
            0,
        );
        let buffer = Rc::new(TestBuffer {
            id,
            released: Cell::new(true),
        });
        self.client.set_synthetic_event_handler(id, &buffer);
        buffer
    }
}

synthetic_event_handler!(TestWlDrm);

impl WlDrmEventHandler for TestWlDrm {
    type Error = TestErrorError;

    fn device(&self, ev: Device<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.device.push(ev.name.to_owned());
        Ok(())
    }

    fn format(&self, _ev: Format, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn authenticated(&self, _ev: Authenticated, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.authenticated.push(());
        Ok(())
    }

    fn capabilities(&self, ev: Capabilities, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.capabilities.push(ev.value);
        Ok(())
    }
}
