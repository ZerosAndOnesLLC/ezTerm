#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backup;
mod commands;
mod db;
mod error;
mod import;
mod local;
mod log_redacted;
mod packaging;
mod sftp;
mod snap_env;
mod ssh;
mod state;
mod sync;
mod vault;
mod wslfs;
mod xserver;

use state::AppState;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let db_path = resolve_db_path();
    let pool = db::init_pool(&db_path).await.expect("init db");
    let initialized = vault::is_initialized(&pool).await.expect("vault check");
    let initial_state = if initialized {
        vault::VaultState::Locked
    } else {
        vault::VaultState::Uninitialized
    };
    let app_state = AppState::new(pool);
    *app_state.vault.write().await = initial_state;

    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            commands::folders::folder_list,
            commands::folders::folder_create,
            commands::folders::folder_rename,
            commands::folders::folder_delete,
            commands::folders::folder_move,
            commands::folders::folder_reorder,
            commands::credentials::credential_list,
            commands::credentials::credential_list_detailed,
            commands::credentials::credential_create,
            commands::credentials::credential_update,
            commands::credentials::credential_delete,
            commands::sessions::session_list,
            commands::sessions::session_get,
            commands::sessions::session_env_get,
            commands::sessions::session_create,
            commands::sessions::session_update,
            commands::sessions::session_delete,
            commands::sessions::session_duplicate,
            commands::sessions::session_move,
            commands::sessions::session_reorder,
            commands::import::mobaxterm_preview,
            commands::import::mobaxterm_commit,
            commands::settings::settings_get,
            commands::settings::settings_list,
            commands::settings::settings_set,
            commands::vault::vault_status,
            commands::vault::vault_init,
            commands::vault::vault_unlock,
            commands::vault::vault_lock,
            commands::vault::vault_verify_password,
            commands::vault::vault_change_password,
            commands::vault::vault_recovery_status,
            commands::vault::vault_generate_recovery_code,
            commands::vault::vault_unlock_with_recovery,
            commands::vault::vault_reset,
            commands::backup::backup_create,
            commands::backup::backup_preview,
            commands::backup::backup_restore,
            commands::ssh::ssh_connect,
            commands::ssh::ssh_write,
            commands::ssh::ssh_resize,
            commands::ssh::ssh_disconnect,
            commands::ssh::ssh_persist_kill,
            commands::ssh::known_host_list,
            commands::ssh::known_host_remove,
            commands::sftp::sftp_open,
            commands::sftp::sftp_list,
            commands::sftp::sftp_mkdir,
            commands::sftp::sftp_rmdir,
            commands::sftp::sftp_remove,
            commands::sftp::sftp_rename,
            commands::sftp::sftp_chmod,
            commands::sftp::sftp_realpath,
            commands::sftp::sftp_upload,
            commands::sftp::sftp_upload_bytes,
            commands::sftp::sftp_download,
            commands::sftp::sftp_upload_begin,
            commands::sftp::sftp_upload_chunk,
            commands::sftp::sftp_upload_finish,
            commands::sftp::sftp_upload_abort,
            commands::local::local_connect,
            commands::local::local_write,
            commands::local::local_resize,
            commands::local::local_disconnect,
            commands::terminal::terminal_output_sent,
            commands::local::wsl_list_distros,
            commands::local::wsl_autodetect_seed,
            commands::local::local_shells_autodetect_seed,
            commands::local::list_local_shells,
            commands::local::platform,
            commands::links::open_url,
            commands::forwards::forward_list,
            commands::forwards::forward_create,
            commands::forwards::forward_update,
            commands::forwards::forward_delete,
            commands::forwards::forward_runtime_list,
            commands::forwards::forward_start,
            commands::forwards::forward_replace,
            commands::forwards::forward_stop,
            commands::forwards::forward_stop_all,
            commands::xserver::xserver_status,
            commands::xserver::xserver_install,
            commands::sync::sync_status,
            commands::sync::sync_configure_local,
            commands::sync::sync_configure_s3,
            commands::sync::sync_disable,
            commands::sync::sync_push_now,
            commands::sync::sync_pull_to_temp,
            commands::updater::updater_check,
            commands::updater::updater_download_install,
            commands::updater::install_channel,
            commands::splash::ui_ready,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ezTerm");
}

fn resolve_db_path() -> std::path::PathBuf {
    let dirs = directories::ProjectDirs::from("com", "ZerosAndOnes", "ezTerm")
        .expect("failed to resolve platform data directory");
    dirs.data_local_dir().join("ezterm.sqlite")
}
