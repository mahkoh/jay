use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_dfs::dfs_read;
use crate::it::testrun::TestRun;
use crate::tree::FlattenContainer;
use crate::tree::NodeId;
use crate::tree::TileState;
use crate::tree::WorkspaceDisplayOrder;
use crate::utils::fuse::fuse_inode::FuseInodeWithKey;
use crate::utils::static_text::StaticText;
use jay_config::_private::WindowCriterionIpc;
use jay_config::_private::WindowCriterionStringField;
use jay_config::JcFlattenContainer;
use jay_config::window::JcTileState;
use jay_config::workspace::WorkspaceDisplayOrder as ConfigWorkspaceDisplayOrder;
use std::rc::Rc;

testcase!();

struct DisplayOrderCase {
    config: ConfigWorkspaceDisplayOrder,
    order: WorkspaceDisplayOrder,
    text: &'static str,
}

struct FlattenCase {
    config: JcFlattenContainer,
    mode: FlattenContainer,
    text: &'static str,
}

struct TileStateCase {
    config: JcTileState,
    state: TileState,
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;
    let root = FuseInodeWithKey {
        inode: run.state.debugfs(),
        key: 0,
    };

    let orders = [
        DisplayOrderCase {
            config: ConfigWorkspaceDisplayOrder::Sorted,
            order: WorkspaceDisplayOrder::Sorted,
            text: "Sorted",
        },
        DisplayOrderCase {
            config: ConfigWorkspaceDisplayOrder::Manual,
            order: WorkspaceDisplayOrder::Manual,
            text: "Manual",
        },
    ];
    for case in orders {
        run.cfg.set_workspace_display_order(case.config)?;
        run.sync().await;
        tassert_eq!(run.state.workspace_display_order.get(), case.order);
        tassert_eq!(case.order.text(), case.text);
        tassert_eq!(
            dfs_read(&root, &["workspace_display_order"])?,
            format!("{}\n", case.text),
        );
        let back: ConfigWorkspaceDisplayOrder = case.order.into();
        tassert_eq!(back, case.config);
    }

    let modes = [
        FlattenCase {
            config: JcFlattenContainer::OnRemove,
            mode: FlattenContainer::OnRemove,
            text: "On Remove",
        },
        FlattenCase {
            config: JcFlattenContainer::Never,
            mode: FlattenContainer::Never,
            text: "Never",
        },
    ];
    for case in modes {
        run.cfg.set_flatten_container(case.config)?;
        run.sync().await;
        tassert_eq!(run.state.flatten_container.get(), case.mode);
        tassert_eq!(case.mode.text(), case.text);
    }

    let id: NodeId = run.state.node_ids.next();
    tassert_eq!(run.state.node_ids.last(), id.raw());
    tassert_eq!(id.to_string(), id.raw().to_string());
    tassert_eq!(dfs_read(&root, &["node_ids"])?, format!("{id}\n"));

    let title_matcher = |title: &str| {
        run.cfg.create_window_matcher(WindowCriterionIpc::String {
            string: title.to_string(),
            field: WindowCriterionStringField::Title,
            regex: false,
        })
    };
    let floating = title_matcher("floating")?;
    let tiled = title_matcher("tiled")?;
    run.cfg
        .set_window_matcher_initial_tile_state(floating, JcTileState::Floating)?;
    run.cfg
        .set_window_matcher_initial_tile_state(tiled, JcTileState::Tiled)?;

    let client = run.create_client()?;
    let parent = client.create_window().await?;
    parent.map2().await?;
    tassert!(parent.tl.container_parent().is_ok());

    let win1 = client.create_window_no_commit().await?;
    win1.tl.core.set_title("floating");
    win1.surface.commit();
    client.sync().await;
    win1.map2().await?;
    tassert!(win1.tl.float_parent().is_ok());

    let win2 = client.create_window_no_commit().await?;
    win2.tl.core.set_title("tiled");
    win2.tl.core.set_parent(&parent);
    win2.surface.commit();
    client.sync().await;
    win2.map2().await?;
    tassert!(win2.tl.container_parent().is_ok());

    let win3 = client.create_window_no_commit().await?;
    win3.tl.core.set_parent(&parent);
    win3.surface.commit();
    client.sync().await;
    win3.map2().await?;
    tassert!(win3.tl.float_parent().is_ok());

    let tile_states = [
        TileStateCase {
            config: JcTileState::Tiled,
            state: TileState::Tiled,
        },
        TileStateCase {
            config: JcTileState::Floating,
            state: TileState::Floating,
        },
    ];
    for case in tile_states {
        tassert_eq!(TileState::from(case.config), case.state);
        let back: JcTileState = case.state.into();
        tassert_eq!(back, case.config);
    }

    Ok(())
}
