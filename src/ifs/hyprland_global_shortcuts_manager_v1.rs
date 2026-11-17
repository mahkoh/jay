use crate::client::Client;
use crate::globals::Global;
use crate::globals::GlobalName;
use crate::ifs::hyprland_global_shortcut_v1::HyprlandGlobalShortcutV1;
use crate::leaks::Tracker;
use crate::object::Version;
use crate::utils::bhash::BHashMap;
use crate::wire::HyprlandGlobalShortcutV1Id;
use crate::wire::HyprlandGlobalShortcutsManagerV1Id;
use crate::wire::hyprland_global_shortcuts_manager_v1::*;
use hashbrown::Equivalent;
use jay_proc::Global;
use jay_proc::Object;
use std::cell::Cell;
use std::cell::RefCell;
use std::mem;
use std::ptr;
use std::rc::Rc;
use thiserror::Error;

#[derive(Hash)]
struct ShortcutKeyRef<'a>(&'a str, &'a str);

impl Equivalent<(String, String)> for ShortcutKeyRef<'_> {
    fn equivalent(&self, key: &(String, String)) -> bool {
        self.0 == key.0 && self.1 == key.1
    }
}

pub struct RegisteredGlobalShortcutInfo {
    pub app_id: String,
    pub shortcut_id: String,
    pub description: String,
    pub preferred_trigger: String,
    pub trigger_hint: String,
}

pub struct GlobalShortcutHintInfo {
    pub app_id: String,
    pub shortcut_id: String,
    pub trigger: String,
}

/// Registry of global shortcuts registered by applications.
///
/// The compositor never matches key presses against global shortcuts. Shortcuts are
/// activated exclusively by the configuration via [`Self::trigger`]. The configuration
/// can additionally attach human-readable trigger hints that are displayed by the
/// `jay global-shortcuts` CLI.
#[derive(Default)]
pub struct GlobalShortcutsRegistry {
    shortcuts: RefCell<BHashMap<(String, String), Rc<HyprlandGlobalShortcutV1>>>,
    hints: RefCell<BHashMap<(String, String), String>>,
}

impl GlobalShortcutsRegistry {
    /// Sends a pressed or released event to the shortcut registered under
    /// `(app_id, shortcut_id)`.
    ///
    /// Events that would not change the pressed state of the shortcut are ignored. That
    /// is, pressing an already pressed shortcut or releasing a shortcut that is not
    /// pressed is a no-op. Returns whether an event was sent.
    pub fn trigger(&self, app_id: &str, shortcut_id: &str, pressed: bool, time_usec: u64) -> bool {
        let shortcut = self
            .shortcuts
            .borrow()
            .get(&ShortcutKeyRef(app_id, shortcut_id))
            .cloned();
        let Some(shortcut) = shortcut else {
            log::debug!("Global shortcut `{app_id}:{shortcut_id}` is not registered");
            return false;
        };
        if shortcut.pressed.replace(pressed) == pressed {
            return false;
        }
        if pressed {
            shortcut.send_pressed(time_usec);
        } else {
            shortcut.send_released(time_usec);
        }
        true
    }

    /// Releases all currently pressed shortcuts.
    pub fn release_all(&self, time_usec: u64) {
        let shortcuts: Vec<_> = self
            .shortcuts
            .borrow()
            .values()
            .filter(|sc| sc.pressed.get())
            .cloned()
            .collect();
        for shortcut in shortcuts {
            shortcut.pressed.set(false);
            shortcut.send_released(time_usec);
        }
    }

    /// Sets the trigger hint of a shortcut. An empty hint removes the hint.
    pub fn set_hint(&self, app_id: &str, shortcut_id: &str, trigger_description: &str) {
        let hints = &mut *self.hints.borrow_mut();
        if trigger_description.is_empty() {
            hints.remove(&ShortcutKeyRef(app_id, shortcut_id));
        } else {
            hints.insert(
                (app_id.to_string(), shortcut_id.to_string()),
                trigger_description.to_string(),
            );
        }
    }

    pub fn clear_hints(&self) {
        self.hints.borrow_mut().clear();
    }

    /// Called when the configuration is unloaded.
    pub fn config_unloaded(&self, time_usec: u64) {
        self.release_all(time_usec);
        self.clear_hints();
    }

    pub fn clear(&self) {
        let shortcuts = mem::take(&mut *self.shortcuts.borrow_mut());
        let hints = mem::take(&mut *self.hints.borrow_mut());
        drop(shortcuts);
        drop(hints);
    }

