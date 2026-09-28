use crate::control_center::ControlCenterInner;
use crate::control_center::grid;
use crate::control_center::row;
use crate::state::State;
use egui::CollapsingHeader;
use egui::DragValue;
use egui::Ui;
use egui::Widget;
use linearize::Linearize;
use linearize::LinearizeExt;
use std::rc::Rc;
use std::time::Duration;

pub struct IdlePane {
    state: Rc<State>,
}

impl ControlCenterInner {
    pub fn create_idle_pane(self: &Rc<Self>) -> IdlePane {
        IdlePane {
            state: self.state.clone(),
        }
    }
}

impl IdlePane {
    pub fn title(&self, res: &mut String) {
        res.push_str("Idle");
    }

    pub fn show(&mut self, ui: &mut Ui) {
        grid(ui, "sliders", |ui| {
            #[derive(Linearize, PartialEq)]
            enum Comp {
                Interval,
                Grace,
                Fade,
            }
            for comp in Comp::variants() {
                let label = match comp {
                    Comp::Interval => "Interval",
                    Comp::Grace => "Grace period",
                    Comp::Fade => "Fade period",
                };
                let idle = &self.state.idle;
                let field = match comp {
                    Comp::Interval => &idle.timeout,
                    Comp::Grace => &idle.grace_period,
                    Comp::Fade => &idle.fade_period,
                };
                row(ui, label, |ui| {
                    let nanos = field.get();
                    let secs = nanos / 1_000_000_000;
                    let mut minutes = secs / 60;
                    let mut seconds = secs % 60;
                    let mut milliseconds = nanos % 1_000_000_000 / 1_000_000;
                    let mut changed = false;
                    changed |= DragValue::new(&mut minutes).ui(ui).changed();
                    ui.label("minutes");
                    changed |= DragValue::new(&mut seconds).range(0..=59).ui(ui).changed();
                    ui.label("seconds");
                    if comp == Comp::Fade {
                        changed |= DragValue::new(&mut milliseconds)
                            .range(0..=999)
                            .ui(ui)
                            .changed();
                        ui.label("milliseconds");
                    }
                    if changed {
                        let duration = Duration::from_millis(
                            minutes
                                .saturating_mul(60)
                                .saturating_add(seconds)
                                .saturating_mul(1_000)
                                .saturating_add(milliseconds),
                        );
                        match comp {
                            Comp::Interval => idle.set_timeout(&self.state, duration),
                            Comp::Grace => idle.set_grace_period(&self.state, duration),
                            Comp::Fade => idle.set_fade_period(&self.state, duration),
                        }
                    }
                });
            }
        });
        let inhibitors = self.state.idle.inhibitors.lock();
        let mut is: Vec<_> = inhibitors.values().collect();
        is.sort_by_key(|is| is.inhibit_id);
        CollapsingHeader::new(format!("Inhibitors ({})", is.len()))
            .id_salt("Inhibitors")
            .show(ui, |ui| {
                for i in is {
                    ui.horizontal(|ui| {
                        ui.label(&i.client.pid_info.comm);
                    });
                }
            });
    }
}
