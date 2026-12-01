use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_image_description_info::TestImageDescriptionInfo;
use crate::wire::WpImageDescriptionV1Id;
use crate::wire::wp_image_description_v1::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestImageDescription {
    pub id: WpImageDescriptionV1Id,
    pub client: Rc<Client>,
    pub identity: Cell<Option<u64>>,
    pub failed: RefCell<Option<TestImageDescriptionFailure>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TestImageDescriptionFailure {
    pub cause: u32,
    pub msg: String,
}

impl TestImageDescription {
    pub fn new(client: &Rc<Client>, id: WpImageDescriptionV1Id) -> Rc<Self> {
        let slf = Rc::new(Self {
            id,
            client: client.clone(),
            identity: Default::default(),
            failed: Default::default(),
        });
        client.set_synthetic_event_handler(id, &slf);
        slf
    }

    pub fn destroy(&self) {
        self.client.send_wp_image_description_v1_destroy(self.id);
    }

    pub fn identity(&self) -> TestResult<u64> {
        if let Some(failed) = &*self.failed.borrow() {
            bail!(
                "Image description failed with cause {}: {}",
                failed.cause,
                failed.msg,
            );
        }
        match self.identity.get() {
            Some(identity) => Ok(identity),
            None => bail!("Image description is not ready"),
        }
    }

    pub fn get_information(&self) -> Rc<TestImageDescriptionInfo> {
        let id = self
            .client
            .send_wp_image_description_v1_get_information(self.id);
        TestImageDescriptionInfo::new(&self.client, id)
    }
}

synthetic_event_handler!(TestImageDescription);

impl WpImageDescriptionV1EventHandler for TestImageDescription {
    type Error = TestErrorError;

    fn failed(&self, ev: Failed<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.failed.borrow_mut() = Some(TestImageDescriptionFailure {
            cause: ev.cause,
            msg: ev.msg.to_string(),
        });
        Ok(())
    }

    fn ready(&self, ev: Ready, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.identity.set(Some(ev.identity as u64));
        Ok(())
    }

    fn ready2(&self, ev: Ready2, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.identity.set(Some(ev.identity));
        Ok(())
    }
}
