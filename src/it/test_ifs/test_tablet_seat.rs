use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_seat::TestSeat;
use crate::it::test_ifs::test_tablet::TestTablet;
use crate::it::test_ifs::test_tablet_tool::TestTabletTool;
use crate::wire::zwp_tablet_seat_v2::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestTabletSeat {
    pub client: Rc<Client>,
    pub tablets: RefCell<Vec<Rc<TestTablet>>>,
    pub tools: RefCell<Vec<Rc<TestTabletTool>>>,
}

impl TestClient {
    pub fn get_tablet_seat(&self, seat: &TestSeat) -> Rc<TestTabletSeat> {
        let id = self
            .client
            .send_zwp_tablet_manager_v2_get_tablet_seat(seat.id);
        let slf = Rc::new(TestTabletSeat {
            client: self.client.clone(),
            tablets: Default::default(),
            tools: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }
}

synthetic_event_handler!(TestTabletSeat);

impl ZwpTabletSeatV2EventHandler for TestTabletSeat {
    type Error = TestErrorError;

    fn tablet_added(&self, ev: TabletAdded, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let tablet = Rc::new(TestTablet {
            id: ev.id,
            client: self.client.clone(),
            name: Default::default(),
            vid: Cell::new(None),
            pid: Cell::new(None),
            path: Default::default(),
            bustype: Cell::new(None),
            done: Cell::new(false),
            removed: Cell::new(false),
        });
        self.client.set_synthetic_event_handler(ev.id, &tablet);
        self.tablets.borrow_mut().push(tablet);
        Ok(())
    }

    fn tool_added(&self, ev: ToolAdded, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let tool = Rc::new(TestTabletTool {
            id: ev.id,
            client: self.client.clone(),
            tool_type: Cell::new(None),
            hardware_serial: Cell::new(None),
            hardware_id_wacom: Cell::new(None),
            capabilities: Default::default(),
            done: Cell::new(false),
            removed: Cell::new(false),
            proximity_in: Default::default(),
            proximity_out: Default::default(),
            down: Default::default(),
            up: Default::default(),
            motion: Default::default(),
            button: Default::default(),
            frame: Default::default(),
        });
        self.client.set_synthetic_event_handler(ev.id, &tool);
        self.tools.borrow_mut().push(tool);
        Ok(())
    }

    fn pad_added(&self, _ev: PadAdded, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }
}
