use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_wlr_output_configuration_head::TestWlrOutputConfigurationHead;
use crate::it::test_ifs::test_wlr_output_head::TestWlrOutputHead;
use crate::wire::ZwlrOutputConfigurationV1Id;
use crate::wire::zwlr_output_configuration_v1::*;
use std::cell::Cell;
use std::rc::Rc;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum TestWlrOutputConfigurationResult {
    Succeeded,
    Failed,
    Cancelled,
}

pub struct TestWlrOutputConfiguration {
    pub id: ZwlrOutputConfigurationV1Id,
    pub client: Rc<Client>,
    pub result: Cell<Option<TestWlrOutputConfigurationResult>>,
}

impl TestWlrOutputConfiguration {
    pub fn enable_head(&self, head: &TestWlrOutputHead) -> Rc<TestWlrOutputConfigurationHead> {
        let id = self
            .client
            .send_zwlr_output_configuration_v1_enable_head(self.id, head.id);
        Rc::new(TestWlrOutputConfigurationHead {
            id,
            client: self.client.clone(),
        })
    }

    pub fn apply(&self) {
        self.client.send_zwlr_output_configuration_v1_apply(self.id);
    }

    pub fn test(&self) {
        self.client.send_zwlr_output_configuration_v1_test(self.id);
    }

    fn destroy(&self) {
        self.client
            .send_zwlr_output_configuration_v1_destroy(self.id);
    }

    fn set_result(&self, result: TestWlrOutputConfigurationResult) {
        self.result.set(Some(result));
        self.destroy();
    }
}

synthetic_event_handler!(TestWlrOutputConfiguration);

impl ZwlrOutputConfigurationV1EventHandler for TestWlrOutputConfiguration {
    type Error = TestErrorError;

    fn succeeded(&self, _ev: Succeeded, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.set_result(TestWlrOutputConfigurationResult::Succeeded);
        Ok(())
    }

    fn failed(&self, _ev: Failed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.set_result(TestWlrOutputConfigurationResult::Failed);
        Ok(())
    }

    fn cancelled(&self, _ev: Cancelled, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.set_result(TestWlrOutputConfigurationResult::Cancelled);
        Ok(())
    }
}
