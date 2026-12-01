use crate::client::Client;
use crate::fixed::Fixed;
use crate::it::test_ifs::test_wlr_output_mode::TestWlrOutputMode;
use crate::wire::ZwlrOutputConfigurationHeadV1Id;
use std::rc::Rc;

pub struct TestWlrOutputConfigurationHead {
    pub id: ZwlrOutputConfigurationHeadV1Id,
    pub client: Rc<Client>,
}

impl TestWlrOutputConfigurationHead {
    pub fn set_mode(&self, mode: &TestWlrOutputMode) {
        self.client
            .send_zwlr_output_configuration_head_v1_set_mode(self.id, mode.id);
    }

    pub fn set_custom_mode(&self, width: i32, height: i32, refresh: i32) {
        self.client
            .send_zwlr_output_configuration_head_v1_set_custom_mode(
                self.id, width, height, refresh,
            );
    }

    pub fn set_position(&self, x: i32, y: i32) {
        self.client
            .send_zwlr_output_configuration_head_v1_set_position(self.id, x, y);
    }

    pub fn set_transform(&self, transform: i32) {
        self.client
            .send_zwlr_output_configuration_head_v1_set_transform(self.id, transform);
    }

    pub fn set_scale(&self, scale: Fixed) {
        self.client
            .send_zwlr_output_configuration_head_v1_set_scale(self.id, scale);
    }

    pub fn set_adaptive_sync(&self, state: u32) {
        self.client
            .send_zwlr_output_configuration_head_v1_set_adaptive_sync(self.id, state);
    }
}
