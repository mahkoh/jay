use crate::backend::transaction::BackendConnectorTransactionError;
use crate::backend::transaction::ConnectorTransaction;
use crate::client::ClientId;
use crate::control_center::CCI_IDLE;
use crate::ifs::ext_idle_notification_v1::ExtIdleNotificationV1;
use crate::ifs::wl_surface::zwp_idle_inhibitor_v1::IdleInhibitorId;
use crate::ifs::wl_surface::zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1;
use crate::io_uring::PendingTimeout;
use crate::io_uring::TimeoutCallback;
use crate::state::State;
use crate::tree::OutputNode;
use crate::tree::OutputNodeId;
use crate::tree::TreeTimeline::RenderTL;
use crate::tree::VblankListener;
use crate::utils::asyncevent::AsyncEvent;
use crate::utils::cell_ext::CellExt;
use crate::utils::copyhashmap::CopyHashMap;
use crate::utils::errorfmt::ErrorFmt;
use crate::utils::event_listener::EventListener;
use crate::utils::fx_hash::FHashMap;
use crate::utils::hash_map_ext::HashMapExt;
use crate::utils::type_view::TypeView;
use crate::utils::type_view::TypeViewExt1;
use crate::wire::ExtIdleNotificationV1Id;
use az::saturating_cast;
use jay_algorithms::oserror::OsError;
use run_on_drop::on_drop;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;
use std::rc::Weak;
use std::time::Duration;

pub async fn idle(state: Rc<State>) {
    state.idle.change.trigger();
    state.idle.timeout_changed.set(true);
    let idle = Rc::new(Idle {
        last_input: Cell::new(state.now_nsec()),
        state,
        timeout: Default::default(),
        dead: Default::default(),
        is_inhibited: Default::default(),
    });
    let _reset_timeout = on_drop(|| {
        idle.timeout.take();
    });
    idle.run().await;
}

struct Idle {
    state: Rc<State>,
    timeout: Cell<Option<PendingTimeout>>,
    dead: Cell<bool>,
    is_inhibited: Cell<bool>,
    last_input: Cell<u64>,
}

pub struct IdleState {
    pub input: Cell<bool>,
    pub change: AsyncEvent,
    pub timeout: Cell<u64>,
    pub grace_period: Cell<u64>,
    pub fade_period: Cell<u64>,
    timeout_changed: Cell<bool>,
    pub inhibitors: CopyHashMap<IdleInhibitorId, Rc<ZwpIdleInhibitorV1>>,
    inhibitors_changed: Cell<bool>,
    pub backend_idle: Cell<bool>,
    /// Whether the idle timeout has fired, meaning that connectors should be inactive.
    pub is_idle: Cell<bool>,
    inhibited_idle_notifications:
        CopyHashMap<(ClientId, ExtIdleNotificationV1Id), Rc<ExtIdleNotificationV1>>,
    pub grace_period_start: Cell<Option<u64>>,
    outputs: RefCell<FHashMap<OutputNodeId, IdleOutput>>,
}

struct IdleOutput {
    on: Rc<OutputNode>,
    listener: EventListener<dyn VblankListener>,
}

const NS_PER_SEC: u64 = 1_000_000_000;

impl Default for IdleState {
    fn default() -> Self {
        Self {
            input: Default::default(),
            change: Default::default(),
            timeout: Cell::new(10 * 60 * NS_PER_SEC),
            grace_period: Cell::new(5 * NS_PER_SEC),
            fade_period: Cell::new(1 * NS_PER_SEC),
            timeout_changed: Default::default(),
            inhibitors: Default::default(),
            inhibitors_changed: Default::default(),
            inhibited_idle_notifications: Default::default(),
            backend_idle: Cell::new(true),
            is_idle: Default::default(),
            grace_period_start: Default::default(),
            outputs: Default::default(),
        }
    }
}

impl IdleState {
    pub fn clear(&self) {
        self.outputs.borrow_mut().clear();
    }

