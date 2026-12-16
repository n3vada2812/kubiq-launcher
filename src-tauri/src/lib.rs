//! Rust side of the launcher. The UI (Svelte) calls these functions with `invoke(...)`.

#[macro_use]
mod i18n;
mod auth;
mod compat;
mod configs;
mod crash;
mod diff;
mod download;
mod forge;
mod graph;
mod importers;
mod inspect;
mod instances;
mod java;
mod launch;
mod manager;
mod loaders;
mod modrinth;
mod modmeta;
mod mods;
mod mojang;
mod mrpack;
mod paths;
mod perf;
mod procboost;
mod security;
mod server;
mod settings;
mod snapshots;
mod versions;
mod worlds;
mod kubiq_client;
mod jvmargs;
mod skin;
mod tuning;
mod updater;
mod mixin;
mod ping;
mod shots;
mod storage;
mod curseforge;
mod stats;
mod packs;
mod discord;
mod social;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        // Shared state: the cached Mojang version list and which instances are running.
        .manage(versions::VersionCache::default())
        .manage(launch::Running::default())
        .manage(launch::Hidden::default())
        .manage(auth::PendingLogin::default())
        // Every command the UI is allowed to call.
        .invoke_handler(tauri::generate_handler![
            i18n::set_language,
            versions::list_game_versions,
            instances::list_instances,
            instances::duplicate_instance,
            instances::get_instance_cover,
            instances::pick_instance_cover,
            instances::remove_instance_cover,
            instances::create_instance,
            instances::delete_instance,
            instances::open_instance_folder,
            instances::set_instance_group,
            storage::storage_overview,
            stats::instance_sessions,
            stats::all_sessions,
            discord::discord_available,
            packs::list_packs,
            packs::set_pack_enabled,
            packs::delete_pack,
            packs::open_pack_folder,
            curseforge::curseforge_available,
            curseforge::curseforge_search,
            curseforge::curseforge_install,
            curseforge::curseforge_install_modpack,
            storage::clear_instance_logs,
            instances::update_loader_version,
            auth::get_account,
            auth::login_start,
            social::social_certificate,
            social::social_token,
            social::social_store,
            social::social_api,
            social::social_forget,
            auth::login_finish,
            auth::login_cancel,
            auth::logout,
            launch::launch_instance,
            launch::stop_instance,
            loaders::list_loader_versions,
            modrinth::search_mods,
            modrinth::search_modpacks,
            modrinth::search_projects,
            modrinth::project_categories,
            modrinth::project_page,
            modrinth::project_versions,
            mrpack::install_modpack_version,
            mods::list_installed_mods,
            mods::install_mod,
            mods::resolve_mod,
            mods::download_mod_file,
            mods::remove_mod,
            mods::remove_mods,
            mods::set_mods_enabled,
            inspect::mod_details,
            mods::set_mod_enabled,
            mods::check_updates,
            mods::update_mods,
            mrpack::import_modpack,
            mrpack::export_modpack,
            importers::list_external_instances,
            importers::import_external_instance,
            compat::check_mods,
            crash::explain_crash,
            crash::crash_help_report,
            settings::get_settings,
            settings::save_settings,
            settings::data_info,
            settings::open_data_folder,
            manager::list_favorites,
            manager::toggle_favorite,
            manager::apply_crosshair,
            manager::list_skins,
            manager::import_skins,
            manager::save_current_skin,
            manager::update_skin,
            manager::delete_skin,
            manager::apply_skin,
            manager::search_content,
            manager::install_content,
            manager::list_collections,
            manager::save_collection,
            manager::delete_collection,
            manager::projects_info,
            manager::import_skin_data,
            manager::save_skin_file,
            snapshots::list_snapshots,
            server::build_server,
            configs::list_configs,
            configs::read_config,
            configs::write_config,
            security::security_scan,
            perf::performance_tips,
            diff::compare_modpacks,
            graph::mod_graph,
            graph::set_enabled_set,
            graph::begin_crash_search,
            snapshots::create_snapshot,
            snapshots::restore_snapshot,
            snapshots::delete_snapshot,
            worlds::list_worlds,
            worlds::list_servers,
            ping::ping_server,
            shots::list_screenshots,
            shots::get_screenshot,
            shots::screenshot_as_cover,
            shots::open_screenshots_folder,
            shots::open_screenshot,
            mods::add_local_mods,
            mods::list_mod_profiles,
            mods::save_mod_profile,
            mods::apply_mod_profile,
            mods::delete_mod_profile,
            worlds::set_join_target,
            worlds::backup_world,
            worlds::list_world_backups,
            worlds::restore_world_backup,
            worlds::delete_world_backup,
            worlds::delete_world,
            kubiq_client::install_kubiq_client,
            kubiq_client::client_instance,
            kubiq_client::create_client_instance,
            jvmargs::set_jvm_args,
            jvmargs::set_instance_memory,
            tuning::detect_hardware,
            tuning::apply_tuning,
            launch::prewarm_client,
            launch::show_client,
            launch::stop_prewarm,
            skin::get_skin,
            updater::check_update,
            updater::install_update,
        ])
        .setup(|app| {
            // Known mod conflicts from the website (cached copy first, newest in the background).
            compat::start_online_list(app.handle().clone());
            // Discord status: "In the launcher" right away, the game once one is visible.
            discord::start();
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app, event| {
            // A game waiting hidden (Schnellstart) must not outlive Kubiq.
            if let tauri::RunEvent::Exit = event {
                launch::kill_all_hidden(app);
            }
        });
}