    pub fn snapshot(
        &self,
    ) -> (
        Vec<RegisteredGlobalShortcutInfo>,
        Vec<GlobalShortcutHintInfo>,
    ) {
        let shortcuts = self.shortcuts.borrow();
        let hints = self.hints.borrow();
        let mut registered: Vec<_> = shortcuts
            .values()
            .map(|sc| {
                let trigger_hint = hints
                    .get(&ShortcutKeyRef(&sc.app_id, &sc.shortcut_id))
                    .cloned()
                    .unwrap_or_default();
                RegisteredGlobalShortcutInfo {
                    app_id: sc.app_id.clone(),
                    shortcut_id: sc.shortcut_id.clone(),
                    description: sc.description.clone(),
                    preferred_trigger: sc.preferred_trigger_description.clone(),
                    trigger_hint,
                }
            })
            .collect();
        registered.sort_by(|a, b| (&a.app_id, &a.shortcut_id).cmp(&(&b.app_id, &b.shortcut_id)));
        let mut hints: Vec<_> = hints
            .iter()
            .map(|((app_id, shortcut_id), trigger)| GlobalShortcutHintInfo {
                app_id: app_id.clone(),
                shortcut_id: shortcut_id.clone(),
                trigger: trigger.clone(),
            })
            .collect();
        hints.sort_by(|a, b| (&a.app_id, &a.shortcut_id).cmp(&(&b.app_id, &b.shortcut_id)));
        (registered, hints)
    }

    #[expect(clippy::too_many_arguments)]
    pub fn register_shortcut(
        &self,
        client: &Rc<Client>,
        version: Version,
        id: HyprlandGlobalShortcutV1Id,
        shortcut_id: &str,
        app_id: &str,
        description: &str,
        trigger_description: &str,
    ) -> Result<(), HyprlandGlobalShortcutsManagerV1Error> {
        {
            let shortcuts = self.shortcuts.borrow();
            if shortcuts.contains_key(&ShortcutKeyRef(app_id, shortcut_id)) {
                return Err(HyprlandGlobalShortcutsManagerV1Error::AlreadyTaken);
            }
        }
        let shortcut = Rc::new(HyprlandGlobalShortcutV1 {
            id,
            client: client.clone(),
            tracker: Default::default(),
            version,
            app_id: app_id.to_string(),
            shortcut_id: shortcut_id.to_string(),
            description: description.to_string(),
            preferred_trigger_description: trigger_description.to_string(),
            pressed: Cell::new(false),
        });
        track!(client, shortcut);
        client.add_client_obj(&shortcut);
        self.shortcuts
            .borrow_mut()
            .insert((app_id.to_string(), shortcut_id.to_string()), shortcut);
        Ok(())
    }

    pub fn remove_shortcut(&self, shortcut: &HyprlandGlobalShortcutV1) {
        let removed = {
            let mut shortcuts = self.shortcuts.borrow_mut();
            let key = ShortcutKeyRef(&shortcut.app_id, &shortcut.shortcut_id);
            if shortcuts
                .get(&key)
                .is_some_and(|existing| ptr::eq(Rc::as_ptr(existing), shortcut))
            {
                shortcuts.remove(&key)
            } else {
                None
            }
        };
        drop(removed);
    }
}

#[derive(Global)]
pub struct HyprlandGlobalShortcutsManagerV1Global {
    name: GlobalName,
}

impl HyprlandGlobalShortcutsManagerV1Global {
    pub fn new(name: GlobalName) -> Self {
        Self { name }
    }

    fn bind_(
        self: Rc<Self>,
        id: HyprlandGlobalShortcutsManagerV1Id,
        client: &Rc<Client>,
        version: Version,
    ) -> Result<(), !> {
        let obj = Rc::new(HyprlandGlobalShortcutsManagerV1 {
            id,
            client: client.clone(),
            tracker: Default::default(),
            version,
        });
        track!(client, obj);
        client.add_client_obj(&obj);
        Ok(())
    }
}

impl Global for HyprlandGlobalShortcutsManagerV1Global {
    fn version(&self) -> u32 {
        1
    }
}

#[derive(Object)]
pub struct HyprlandGlobalShortcutsManagerV1 {
    id: HyprlandGlobalShortcutsManagerV1Id,
    client: Rc<Client>,
    tracker: Tracker<Self>,
    version: Version,
}

impl HyprlandGlobalShortcutsManagerV1RequestHandler for HyprlandGlobalShortcutsManagerV1 {
    type Error = HyprlandGlobalShortcutsManagerV1Error;

    fn register_shortcut(
        &self,
        req: RegisterShortcut<'_>,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.client.state.global_shortcuts.register_shortcut(
            &self.client,
            self.version,
            req.shortcut,
            req.id,
            req.app_id,
            req.description,
            req.trigger_description,
        )
    }

    fn destroy(&self, _req: Destroy, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.client.remove_obj(self);
        Ok(())
    }
}

#[derive(Debug, Error)]
pub enum HyprlandGlobalShortcutsManagerV1Error {
    #[error("The global shortcut is already registered")]
    AlreadyTaken,
}
