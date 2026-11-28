use crate::cli::GlobalArgs;
use crate::cli::IdleArgs;
use crate::cli::duration::parse_duration;
use crate::cli::json::JsonIdle;
use crate::cli::json::JsonIdleInhibitor;
use crate::cli::json::jsonl;
use crate::tools::tool_client::Handle;
use crate::tools::tool_client::ToolClient;
use crate::tools::tool_client::with_tool_client;
use crate::utils::stack::Stack;
use crate::wire::JayIdleId;
use crate::wire::WlSurfaceId;
use crate::wire::jay_compositor;
use crate::wire::jay_idle;
use az::saturating_cast;
use clap::Args;
use clap::Subcommand;
use std::cell::Cell;
use std::fmt;
use std::rc::Rc;
use std::time::Duration;

#[derive(Subcommand, Debug, Default)]
pub enum IdleCmd {
    /// Print the idle status.
    #[default]
    Status,
    /// Set the idle interval.
    Set(IdleSetArgs),
    /// Set the idle grace period.
    SetGracePeriod(IdleSetGracePeriodArgs),
    /// Set the idle fade period.
    SetFadePeriod(IdleSetFadePeriodArgs),
}

#[derive(Args, Debug)]
pub struct IdleSetArgs {
    /// The interval of inactivity after which to disable the screens.
    ///
    /// This can be either a number in minutes and seconds or the keyword `disabled` to
    /// disable the screensaver.
    ///
    /// Minutes and seconds can be specified in any of the following formats:
    ///
    /// * 1m
    /// * 1m5s
    /// * 1m 5s
    /// * 1min 5sec
    /// * 1 minute 5 seconds
    #[clap(verbatim_doc_comment, required = true)]
    interval: Vec<String>,
}

#[derive(Args, Debug)]
pub struct IdleSetGracePeriodArgs {
    /// The grace period after the idle timeout expires.
    ///
    /// During this period, after the idle timeout expires, the screen only goes black
    /// but is not yet disabled or locked.
    ///
    /// This uses the same formatting options as the idle timeout itself.
    #[clap(verbatim_doc_comment, required = true)]
    period: Vec<String>,
}

#[derive(Args, Debug)]
pub struct IdleSetFadePeriodArgs {
    /// The period during which the screen fades to black.
    ///
    /// This is a subset of the grace period.
    ///
    /// This uses the same formatting options as the idle timeout itself.
    #[clap(verbatim_doc_comment, required = true)]
    period: Vec<String>,
}

pub fn main(global: GlobalArgs, args: IdleArgs) {
    with_tool_client(async move |tc| {
        let idle = Idle { tc: tc.clone() };
        idle.run(&global, args).await;
    });
}

struct Idle {
    tc: Rc<ToolClient>,
}

impl Idle {
    async fn run(self, global: &GlobalArgs, args: IdleArgs) {
        let tc = &self.tc;
        let comp = tc.jay_compositor().await;
        let idle = tc.id();
        tc.send(jay_compositor::GetIdle {
            self_id: comp,
            id: idle,
        });
        match args.command.unwrap_or_default() {
            IdleCmd::Status => self.status(global, idle).await,
            IdleCmd::Set(args) => self.set(idle, args).await,
            IdleCmd::SetGracePeriod(args) => self.set_grace_period(idle, args).await,
            IdleCmd::SetFadePeriod(args) => self.set_fade_period(idle, args).await,
        }
    }

