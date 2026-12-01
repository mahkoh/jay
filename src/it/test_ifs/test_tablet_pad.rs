use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_tablet_pad_group::TestTabletPadGroup;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::ZwpTabletPadV2Id;
use crate::wire::zwp_tablet_pad_v2::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestTabletPad {
    pub id: ZwpTabletPadV2Id,
    pub client: Rc<Client>,
    pub path: RefCell<Option<String>>,
    pub buttons: Cell<Option<u32>>,
    pub groups: RefCell<Vec<Rc<TestTabletPadGroup>>>,
    pub done: Cell<bool>,
    pub removed: Cell<bool>,
    pub enter: TEEH<Enter>,
    pub leave: TEEH<Leave>,
    pub button: TEEH<Button>,
}

impl TestTabletPad {
    pub fn destroy(&self) {
        self.client.send_zwp_tablet_pad_v2_destroy(self.id);
    }

    pub fn group(&self, idx: usize) -> Rc<TestTabletPadGroup> {
        self.groups.borrow()[idx].clone()
    }
}

synthetic_event_handler!(TestTabletPad);

impl ZwpTabletPadV2EventHandler for TestTabletPad {
    type Error = TestErrorError;

    fn group(&self, ev: Group, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let group = Rc::new(TestTabletPadGroup {
            id: ev.pad_group,
            client: self.client.clone(),
            buttons: Default::default(),
            modes: Cell::new(None),
            rings: Default::default(),
            strips: Default::default(),
            dials: Default::default(),
            done: Cell::new(false),
            mode_switch: Default::default(),
        });
        self.client
            .set_synthetic_event_handler(ev.pad_group, &group);
        self.groups.borrow_mut().push(group);
        Ok(())
    }

    fn path(&self, ev: Path<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.path.borrow_mut() = Some(ev.path.to_string());
        Ok(())
    }

    fn buttons(&self, ev: Buttons, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.buttons.set(Some(ev.buttons));
        Ok(())
    }

    fn done(&self, _ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.done.set(true);
        Ok(())
    }

    fn button(&self, ev: Button, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.button.push(ev);
        Ok(())
    }

    fn enter(&self, ev: Enter, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.enter.push(ev);
        Ok(())
    }

    fn leave(&self, ev: Leave, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.leave.push(ev);
        Ok(())
    }

    fn removed(&self, _ev: Removed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.removed.set(true);
        self.destroy();
        Ok(())
    }
}
