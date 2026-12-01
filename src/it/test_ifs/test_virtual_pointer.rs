use crate::backend::AxisSource;
use crate::backend::ButtonState;
use crate::backend::ScrollAxis;
use crate::client::Client;
use crate::fixed::Fixed;
use crate::ifs::wl_seat::wl_pointer;
use crate::it::test_client::TestClient;
use crate::it::test_ifs::test_seat::TestSeat;
use crate::wire::WlOutputId;
use crate::wire::ZwlrVirtualPointerV1Id;
use std::rc::Rc;

pub struct TestVirtualPointer {
    pub id: ZwlrVirtualPointerV1Id,
    pub client: Rc<Client>,
}

impl TestVirtualPointer {
    pub fn motion(&self, time: u32, dx: Fixed, dy: Fixed) {
        self.client
            .send_zwlr_virtual_pointer_v1_motion(self.id, time, dx, dy);
    }

    pub fn motion_absolute(&self, time: u32, x: u32, y: u32, x_extent: u32, y_extent: u32) {
        self.client
            .send_zwlr_virtual_pointer_v1_motion_absolute(self.id, time, x, y, x_extent, y_extent);
    }

    pub fn button(&self, time: u32, button: u32, state: ButtonState) {
        let state = match state {
            ButtonState::Released => wl_pointer::RELEASED,
            ButtonState::Pressed => wl_pointer::PRESSED,
        };
        self.client
            .send_zwlr_virtual_pointer_v1_button(self.id, time, button, state);
    }

    pub fn axis(&self, time: u32, axis: ScrollAxis, value: Fixed) {
        self.client
            .send_zwlr_virtual_pointer_v1_axis(self.id, time, axis as u32, value);
    }

    pub fn frame(&self) {
        self.client.send_zwlr_virtual_pointer_v1_frame(self.id);
    }

    pub fn axis_source(&self, source: AxisSource) {
        self.client
            .send_zwlr_virtual_pointer_v1_axis_source(self.id, source as u32);
    }

    pub fn axis_stop(&self, time: u32, axis: ScrollAxis) {
        self.client
            .send_zwlr_virtual_pointer_v1_axis_stop(self.id, time, axis as u32);
    }

    pub fn axis_discrete(&self, time: u32, axis: ScrollAxis, value: Fixed, discrete: i32) {
        self.client.send_zwlr_virtual_pointer_v1_axis_discrete(
            self.id,
            time,
            axis as u32,
            value,
            discrete,
        );
    }

    pub fn destroy(&self) {
        self.client.send_zwlr_virtual_pointer_v1_destroy(self.id);
    }
}

impl TestClient {
    pub fn create_virtual_pointer(&self, seat: &TestSeat) -> Rc<TestVirtualPointer> {
        let id = self
            .client
            .send_zwlr_virtual_pointer_manager_v1_create_virtual_pointer(seat.id);
        Rc::new(TestVirtualPointer {
            id,
            client: self.client.clone(),
        })
    }

    pub fn create_virtual_pointer_with_output(
        &self,
        seat: &TestSeat,
        output: WlOutputId,
    ) -> Rc<TestVirtualPointer> {
        let id = self
            .client
            .send_zwlr_virtual_pointer_manager_v1_create_virtual_pointer_with_output(
                seat.id, output,
            );
        Rc::new(TestVirtualPointer {
            id,
            client: self.client.clone(),
        })
    }
}
