use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::wire::ZwpTabletV2Id;
use crate::wire::zwp_tablet_v2::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestTablet {
    pub id: ZwpTabletV2Id,
    pub client: Rc<Client>,
    pub name: RefCell<Option<String>>,
    pub vid: Cell<Option<u32>>,
    pub pid: Cell<Option<u32>>,
    pub path: RefCell<Option<String>>,
    pub bustype: Cell<Option<u32>>,
    pub done: Cell<bool>,
    pub removed: Cell<bool>,
}

synthetic_event_handler!(TestTablet);

impl ZwpTabletV2EventHandler for TestTablet {
    type Error = TestErrorError;

    fn name(&self, ev: Name<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.name.borrow_mut() = Some(ev.name.to_string());
        Ok(())
    }

    fn id_(&self, ev: Id, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.vid.set(Some(ev.vid));
        self.pid.set(Some(ev.pid));
        Ok(())
    }

    fn path(&self, ev: Path<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.path.borrow_mut() = Some(ev.path.to_string());
        Ok(())
    }

    fn done(&self, _ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.done.set(true);
        Ok(())
    }

    fn removed(&self, _ev: Removed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.removed.set(true);
        self.client.send_zwp_tablet_v2_destroy(self.id);
        Ok(())
    }

    fn bustype(&self, ev: Bustype, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.bustype.set(Some(ev.bustype));
        Ok(())
    }
}
