use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_ext_image_copy_capture_frame::TestExtImageCopyCaptureFrame;
use crate::wire::ExtForeignToplevelHandleV1Id;
use crate::wire::ExtImageCaptureSourceV1Id;
use crate::wire::ExtImageCopyCaptureSessionV1Id;
use crate::wire::WlOutputId;
use crate::wire::ext_image_copy_capture_session_v1::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestExtImageCopyCaptureSession {
    pub id: ExtImageCopyCaptureSessionV1Id,
    pub client: Rc<Client>,
    pub width: Cell<u32>,
    pub height: Cell<u32>,
    pub shm_formats: RefCell<Vec<u32>>,
    pub done: Cell<bool>,
    pub stopped: Cell<bool>,
}

impl TestClient {
    pub fn create_output_image_capture_source(
        &self,
        output: WlOutputId,
    ) -> ExtImageCaptureSourceV1Id {
        self.client
            .send_ext_output_image_capture_source_manager_v1_create_source(output)
    }

    pub fn create_toplevel_image_capture_source(
        &self,
        toplevel: ExtForeignToplevelHandleV1Id,
    ) -> ExtImageCaptureSourceV1Id {
        self.client
            .send_ext_foreign_toplevel_image_capture_source_manager_v1_create_source(toplevel)
    }

    pub fn create_image_copy_capture_session(
        &self,
        source: ExtImageCaptureSourceV1Id,
    ) -> Rc<TestExtImageCopyCaptureSession> {
        let id = self
            .client
            .send_ext_image_copy_capture_manager_v1_create_session(source, 0);
        let slf = Rc::new(TestExtImageCopyCaptureSession {
            id,
            client: self.client.clone(),
            width: Default::default(),
            height: Default::default(),
            shm_formats: Default::default(),
            done: Default::default(),
            stopped: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }
}

impl TestExtImageCopyCaptureSession {
    pub fn create_frame(&self) -> Rc<TestExtImageCopyCaptureFrame> {
        let id = self
            .client
            .send_ext_image_copy_capture_session_v1_create_frame(self.id);
        let frame = Rc::new(TestExtImageCopyCaptureFrame {
            id,
            client: self.client.clone(),
            transform: Default::default(),
            damage: Default::default(),
            presentation_time: Default::default(),
            result: Default::default(),
            result_changed: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &frame);
        frame
    }
}

synthetic_event_handler!(TestExtImageCopyCaptureSession);

impl ExtImageCopyCaptureSessionV1EventHandler for TestExtImageCopyCaptureSession {
    type Error = TestErrorError;

    fn buffer_size(&self, ev: BufferSize, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.width.set(ev.width);
        self.height.set(ev.height);
        Ok(())
    }

    fn shm_format(&self, ev: ShmFormat, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.shm_formats.borrow_mut().push(ev.format);
        Ok(())
    }

    fn dmabuf_device(&self, _ev: DmabufDevice, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn dmabuf_format(&self, _ev: DmabufFormat<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn done(&self, _ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.done.set(true);
        Ok(())
    }

    fn stopped(&self, _ev: Stopped, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.stopped.set(true);
        Ok(())
    }
}
