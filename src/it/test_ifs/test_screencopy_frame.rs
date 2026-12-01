use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_shm_buffer::TestShmBuffer;
use crate::wire::WlOutputId;
use crate::wire::ZwlrScreencopyFrameV1Id;
use crate::wire::zwlr_screencopy_frame_v1::*;
use std::cell::Cell;
use std::rc::Rc;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct TestScreencopyBuffer {
    pub format: u32,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct TestScreencopyLinuxDmabuf {
    pub format: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct TestScreencopyDamage {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

pub struct TestScreencopyFrame {
    pub id: ZwlrScreencopyFrameV1Id,
    pub client: Rc<Client>,
    pub buffer: Cell<Option<TestScreencopyBuffer>>,
    pub linux_dmabuf: Cell<Option<TestScreencopyLinuxDmabuf>>,
    pub buffer_done: Cell<bool>,
    pub damage: Cell<Option<TestScreencopyDamage>>,
    pub ready: Cell<bool>,
    pub failed: Cell<bool>,
}

impl TestScreencopyFrame {
    pub fn copy(&self, buffer: &TestShmBuffer) {
        self.client
            .send_zwlr_screencopy_frame_v1_copy(self.id, buffer.buffer.id);
    }

    pub fn copy_with_damage(&self, buffer: &TestShmBuffer) {
        self.client
            .send_zwlr_screencopy_frame_v1_copy_with_damage(self.id, buffer.buffer.id);
    }
}

synthetic_event_handler!(TestScreencopyFrame);

impl ZwlrScreencopyFrameV1EventHandler for TestScreencopyFrame {
    type Error = TestErrorError;

    fn buffer(&self, ev: Buffer, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.buffer.set(Some(TestScreencopyBuffer {
            format: ev.format,
            width: ev.width,
            height: ev.height,
            stride: ev.stride,
        }));
        Ok(())
    }

    fn flags(&self, _ev: Flags, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn ready(&self, _ev: Ready, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.ready.set(true);
        Ok(())
    }

    fn failed(&self, _ev: Failed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.failed.set(true);
        Ok(())
    }

    fn damage(&self, ev: Damage, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.damage.set(Some(TestScreencopyDamage {
            x: ev.x,
            y: ev.y,
            width: ev.width,
            height: ev.height,
        }));
        Ok(())
    }

    fn linux_dmabuf(&self, ev: LinuxDmabuf, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.linux_dmabuf.set(Some(TestScreencopyLinuxDmabuf {
            format: ev.format,
            width: ev.width,
            height: ev.height,
        }));
        Ok(())
    }

    fn buffer_done(&self, _ev: BufferDone, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.buffer_done.set(true);
        Ok(())
    }
}

impl TestClient {
    pub fn capture_output(&self, output: WlOutputId) -> Rc<TestScreencopyFrame> {
        let id = self
            .client
            .send_zwlr_screencopy_manager_v1_capture_output(0, output);
        self.new_screencopy_frame(id)
    }

    pub fn capture_output_region(
        &self,
        output: WlOutputId,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> Rc<TestScreencopyFrame> {
        let id = self
            .client
            .send_zwlr_screencopy_manager_v1_capture_output_region(0, output, x, y, width, height);
        self.new_screencopy_frame(id)
    }

    fn new_screencopy_frame(&self, id: ZwlrScreencopyFrameV1Id) -> Rc<TestScreencopyFrame> {
        let frame = Rc::new(TestScreencopyFrame {
            id,
            client: self.client.clone(),
            buffer: Default::default(),
            linux_dmabuf: Default::default(),
            buffer_done: Default::default(),
            damage: Default::default(),
            ready: Default::default(),
            failed: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &frame);
        frame
    }
}