    pub fn set_timeout(&self, state: &State, timeout: Duration) {
        self.timeout.set(saturating_cast(timeout.as_nanos()));
        self.timeout_changed(state);
    }

    pub fn set_grace_period(&self, state: &State, grace_period: Duration) {
        self.grace_period
            .set(saturating_cast(grace_period.as_nanos()));
        self.timeout_changed(state);
    }

    pub fn set_fade_period(&self, state: &State, fade_period: Duration) {
        self.fade_period
            .set(saturating_cast(fade_period.as_nanos()));
        self.timeout_changed(state);
    }

    fn timeout_changed(&self, state: &State) {
        self.timeout_changed.set(true);
        self.change.trigger();
        state.trigger_cci(CCI_IDLE);
    }

    pub fn add_inhibitor(&self, state: &State, inhibitor: &Rc<ZwpIdleInhibitorV1>) {
        self.inhibitors.set(inhibitor.inhibit_id, inhibitor.clone());
        self.inhibitors_changed(state);
    }

    pub fn remove_inhibitor(&self, state: &State, inhibitor: &ZwpIdleInhibitorV1) {
        self.inhibitors.remove(&inhibitor.inhibit_id);
        self.inhibitors_changed(state);
        if self.inhibitors.is_empty() {
            self.resume_inhibited_notifications();
        }
    }

    fn inhibitors_changed(&self, state: &State) {
        self.inhibitors_changed.set(true);
        self.change.trigger();
        state.trigger_cci(CCI_IDLE);
    }

    fn resume_inhibited_notifications(&self) {
        for notification in self.inhibited_idle_notifications.lock().drain_values() {
            notification.resume.trigger();
        }
    }

    pub fn add_inhibited_notification(&self, n: &Rc<ExtIdleNotificationV1>) {
        self.inhibited_idle_notifications
            .set((n.client.id, n.id), n.clone());
    }

    pub fn remove_inhibited_notification(&self, n: &ExtIdleNotificationV1) {
        self.inhibited_idle_notifications
            .remove(&(n.client.id, n.id));
    }

    pub fn add_output(&self, state: &Rc<State>, on: &Rc<OutputNode>) {
        let listener = EventListener::new(
            Rc::downgrade(state.tv_wrap_rc_ref::<StateIdleView>()) as Weak<dyn VblankListener>
        );
        if self.grace_period_start.is_some() {
            listener.attach(&on.vblank_event);
        }
        let output = IdleOutput {
            on: on.clone(),
            listener,
        };
        self.outputs.borrow_mut().insert(on.id, output);
    }

    pub fn remove_output(&self, on: &OutputNode) {
        self.outputs.borrow_mut().remove(&on.id);
    }

    pub fn grace_period_alpha(&self, state: &State) -> Option<f32> {
        let start = self.grace_period_start.get()?;
        let period = self.grace_period.get().min(self.fade_period.get());
        if period == 0 {
            return Some(1.0);
        }
        let now = state.now_nsec();
        let alpha = now.saturating_sub(start) as f32 / period as f32;
        let alpha = alpha.clamp(0.0, 1.0);
        let alpha = 1.0 - (1.0 - alpha).powf(3.0);
        Some(alpha)
    }
}

impl Idle {
    async fn run(self: &Rc<Self>) {
        while !self.dead.get() {
            self.state.idle.change.triggered().await;
            self.handle_idle_changes();
        }
        log::error!("Due to the above error, monitors will no longer be (de)activated.");
    }

    fn kill(&self) {
        self.dead.set(true);
        self.state.idle.change.trigger();
    }

    fn handle_expired(self: &Rc<Self>, res: Result<(), OsError>) {
        if let Err(e) = res {
            log::error!("Could not wait for idle timer to expire: {}", ErrorFmt(e));
            self.kill();
            return;
        }
        let now = self.state.now_nsec();
        let grace_period = self.state.idle.grace_period.get();
        let timeout_delta = self.state.idle.timeout.get();
        let timeout = self.last_input.get().saturating_add(timeout_delta);
        let after_grace = timeout.saturating_add(grace_period);
        if now >= after_grace {
            self.set_in_grace_period(false);
            if timeout_delta != 0 && !self.is_inhibited.get() {
                if let Some(config) = self.state.config.get() {
                    config.idle();
                }
                self.set_idle(true);
                self.state.idle.is_idle.set(true);
            }
        } else if now >= timeout {
            if timeout_delta != 0 && !self.is_inhibited.get() {
                self.set_in_grace_period(true);
            }
            self.program_timer2(after_grace);
        } else {
            self.program_timer2(timeout);
        }
    }

