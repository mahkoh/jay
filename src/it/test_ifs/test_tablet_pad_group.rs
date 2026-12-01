use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_tablet_pad_dial::TestTabletPadDial;
use crate::it::test_ifs::test_tablet_pad_ring::TestTabletPadRing;
use crate::it::test_ifs::test_tablet_pad_strip::TestTabletPadStrip;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::ZwpTabletPadGroupV2Id;
use crate::wire::zwp_tablet_pad_group_v2::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestTabletPadGroup {
    pub id: ZwpTabletPadGroupV2Id,
    pub client: Rc<Client>,
    pub buttons: RefCell<Vec<u32>>,
    pub modes: Cell<Option<u32>>,
    pub rings: RefCell<Vec<Rc<TestTabletPadRing>>>,
    pub strips: RefCell<Vec<Rc<TestTabletPadStrip>>>,
    pub dials: RefCell<Vec<Rc<TestTabletPadDial>>>,
    pub done: Cell<bool>,
    pub mode_switch: TEEH<ModeSwitch>,
}

impl TestTabletPadGroup {
    pub fn destroy(&self) {
        self.client.send_zwp_tablet_pad_group_v2_destroy(self.id);
    }

    pub fn ring(&self, idx: usize) -> Rc<TestTabletPadRing> {
        self.rings.borrow()[idx].clone()
    }

    pub fn strip(&self, idx: usize) -> Rc<TestTabletPadStrip> {
        self.strips.borrow()[idx].clone()
    }

    pub fn dial(&self, idx: usize) -> Rc<TestTabletPadDial> {
        self.dials.borrow()[idx].clone()
    }
}

synthetic_event_handler!(TestTabletPadGroup);

impl ZwpTabletPadGroupV2EventHandler for TestTabletPadGroup {
    type Error = TestErrorError;

    fn buttons(&self, ev: Buttons<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.buttons.borrow_mut() = ev.buttons.to_vec();
        Ok(())
    }

    fn ring(&self, ev: Ring, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let ring = Rc::new(TestTabletPadRing {
            id: ev.ring,
            client: self.client.clone(),
            source: Default::default(),
            angle: Default::default(),
            stop: Default::default(),
            frame: Default::default(),
        });
        self.client.set_synthetic_event_handler(ev.ring, &ring);
        self.rings.borrow_mut().push(ring);
        Ok(())
    }

    fn strip(&self, ev: Strip, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let strip = Rc::new(TestTabletPadStrip {
            id: ev.strip,
            client: self.client.clone(),
            source: Default::default(),
            position: Default::default(),
            stop: Default::default(),
            frame: Default::default(),
        });
        self.client.set_synthetic_event_handler(ev.strip, &strip);
        self.strips.borrow_mut().push(strip);
        Ok(())
    }

    fn modes(&self, ev: Modes, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.modes.set(Some(ev.modes));
        Ok(())
    }

    fn done(&self, _ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.done.set(true);
        Ok(())
    }

    fn mode_switch(&self, ev: ModeSwitch, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.mode_switch.push(ev);
        Ok(())
    }

    fn dial(&self, ev: Dial, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let dial = Rc::new(TestTabletPadDial {
            id: ev.dial,
            client: self.client.clone(),
            delta: Default::default(),
            frame: Default::default(),
        });
        self.client.set_synthetic_event_handler(ev.dial, &dial);
        self.dials.borrow_mut().push(dial);
        Ok(())
    }
}
