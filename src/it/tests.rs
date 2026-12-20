use crate::compositor::TestBackendConfig;
use crate::it::test_error::TestError;
use crate::it::testrun::TestRun;
use std::future::Future;
use std::rc::Rc;

macro_rules! testcase {
    () => {
        testcase!(Default::default());
    };
    ($config:expr) => {
        pub struct Test;

        impl crate::it::tests::TestCase for Test {
            fn name(&self) -> &'static str {
                module_path!().strip_prefix("jay::it::tests::").unwrap()
            }

            fn dir(&self) -> &'static str {
                file!().strip_suffix(".rs").unwrap()
            }

            fn run(
                &self,
                testrun: std::rc::Rc<crate::it::testrun::TestRun>,
            ) -> Box<dyn std::future::Future<Output = crate::it::test_error::TestResult>> {
                Box::new(test(testrun))
            }

            fn config(&self) -> crate::compositor::TestBackendConfig {
                $config
            }
        }

        #[test]
        fn single() {
            crate::it::run_tests_(vec![&Test])
        }
    };
}

mod t2022_05_01_shm_formats;
mod t2022_05_01_window;
mod t2022_05_02_multi_window;
mod t2022_05_02_quit;
mod t2022_05_03_create_seat;
mod t2022_05_03_region;
mod t2022_05_03_subsurface;
mod t2022_05_04_fullscreen_focus;
mod t2022_05_04_map_focus;
mod t2022_05_04_set_keymap;
mod t2022_05_04_tab_focus;
mod t2022_05_05_subsurface_focus;
mod t2022_05_06_graphics_initialized;
mod t2022_05_07_container_scroll_focus;
mod t2022_05_07_scroll_partial;
mod t2022_05_07_scroll_ws;
mod t2022_05_17_click_to_active_ws;
mod t2022_05_17_remove_unused_ws;
mod t2024_03_18_alpha_modifier;
mod t2024_04_02_content_type;
mod t2024_04_02_cursor_shape;
mod t2024_04_02_dnd_focus_change;
mod t2024_04_02_double_click_float;
mod t2024_04_02_foreign_toplevel_list;
mod t2024_04_02_input_region;
mod t2024_04_02_natural_scrolling;
mod t2024_04_02_output_transform;
mod t2024_04_02_preferred_buffer_scale;
mod t2024_04_02_surface_offset;
mod t2024_04_02_syncobj;
mod t2024_04_02_top_level_restacking;
mod t2024_04_02_toplevel_suspended;
mod t2024_04_02_xdg_activation;
mod t2024_04_03_data_control;
mod t2024_04_03_float_size_memoization;
mod t2024_04_03_idle;
mod t2024_04_03_scanout_feedback;
mod t2024_04_03_toplevel_drag;
mod t2024_04_03_workspace_restoration;
mod t2024_04_04_subsurface_parent_state;
mod t2024_04_12_virtual_keyboard;
mod t2024_04_14_input_method;
mod t2024_04_18_toplevel_select;
mod t2024_04_24_destroy_registry;
mod t2024_12_26_stacked_focus;
mod t2025_08_31_buffer_release;
mod t2025_08_31_surface_damage;
mod t2025_09_03_fifo;
mod t2025_09_03_frame_callback;
mod t2025_09_03_pointer_warp;
mod t2025_09_03_surface_damage_backend;
mod t2025_12_01_bar;
mod t2025_12_29_theme;
mod t2026_03_13_subsurface_already_attached;
mod t2026_04_11_sm_background_ws;
mod t2026_04_11_sm_basic;
mod t2026_04_11_sm_floating;
mod t2026_04_11_sm_fullscreen;
mod t2026_04_11_sm_parent;
mod t2026_04_29_overlay;
mod t2026_09_11_container_children;
mod t2026_09_11_container_mono;
mod t2026_09_11_container_move_child;
mod t2026_09_11_container_split;
mod t2026_09_11_container_title_offsets;
mod t2026_09_11_float_geometry;
mod t2026_09_11_float_pin;
mod t2026_09_11_float_title_offsets;
mod t2026_09_11_icon_title_offsets;
mod t2026_09_12_container_title_offsets_no_icons;
mod t2026_09_12_icon_position;
mod t2026_09_12_icon_surface_buffer;
mod t2026_09_12_window_icons_disabled;
mod t2026_09_13_container_icon_position;
mod t2026_09_13_container_icon_recreate;
mod t2026_09_13_container_icon_visible;
mod t2026_09_13_container_icon_workspace;
mod t2026_09_13_xdg_toplevel_icon_bridge;
mod t2026_09_16_container_theme;
mod t2026_09_16_float_theme_replace_child;
mod t2026_09_16_window_theme_float;
mod t2026_09_16_window_theme_screenshot;
mod t2026_09_16_window_theme_tiled;
mod t2026_09_19_mono_style;
mod t2026_10_14_tabbed_move_child;
mod t2026_10_30_default_mono_style;
mod t2026_10_30_mono_move_out;
mod t2026_10_30_mono_style_config;
mod t2026_11_09_subsurface_destroy_queued_placement;
mod t2026_11_09_subsurface_desync_queued_parent;
mod t2026_11_15_keypad_shortcuts;
mod t2026_11_17_global_shortcut_trigger;
mod t2026_11_27_container_border_offsets;
mod t2026_12_01_color_manager;
mod t2026_12_01_color_representation;
mod t2026_12_01_commit_timing;
mod t2026_12_01_config_connector;
mod t2026_12_01_config_dispatch;
mod t2026_12_01_config_drm_device;
mod t2026_12_01_config_globals;
mod t2026_12_01_config_input_device;
mod t2026_12_01_config_matchers;
mod t2026_12_01_config_misc_requests;
mod t2026_12_01_config_seat;
mod t2026_12_01_config_seat_requests;
mod t2026_12_01_config_show_workspace;
mod t2026_12_01_config_theme_requests;
mod t2026_12_01_config_window;
mod t2026_12_01_config_window_requests;
mod t2026_12_01_config_workspace;
mod t2026_12_01_container_api;
mod t2026_12_01_container_attention;
mod t2026_12_01_container_destroy_with_children;
mod t2026_12_01_container_detached;
mod t2026_12_01_container_focus;
mod t2026_12_01_container_full_borders;
mod t2026_12_01_container_fullscreen;
mod t2026_12_01_container_hidden_mono;
mod t2026_12_01_container_icon_resize_destroy;
mod t2026_12_01_container_make_visible;
mod t2026_12_01_container_misc;
mod t2026_12_01_container_mouse;
mod t2026_12_01_container_move_focus;
mod t2026_12_01_container_move_output;
mod t2026_12_01_container_nested_move;
mod t2026_12_01_container_remove_child;
mod t2026_12_01_container_resize_child;
mod t2026_12_01_container_split_remainder;
mod t2026_12_01_container_tablet_tool;
mod t2026_12_01_container_title_drag;
mod t2026_12_01_container_title_scroll;
mod t2026_12_01_container_zero_width_border;
mod t2026_12_01_damage_tracking;
mod t2026_12_01_display_debugfs;
mod t2026_12_01_display_drag;
mod t2026_12_01_display_visibility;
mod t2026_12_01_drm_lease;
mod t2026_12_01_ei_acceptor;
mod t2026_12_01_ei_disconnect;
mod t2026_12_01_ei_handshake;
mod t2026_12_01_ei_receiver;
mod t2026_12_01_ei_seat_lifecycle;
mod t2026_12_01_ei_sender;
mod t2026_12_01_ext_data_control;
mod t2026_12_01_ext_idle_notifier;
mod t2026_12_01_ext_workspace_manager;
mod t2026_12_01_float_attention;
mod t2026_12_01_float_drag_workspace;
mod t2026_12_01_float_ensure_on_output_above;
mod t2026_12_01_float_focus_layers;
mod t2026_12_01_float_fullscreen;
mod t2026_12_01_float_icon;
mod t2026_12_01_float_outputs;
mod t2026_12_01_float_pointer_ops;
mod t2026_12_01_float_tablet;
mod t2026_12_01_float_tile_drag;
mod t2026_12_01_float_title_icons;
mod t2026_12_01_float_titles;
mod t2026_12_01_fractional_scale;
mod t2026_12_01_gamma_control;
mod t2026_12_01_idle_inhibit;
mod t2026_12_01_image_capture_color_manager;
mod t2026_12_01_image_copy;
mod t2026_12_01_jay_compositor;
mod t2026_12_01_jay_compositor_errors;
mod t2026_12_01_jay_compositor_no_seat;
mod t2026_12_01_jay_compositor_quit;
mod t2026_12_01_jay_compositor_select;
mod t2026_12_01_jay_compositor_trace;
mod t2026_12_01_jay_compositor_unlock;
mod t2026_12_01_jay_input_device;
mod t2026_12_01_jay_input_keymap;
mod t2026_12_01_jay_input_seat;
mod t2026_12_01_jay_input_version;
mod t2026_12_01_jay_randr_devices;
mod t2026_12_01_jay_randr_get;
mod t2026_12_01_jay_randr_outputs;
mod t2026_12_01_jay_randr_protocol_errors;
mod t2026_12_01_jay_screencast_config;
mod t2026_12_01_jay_screencast_output;
mod t2026_12_01_jay_screencast_toplevel;
mod t2026_12_01_jay_screencast_v6;
mod t2026_12_01_layer_shell;
mod t2026_12_01_nodes_stack;
mod t2026_12_01_output_bar_button;
mod t2026_12_01_output_find_tree;
mod t2026_12_01_output_keyboard_navigation;
mod t2026_12_01_output_layers;
mod t2026_12_01_output_lock;
mod t2026_12_01_output_node_base;
mod t2026_12_01_output_overlay;
mod t2026_12_01_output_presentation_type;
mod t2026_12_01_output_properties;
mod t2026_12_01_output_render_data;
mod t2026_12_01_output_screencast;
mod t2026_12_01_output_screencopy;
mod t2026_12_01_output_scroll;
mod t2026_12_01_output_second_output;
mod t2026_12_01_output_session_lock;
mod t2026_12_01_output_tablet;
mod t2026_12_01_output_tile_drag_destination;
mod t2026_12_01_output_tray;
mod t2026_12_01_output_workspace_drag;
mod t2026_12_01_output_workspaces;
mod t2026_12_01_placeholder_close;
mod t2026_12_01_placeholder_hidden_workspace;
mod t2026_12_01_placeholder_move_workspace;
mod t2026_12_01_placeholder_textures;
mod t2026_12_01_placeholder_tile_drag;
mod t2026_12_01_placeholder_visible;
mod t2026_12_01_pointer_constraint;
mod t2026_12_01_pointer_gestures;
mod t2026_12_01_popup_ext;
mod t2026_12_01_presentation;
mod t2026_12_01_primary_selection;
mod t2026_12_01_relative_pointer;
mod t2026_12_01_screencast_target_cleared;
mod t2026_12_01_screencopy;
mod t2026_12_01_seat_dnd;
mod t2026_12_01_seat_events;
mod t2026_12_01_seat_focus_history;
mod t2026_12_01_seat_focus_layers;
mod t2026_12_01_seat_input_method;
mod t2026_12_01_seat_kb_state;
mod t2026_12_01_seat_key_repeat;
mod t2026_12_01_seat_lock_grab;
mod t2026_12_01_seat_marks;
mod t2026_12_01_seat_misc;
mod t2026_12_01_seat_move_outputs;
mod t2026_12_01_seat_pointer_misc;
mod t2026_12_01_seat_pointer_owners;
mod t2026_12_01_seat_popup_grab;
mod t2026_12_01_seat_settings;
mod t2026_12_01_seat_tester;
mod t2026_12_01_seat_toplevel_drag;
mod t2026_12_01_seat_touch;
mod t2026_12_01_seat_tray_popup;
mod t2026_12_01_seat_ui_drag;
mod t2026_12_01_seat_window_management;
mod t2026_12_01_security_context;
mod t2026_12_01_select_toplevel_no_seat;
mod t2026_12_01_server_decoration;
mod t2026_12_01_session_lock;
mod t2026_12_01_simple_im_compose;
mod t2026_12_01_simple_im_lifecycle;
mod t2026_12_01_simple_im_unicode;
mod t2026_12_01_state_drm_device;
mod t2026_12_01_state_float_rules;
mod t2026_12_01_state_map_without_seat;
mod t2026_12_01_state_misc;
mod t2026_12_01_state_outputs;
mod t2026_12_01_state_quit;
mod t2026_12_01_state_render_ctx_change;
mod t2026_12_01_state_settings;
mod t2026_12_01_state_sm_missing_workspace;
mod t2026_12_01_state_sm_output_removed;
mod t2026_12_01_state_sm_overlay;
mod t2026_12_01_subsurface_destroy_extents;
mod t2026_12_01_surface_commit_queue;
mod t2026_12_01_surface_dmabuf;
mod t2026_12_01_surface_input;
mod t2026_12_01_surface_input_popup;
mod t2026_12_01_surface_output_events;
mod t2026_12_01_surface_release_sync;
mod t2026_12_01_surface_requests;
mod t2026_12_01_surface_shm_upload;
mod t2026_12_01_surface_subsurfaces;
mod t2026_12_01_surface_syncobj;
mod t2026_12_01_surface_touch_pad;
mod t2026_12_01_tablet;
mod t2026_12_01_tablet_display;
mod t2026_12_01_tablet_pad;
mod t2026_12_01_tablet_pad_bindings;
mod t2026_12_01_tablet_pad_grab;
mod t2026_12_01_tablet_pad_group_mode_switch;
mod t2026_12_01_tablet_pad_unpaired;
mod t2026_12_01_tearing_control;
mod t2026_12_01_tile_drag_mono;
mod t2026_12_01_tile_drag_mouse;
mod t2026_12_01_tile_drag_split;
mod t2026_12_01_toplevel_data_without_node;
mod t2026_12_01_toplevel_fullscreen;
mod t2026_12_01_toplevel_inconsistent;
mod t2026_12_01_toplevel_layers;
mod t2026_12_01_toplevel_move_workspace;
mod t2026_12_01_toplevel_observers;
mod t2026_12_01_toplevel_tag;
mod t2026_12_01_toplevel_unmapped;
mod t2026_12_01_transient_seat;
mod t2026_12_01_tray;
mod t2026_12_01_tree_config_values;
mod t2026_12_01_tree_default_input;
mod t2026_12_01_tree_node_defaults;
mod t2026_12_01_tree_node_layers;
mod t2026_12_01_tree_placeholder_input;
mod t2026_12_01_tree_transforms;
mod t2026_12_01_tree_visitors;
mod t2026_12_01_virtual_pointer;
mod t2026_12_01_wl_drm;
mod t2026_12_01_wlr_foreign_toplevel_manager;
mod t2026_12_01_wlr_output_manager;
mod t2026_12_01_workspace_cnode;
mod t2026_12_01_ws_attention;
mod t2026_12_01_ws_capture;
mod t2026_12_01_ws_debugfs;
mod t2026_12_01_ws_empty_focus;
mod t2026_12_01_ws_float_focus;
mod t2026_12_01_ws_float_initial_size;
mod t2026_12_01_ws_fullscreen;
mod t2026_12_01_ws_jay_workspace;
mod t2026_12_01_ws_move;
mod t2026_12_01_ws_overlay_fullscreen;
mod t2026_12_01_ws_popup;
mod t2026_12_01_ws_render;
mod t2026_12_01_ws_replace_container;
mod t2026_12_01_xdg_decoration;
mod t2026_12_01_xdg_dialog;
mod t2026_12_01_xdg_output;
mod t2026_12_01_xwayland_shell;

pub trait TestCase: Sync {
    fn name(&self) -> &'static str;
    fn dir(&self) -> &'static str;
    fn run(&self, testrun: Rc<TestRun>) -> Box<dyn Future<Output = Result<(), TestError>>>;
    fn config(&self) -> TestBackendConfig;
}

include!(concat!(env!("OUT_DIR"), "/it_tests.rs"));
