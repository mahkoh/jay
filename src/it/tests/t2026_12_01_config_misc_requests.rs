use crate::it::test_config::ReadyInterest;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use jay_config::_private::KeymapBuildParamsV1;
use jay_config::_private::KeymapBuildParamsV1Kind;
use jay_config::_private::PollableId;
use jay_config::_private::ipc::ClientMessage;
use jay_config::input::Seat;
use jay_config::keyboard::Group;
use jay_config::keyboard::Keymap;
use jay_config::logging::LogLevel;
use jay_config::timer::Timer;
use std::rc::Rc;
use std::time::Duration;
use std::time::SystemTime;
use uapi::c;

testcase!();

const KEYMAP: &str = r#"
xkb_keymap {
    xkb_keycodes {
          <1> = 9;
    };
    xkb_types {
    };
    xkb_compatibility {
    };
    xkb_symbols {
        key <1> { [ F13 ] };
    };
};
"#;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = Seat(ds.seat.id().raw() as _);
    let cfg = &run.cfg;

    cfg.send_raw(&[0xff; 8])?;
    tassert!(!cfg.has_pending_response());

    let get_timer = |name| -> TestResult<Timer> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::GetTimer { name },
            GetTimer { timer }
        ))
    };
    let one_shot = get_timer("one-shot")?;
    tassert_eq!(get_timer("one-shot")?, one_shot);
    let periodic = get_timer("periodic")?;
    tassert_ne!(periodic, one_shot);
    let missing_timer = Timer(u64::MAX);

    cfg.send(ClientMessage::ProgramTimer {
        timer: one_shot,
        initial: Some(Duration::from_nanos(1)),
        periodic: None,
    })?;
    cfg.timer_expired.triggered().await;
    tassert_eq!(cfg.expired_timers.take(), vec![one_shot]);

    cfg.send(ClientMessage::ProgramTimer {
        timer: periodic,
        initial: Some(Duration::from_nanos(1)),
        periodic: Some(Duration::from_nanos(1)),
    })?;
    while cfg.expired_timers.len() < 3 {
        cfg.timer_expired.triggered().await;
    }
    tassert!(cfg.expired_timers.take().iter().all(|t| *t == periodic));
    cfg.send(ClientMessage::ProgramTimer {
        timer: periodic,
        initial: None,
        periodic: Some(Duration::ZERO),
    })?;
    cfg.send(ClientMessage::ProgramTimer {
        timer: periodic,
        initial: Some(Duration::ZERO),
        periodic: None,
    })?;
    cfg.send(ClientMessage::RemoveTimer { timer: periodic })?;
    tassert_ne!(get_timer("periodic")?, periodic);
    cfg.send(ClientMessage::RemoveTimer {
        timer: missing_timer,
    })?;
    cfg.send(ClientMessage::ProgramTimer {
        timer: missing_timer,
        initial: Some(Duration::from_nanos(1)),
        periodic: None,
    })?;
    cfg.send(ClientMessage::ProgramTimer {
        timer: one_shot,
        initial: Some(Duration::from_secs(1000)),
        periodic: Some(Duration::from_secs(1000)),
    })?;
    cfg.send(ClientMessage::RemoveTimer { timer: one_shot })?;
    run.sync().await;
    tassert_eq!(cfg.expired_timers.len(), 0);

    let add_pollable = |fd| -> TestResult<Result<PollableId, String>> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::AddPollable { fd },
            AddPollable { id }
        ))
    };
    tassert!(add_pollable(-1)?.is_err());
    let (read, write) = uapi::pipe2(c::O_CLOEXEC)?;
    let Ok(read_id) = add_pollable(read.raw())? else {
        bail!("Could not add the read end of the pipe");
    };
    let Ok(write_id) = add_pollable(write.raw())? else {
        bail!("Could not add the write end of the pipe");
    };
    tassert_ne!(read_id, write_id);
    cfg.send(ClientMessage::AddInterest {
        pollable: write_id,
        writable: true,
    })?;
    cfg.interest_ready.triggered().await;
    tassert_eq!(
        cfg.ready_interests.take(),
        vec![ReadyInterest {
            id: write_id,
            writable: true,
            res: Ok(()),
        }],
    );
    uapi::write(write.raw(), &[1u8])?;
    cfg.send(ClientMessage::AddInterest {
        pollable: read_id,
        writable: false,
    })?;
    cfg.interest_ready.triggered().await;
    tassert_eq!(
        cfg.ready_interests.take(),
        vec![ReadyInterest {
            id: read_id,
            writable: false,
            res: Ok(()),
        }],
    );
    cfg.send(ClientMessage::RemovePollable { id: read_id })?;
    cfg.send(ClientMessage::RemovePollable { id: write_id })?;
    cfg.send(ClientMessage::AddInterest {
        pollable: read_id,
        writable: false,
    })?;
    run.sync().await;
    tassert_eq!(cfg.ready_interests.len(), 0);

    let parse_keymap_2 = |v1| -> TestResult<Keymap> {
        Ok(cfg_reply!(
            cfg,
            ClientMessage::ParseKeymap2 { v1 },
            ParseKeymap2 { keymap }
        ))
    };
    let map = parse_keymap_2(KeymapBuildParamsV1 {
        kind: Some(KeymapBuildParamsV1Kind::Map(KEYMAP)),
        shortcuts_group: Some(0),
    })?;
    tassert!(!map.is_invalid());
    let invalid = parse_keymap_2(KeymapBuildParamsV1 {
        kind: Some(KeymapBuildParamsV1Kind::Map("xkb_keymap {")),
        shortcuts_group: None,
    })?;
    tassert!(invalid.is_invalid());
    let names = parse_keymap_2(KeymapBuildParamsV1 {
        kind: Some(KeymapBuildParamsV1Kind::Names {
            rules: None,
            model: None,
            groups: Some(vec![Group {
                layout: "us",
                variant: "",
            }]),
            options: Some(vec![]),
        }),
        shortcuts_group: None,
    })?;
    tassert!(!names.is_invalid());
    let names2 = parse_keymap_2(KeymapBuildParamsV1 {
        kind: Some(KeymapBuildParamsV1Kind::Names {
            rules: None,
            model: None,
            groups: None,
            options: None,
        }),
        shortcuts_group: None,
    })?;
    tassert!(!names2.is_invalid());
    cfg.send(ClientMessage::ParseKeymap2 {
        v1: KeymapBuildParamsV1 {
            kind: None,
            shortcuts_group: None,
        },
    })?;
    tassert!(!cfg.has_pending_response());
    let from_names = cfg_reply!(
        cfg,
        ClientMessage::KeymapFromNames {
            rules: None,
            model: None,
            groups: Some(vec![Group {
                layout: "us",
                variant: "",
            }]),
            options: None,
        },
        KeymapFromNames { keymap }
    );
    tassert!(!from_names.is_invalid());

    cfg.set_keymap(ds.seat.id(), map)?;
    cfg.send(ClientMessage::DestroyKeymap { keymap: map })?;
    cfg.send(ClientMessage::SeatSetKeymap { seat, keymap: map })?;
    cfg.set_keymap(ds.seat.id(), names)?;
    cfg.set_keymap(ds.seat.id(), Keymap::INVALID)?;
    run.sync().await;

    for level in [
        LogLevel::Error,
        LogLevel::Warn,
        LogLevel::Info,
        LogLevel::Debug,
        LogLevel::Trace,
    ] {
        cfg.send(ClientMessage::Log {
            level,
            msg: "config message",
            file: Some("config.rs"),
            line: Some(1),
        })?;
    }
    cfg.send(ClientMessage::Log {
        level: LogLevel::Info,
        msg: "config message",
        file: Some("config.rs"),
        line: None,
    })?;
    cfg.send(ClientMessage::Log {
        level: LogLevel::Info,
        msg: "config message",
        file: None,
        line: None,
    })?;
    cfg.send(ClientMessage::SetLogLevel {
        level: LogLevel::Trace,
    })?;
    let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1);
    cfg.send(ClientMessage::CleanLogsOlderThan { time })?;
    tassert_eq!(run.state.clean_logs_older_than.get(), Some(time));
    cfg.send(ClientMessage::SwitchTo { vtnr: 1 })?;
    tassert!(!cfg.has_pending_response());

    Ok(())
}
