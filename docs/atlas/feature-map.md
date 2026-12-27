# Feature Map

| Feature | Primary Modules | Key Tests |
| --- | --- | --- |
| Home Library, Local Folders, Templates & Batch Export | `library.rs`, `templates.rs`, `export.rs` | `library::tests::*` (`mounted_folder_scans_multilevel_tree_and_persists`), `templates::tests::*` |
| Freeform Mode (`.mindcraft`) & Enhanced Relationships | `editor.rs`, `canvas.rs`, `interface.rs`, `document.rs` | `editor::tests::freeform_mode_snapshots_positions_guards_xmind_and_restores_tree`, `editor::tests::enhanced_relationship_styles_flip_and_reset_undo_cleanly` |
| Bidirectional Markdown Sync | `md_sync.rs`, `editor.rs`, `interface.rs` | `md_sync::tests::frontmatter_round_trip_and_bidirectional_write_and_external_reload` |
| Topic Inline Rich Text & Markdown Notes Preview | `rich_text.rs`, `canvas.rs`, `topic_inspector.rs`, `interface.rs` | `rich_text::tests::*` |
| Tab targets, middle-click close, recent documents, editable shortcuts | `workspace.rs`, `interface.rs`, `shortcuts.rs`, `settings.rs` | `workspace::tests::*`, `shortcuts::tests::*`, `interface::chrome_tests::recent_submenu_opens_on_hover_and_distinguishes_three_buttons` |
| Portable state and settings | `paths.rs`, `library.rs`, `canvas_views.rs`, `recovery.rs` | `paths::tests::*`, `library::tests::portable_settings_are_separate_and_recent_menu_is_bounded` |
| Workbook palettes | `palettes.rs`, `map_inspector.rs` | `editor::format_sidebar::tests::extended_palettes_round_trip_as_one_undo_without_changing_topic_overrides` |
| Editor 44pt Toolbar, 28pt Status Bar & Sidebars | `interface.rs`, `editor.rs` | `interface::chrome_tests::*` |
| Mind Map Canvas, Layout Cache & Layouts | `canvas.rs`, `layouts.rs`, `navigation.rs`, `zones.rs` | `canvas::tests::*` (`layout_cache_hits_*`, `drag_preview_*`, `large_3000_node_*`), `layouts::tests::*`, `editor::zones::tests::*` |
| Canvas Navigator & Wheel Controls | `canvas.rs`, `interface.rs`, `settings.rs`, `workspace.rs` | `canvas::tests::navigator_is_painted_at_every_zoom_unless_disabled`, `canvas::tests::navigator_opacity_tracks_hover_without_rebuilding_the_map`, `canvas::tests::navigator_fits_the_map_and_centers_the_canvas_at_the_grabbed_point`, `canvas::tests::navigator_click_recovers_an_offscreen_map_and_drag_preserves_the_grab_point`, `canvas::tests::wheel_sensitivity_scales_pan_and_shift_wheel_uses_the_horizontal_axis`, `settings::tests::settings_json_round_trip_and_legacy_migration` |
| Format Inspector (2-tab `样式`/`画布`) & Font Catalog | `format_sidebar.rs`, `topic_inspector.rs`, `map_inspector.rs`, `fonts.rs` | `editor::format_sidebar::tests::*`, `fonts::tests::*` |
| Branch Styles (5 line shapes × 7 arrow ends × 6 line patterns) | `canvas.rs` (`branch_rail`, `draw_endpoint`, `patterned_line`, `dashed_polyline`), `format_sidebar.rs`, `topic_inspector.rs`, `export.rs` | `canvas::tests::every_branch_option_in_the_inspector_is_handled_by_the_painter`, `canvas::tests::dash_patterns_keep_their_own_rhythm`, `canvas::tests::bracket_rail_sits_next_to_the_parent_and_siblings_share_it` |
| Slide Sidebar & Preview | `slide_sidebar.rs` | `editor::slide_sidebar::tests::*` |
| Fullscreen Pitch Player (themed deck, aspect letterbox, breadcrumbs, notes, auto-hiding chrome) | `pitch.rs`, `slide_sidebar.rs` | `pitch::tests::*` |
| Full and floating outlines | `outliner.rs`, `editor.rs`, `canvas.rs`, `zones.rs`, `interface.rs`, `settings.rs`, `workspace.rs` | `canvas::tests::floating_outline_*`, `editor::zones::tests::floating_outline_centers_topics_and_shares_fold_and_undo`, `editor::zones::tests::floating_outline_follows_canvas_clicks_and_respects_manual_scrolling`, `interface::chrome_tests::zone_toolbar_gesture_edits_the_map_without_panning_it`, `editor::tests::outliner_indent_outdent_and_move_sibling_undo_cleanly`, `settings::tests::settings_json_round_trip_and_legacy_migration` |
| Sibling Reordering (右键 `上移`/`下移`, `⌥↑`/`⌥↓`) | `canvas.rs`, `navigation.rs`, `editor.rs` | `canvas::tests::reorder_target_steps_one_slot_inside_the_painted_lane`, `editor::tests::option_arrows_step_the_topic_inside_its_painted_lane` |
| Drag Reordering (gap band, near-miss guard, edge auto-scroll) | `canvas.rs` | `canvas::tests::dropping_between_siblings_reorders_and_a_near_miss_does_not_detach` |
| Gantt Chart (Real Calendar Dates) | `gantt.rs`, `task_sidebar.rs` | `gantt::tests::*`, `editor::task_sidebar::tests::*` |
| Search & Replace | `search_sidebar.rs` | `editor::search_sidebar::tests::*` |
| Settings Modal (macOS Left-Rail) | `settings.rs` | `settings::tests::settings_remain_interactive_after_backdrop_and_close_button_dismissals`, `settings::tests::settings_modal_renders_all_tabs_and_closes_on_escape` |
| `.xmind` Persistence, Thumbnails & Export Suite (Vector PDF, MD Assets, Auto-Expand, Batch) | `document.rs`, `import.rs`, `export.rs`, `pdf_export.rs` | `document::tests::*`, `import::tests::*`, `export::tests::*` |
| macOS Window & Finder Open | `macos_window.rs` | `macos_window::tests::*` |