    fn set_in_grace_period(&self, val: bool) {
        let gps = &self.state.idle.grace_period_start;
        let val_changed = gps.is_some() != val;
        if val_changed {
            gps.set(val.then(|| self.state.now_nsec()));
        }
        if val_changed || val {
            self.state.damage_full(RenderTL);
            self.state.damage_hardware_cursors(false);
        }
        if val {
            for output in self.state.idle.outputs.borrow().values() {
                output.listener.attach(&output.on.vblank_event);
            }
        }
    }

    fn handle_idle_changes(self: &Rc<Self>) {
        if self.state.idle.inhibitors_changed.replace(false) {
            let is_inhibited = self.state.idle.inhibitors.len() > 0;
            if self.is_inhibited.replace(is_inhibited) != is_inhibited && !is_inhibited {
                self.last_input.set(self.state.now_nsec());
                self.program_timer();
            }
        }
        if self.state.idle.timeout_changed.replace(false) {
            self.program_timer();
        }
        if self.state.idle.input.replace(false) {
            self.last_input.set(self.state.now_nsec());
            if self.state.idle.grace_period_start.is_some() {
                self.program_timer();
            }
            self.set_in_grace_period(false);
            if self.state.idle.is_idle.get() {
                self.set_idle(false);
                self.state.idle.is_idle.set(false);
                self.program_timer();
            }
        }
    }

    fn program_timer(self: &Rc<Self>) {
        let timeout = self
            .last_input
            .get()
            .saturating_add(self.state.idle.timeout.get());
        self.program_timer2(timeout);
    }

    fn program_timer2(self: &Rc<Self>, timeout: u64) {
        let res = self.state.ring.timeout_external(timeout, self.clone(), 0);
        match res {
            Ok(p) => self.timeout.set(Some(p)),
            Err(e) => {
                log::error!("Could not program idle timer: {}", ErrorFmt(e));
                self.kill();
            }
        }
    }

    fn set_idle(&self, idle: bool) {
        if let Err(e) = self.try_set_idle(idle) {
            log::error!("Could not change idle status of backend: {}", ErrorFmt(e));
        }
        if let Some(lock) = self.state.lock.lock.get() {
            lock.check_locked();
        }
    }

    fn try_set_idle(&self, idle: bool) -> Result<(), BackendConnectorTransactionError> {
        let mut tran = ConnectorTransaction::new(&self.state);
        for connector in self.state.connectors.lock().values() {
            let mut state = connector.state.borrow().clone();
            state.active = !idle;
            tran.add(&connector.connector, state)?;
        }
        tran.prepare()?.apply()?.commit();
        self.state.set_backend_idle(idle);
        if !idle {
            let seats: Vec<_> = self.state.globals.seats.lock().values().cloned().collect();
            for seat in seats {
                if seat.get_keyboard_node().node_is_display() {
                    seat.focus_prev();
                }
            }
        }
        Ok(())
    }
}

impl TimeoutCallback for Idle {
    fn completed(self: Rc<Self>, res: Result<(), OsError>, _data: u64) {
        self.handle_expired(res);
    }
}

struct StateIdleView;

impl VblankListener for TypeView<State, StateIdleView> {
    fn after_vblank(self: Rc<Self>, on: &Rc<OutputNode>) {
        on.damage();
        let idle = &self.idle;
        if (idle.grace_period_start.is_none() || idle.grace_period_alpha(&self) == Some(1.0))
            && let Some(output) = idle.outputs.borrow().get(&on.id)
        {
            output.listener.detach();
        }
    }
}
