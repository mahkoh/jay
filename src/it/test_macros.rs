macro_rules! tassert {
    ($cond:expr) => {
        if !$cond {
            bail!(
                "Assert `{}` failed ({}:{})",
                stringify!($cond),
                file!(),
                line!()
            );
        }
    };
}

macro_rules! tassert_eq {
    ($left:expr, $right:expr $(,)?) => {{
        match ($left, $right) {
            (left, right) => {
                if left != right {
                    bail!(
                        "Assert `{} = {:?} = {:?} = {}` failed ({}:{})",
                        stringify!($left),
                        left,
                        right,
                        stringify!($right),
                        file!(),
                        line!()
                    );
                }
            }
        }
    }};
}

macro_rules! tresponse {
    ($res:expr, $ty:ident { $field:ident }) => {{
        match $res {
            jay_config::_private::ipc::Response::$ty { $field } => $field,
            res => bail!(
                "Unexpected response {:?} ({}:{})",
                res,
                file!(),
                line!()
            ),
        }
    }};
    ($res:expr, $ty:ident { $($field:ident),+ }) => {{
        match $res {
            jay_config::_private::ipc::Response::$ty { $($field,)+ } => ($($field,)+),
            res => bail!(
                "Unexpected response {:?} ({}:{})",
                res,
                file!(),
                line!()
            ),
        }
    }};
}

macro_rules! tassert_ne {
    ($left:expr, $right:expr) => {{
        match ($left, $right) {
            (left, right) => {
                if left == right {
                    bail!(
                        "Assert `{} = {:?} != {:?} = {}` failed ({}:{})",
                        stringify!($left),
                        left,
                        right,
                        stringify!($right),
                        file!(),
                        line!()
                    );
                }
            }
        }
    }};
}

macro_rules! cfg_reply {
    ($cfg:expr, $msg:expr, $ty:ident { $($field:ident),+ $(,)? }) => {{
        let jay_config::_private::ipc::Response::$ty { $($field,)+ } = $cfg.send_with_reply($msg)?
        else {
            bail!("Server did not send a {} response", stringify!($ty));
        };
        ($($field),+)
    }};
}
