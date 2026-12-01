use crate::it::test_error::TestErrorError;
use crate::wire::WlOutputId;
use crate::wire::wp_presentation_feedback::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct TestPresented {
    pub tv_sec: u64,
    pub tv_nsec: u32,
    pub refresh: u32,
    pub seq: u64,
    pub flags: u32,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum TestPresentationResult {
    Presented(TestPresented),
    Discarded,
}

pub struct TestPresentationFeedback {
    pub sync_outputs: RefCell<Vec<WlOutputId>>,
    pub result: Cell<Option<TestPresentationResult>>,
}

impl TestPresentationFeedback {
    fn set_result(&self, result: TestPresentationResult) -> Result<(), TestErrorError> {
        if let Some(prev) = self.result.replace(Some(result)) {
            bail!(
                "Compositor sent {:?} after {:?} for the same feedback",
                result,
                prev,
            );
        }
        Ok(())
    }
}

synthetic_event_handler!(TestPresentationFeedback);

impl WpPresentationFeedbackEventHandler for TestPresentationFeedback {
    type Error = TestErrorError;

    fn sync_output(&self, ev: SyncOutput, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        if self.result.get().is_some() {
            bail!("Compositor sent sync_output after the feedback was completed");
        }
        self.sync_outputs.borrow_mut().push(ev.output);
        Ok(())
    }

    fn presented(&self, ev: Presented, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.set_result(TestPresentationResult::Presented(TestPresented {
            tv_sec: ev.tv_sec,
            tv_nsec: ev.tv_nsec,
            refresh: ev.refresh,
            seq: ev.seq,
            flags: ev.flags,
        }))
    }

    fn discarded(&self, _ev: Discarded, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.set_result(TestPresentationResult::Discarded)
    }
}
