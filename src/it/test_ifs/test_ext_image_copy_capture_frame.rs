use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::rect::Rect;
use crate::utils::asyncevent::AsyncEvent;
use crate::wire::ExtImageCopyCaptureFrameV1Id;
use crate::wire::WlBufferId;
use crate::wire::ext_image_copy_capture_frame_v1::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

pub const FAILURE_REASON_STOPPED: u32 = 2;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum TestFrameResult {
    Ready,
    Failed { reason: u32 },
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct TestPresentationTime {
    pub tv_sec: u64,
    pub tv_nsec: u32,
}

pub struct TestExtImageCopyCaptureFrame {
    pub id: ExtImageCopyCaptureFrameV1Id,
    pub client: Rc<Client>,
    pub transform: Cell<Option<u32>>,
    pub damage: RefCell<Vec<Rect>>,
    pub presentation_time: Cell<Option<TestPresentationTime>>,
    pub result: Cell<Option<TestFrameResult>>,
    pub result_changed: AsyncEvent,
}

impl TestExtImageCopyCaptureFrame {
    pub fn attach_buffer(&self, buffer: WlBufferId) {
        self.client
            .send_ext_image_copy_capture_frame_v1_attach_buffer(self.id, buffer);
    }

    pub fn damage_buffer(&self, x: i32, y: i32, width: i32, height: i32) {
        self.client
            .send_ext_image_copy_capture_frame_v1_damage_buffer(self.id, x, y, width, height);
    }

    pub fn capture(&self) {
        self.client
            .send_ext_image_copy_capture_frame_v1_capture(self.id);
    }

    pub fn destroy(&self) {
        self.client
            .send_ext_image_copy_capture_frame_v1_destroy(self.id);
    }

    pub async fn result(&self) -> TestFrameResult {
        loop {
            if let Some(result) = self.result.get() {
                return result;
            }
            self.result_changed.triggered().await;
        }
    }

    fn set_result(&self, result: TestFrameResult) {
        self.result.set(Some(result));
        self.result_changed.trigger();
    }
}

synthetic_event_handler!(TestExtImageCopyCaptureFrame);

impl ExtImageCopyCaptureFrameV1EventHandler for TestExtImageCopyCaptureFrame {
    type Error = TestErrorError;

    fn transform(&self, ev: Transform, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.transform.set(Some(ev.transform));
        Ok(())
    }

    fn damage(&self, ev: Damage, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let Some(rect) = Rect::new_sized(ev.x, ev.y, ev.width, ev.height) else {
            bail!("Compositor sent invalid damage");
        };
        self.damage.borrow_mut().push(rect);
        Ok(())
    }

    fn presentation_time(&self, ev: PresentationTime, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.presentation_time.set(Some(TestPresentationTime {
            tv_sec: ev.tv_sec,
            tv_nsec: ev.tv_nsec,
        }));
        Ok(())
    }

    fn ready(&self, _ev: Ready, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        if self.result.get().is_some() {
            bail!("Compositor sent ready after the frame was already complete");
        }
        self.set_result(TestFrameResult::Ready);
        Ok(())
    }

    fn failed(&self, ev: Failed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        if self.result.get().is_some() {
            bail!("Compositor sent failed after the frame was already complete");
        }
        self.set_result(TestFrameResult::Failed { reason: ev.reason });
        Ok(())
    }
}
