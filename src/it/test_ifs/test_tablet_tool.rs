use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::ZwpTabletToolV2Id;
use crate::wire::zwp_tablet_tool_v2::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestTabletTool {
    pub id: ZwpTabletToolV2Id,
    pub client: Rc<Client>,
    pub tool_type: Cell<Option<u32>>,
    pub hardware_serial: Cell<Option<u64>>,
    pub hardware_id_wacom: Cell<Option<u64>>,
    pub capabilities: RefCell<Vec<u32>>,
    pub done: Cell<bool>,
    pub removed: Cell<bool>,
    pub proximity_in: TEEH<ProximityIn>,
    pub proximity_out: TEEH<ProximityOut>,
    pub down: TEEH<Down>,
    pub up: TEEH<Up>,
    pub motion: TEEH<Motion>,
    pub button: TEEH<Button>,
    pub frame: TEEH<Frame>,
}

synthetic_event_handler!(TestTabletTool);

impl ZwpTabletToolV2EventHandler for TestTabletTool {
    type Error = TestErrorError;

    fn type_(&self, ev: Type, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.tool_type.set(Some(ev.tool_type));
        Ok(())
    }

    fn hardware_serial(&self, ev: HardwareSerial, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.hardware_serial.set(Some(ev.hardware_serial));
        Ok(())
    }

    fn hardware_id_wacom(&self, ev: HardwareIdWacom, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.hardware_id_wacom.set(Some(ev.hardware_id));
        Ok(())
    }

    fn capability(&self, ev: Capability, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.capabilities.borrow_mut().push(ev.capability);
        Ok(())
    }

    fn done(&self, _ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.done.set(true);
        Ok(())
    }

    fn removed(&self, _ev: Removed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.removed.set(true);
        self.client.send_zwp_tablet_tool_v2_destroy(self.id);
        Ok(())
    }

    fn proximity_in(&self, ev: ProximityIn, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.proximity_in.push(ev);
        Ok(())
    }

    fn proximity_out(&self, ev: ProximityOut, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.proximity_out.push(ev);
        Ok(())
    }

    fn down(&self, ev: Down, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.down.push(ev);
        Ok(())
    }

    fn up(&self, ev: Up, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.up.push(ev);
        Ok(())
    }

    fn motion(&self, ev: Motion, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.motion.push(ev);
        Ok(())
    }

    fn pressure(&self, _ev: Pressure, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn distance(&self, _ev: Distance, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tilt(&self, _ev: Tilt, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn rotation(&self, _ev: Rotation, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn slider(&self, _ev: Slider, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn wheel(&self, _ev: Wheel, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn button(&self, ev: Button, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.button.push(ev);
        Ok(())
    }

    fn frame(&self, ev: Frame, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.frame.push(ev);
        Ok(())
    }
}