    async fn status(self, global: &GlobalArgs, idle: JayIdleId) {
        let tc = &self.tc;
        tc.send(jay_idle::GetStatus { self_id: idle });
        let timeout = Rc::new(Cell::new(0u64));
        jay_idle::Interval::handle(tc, idle, timeout.clone(), |iv, msg| {
            iv.set(msg.interval);
        });
        let grace = Rc::new(Cell::new(0u64));
        jay_idle::GracePeriod::handle(tc, idle, grace.clone(), |iv, msg| {
            iv.set(msg.period);
        });
        let fade = Rc::new(Cell::new(0u64));
        jay_idle::FadePeriod::handle(tc, idle, fade.clone(), |iv, msg| {
            iv.set(msg.period);
        });
        struct Inhibitor {
            surface: WlSurfaceId,
            client_id: u64,
            pid: u64,
            comm: String,
        }
        let inhibitors = Rc::new(Stack::default());
        jay_idle::Inhibitor::handle(tc, idle, inhibitors.clone(), |iv, msg| {
            iv.push(Inhibitor {
                surface: msg.surface,
                client_id: msg.client_id,
                pid: msg.pid,
                comm: msg.comm.to_string(),
            });
        });
        tc.round_trip().await;
        let mut inhibitors = inhibitors.take();
        inhibitors.sort_by_key(|i| (i.pid, i.surface));
        if global.json {
            let mut json = JsonIdle {
                idle_sec: timeout.get(),
                grace_sec: grace.get(),
                fade_nsec: fade.get(),
                inhibitors: vec![],
            };
            for inhibitor in &inhibitors {
                json.inhibitors.push(JsonIdleInhibitor {
                    surface: inhibitor.surface.raw(),
                    client_id: inhibitor.client_id,
                    pid: inhibitor.pid,
                    comm: &inhibitor.comm,
                });
            }
            jsonl(&json);
        } else {
            let interval = |iv: Duration| {
                fmt::from_fn(move |f| {
                    if iv.is_zero() {
                        write!(f, " disabled")?;
                    } else {
                        let secs = iv.as_secs();
                        let minutes = secs / 60;
                        let seconds = secs % 60;
                        let millis = iv.subsec_millis();
                        if minutes > 0 {
                            write!(f, " {minutes} minute")?;
                            if minutes > 1 {
                                write!(f, "s")?;
                            }
                        }
                        if seconds > 0 {
                            write!(f, " {seconds} second")?;
                            if seconds > 1 {
                                write!(f, "s")?;
                            }
                        }
                        if millis > 0 {
                            write!(f, " {millis} millisecond")?;
                            if millis > 1 {
                                write!(f, "s")?;
                            }
                        }
                    }
                    Ok(())
                })
            };
            println!("Interval:{}", interval(Duration::from_secs(timeout.get())));
            println!(
                "Grace period:{}",
                interval(Duration::from_secs(grace.get()))
            );
            println!("Fade period:{}", interval(Duration::from_nanos(fade.get())));
            if inhibitors.len() > 0 {
                println!("Inhibitors:");
                for inhibitor in inhibitors {
                    println!(
                        "  {}, surface {}, pid {}",
                        inhibitor.comm, inhibitor.surface, inhibitor.pid
                    );
                }
            }
        }
    }

    async fn set(self, idle: JayIdleId, args: IdleSetArgs) {
        let tc = &self.tc;
        tc.send(jay_idle::SetInterval {
            self_id: idle,
            interval: parse_idle_time(&args.interval).as_secs(),
        });
        tc.round_trip().await;
    }

    async fn set_grace_period(self, idle: JayIdleId, args: IdleSetGracePeriodArgs) {
        let tc = &self.tc;
        tc.send(jay_idle::SetGracePeriod {
            self_id: idle,
            period: parse_idle_time(&args.period).as_secs(),
        });
        tc.round_trip().await;
    }

    async fn set_fade_period(self, idle: JayIdleId, args: IdleSetFadePeriodArgs) {
        let tc = &self.tc;
        tc.send(jay_idle::SetFadePeriod {
            self_id: idle,
            period: saturating_cast(parse_idle_time(&args.period).as_nanos()),
        });
        tc.round_trip().await;
    }
}

fn parse_idle_time(time: &[String]) -> Duration {
    if time.len() == 1 && time[0] == "disabled" {
        Duration::ZERO
    } else {
        parse_duration(time)
    }
}
