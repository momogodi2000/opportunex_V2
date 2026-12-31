//! Enveloppe Tauri : liste fermée de commandes, aucune règle métier dans l'interface.
#![forbid(unsafe_code)]
mod about;
mod analysis;
mod assistant;
mod cvimport;
mod desk;
mod dossiers;
mod exports;
mod monitor;
mod privacy_commands;
mod support;
mod update;
mod vaultfile;
mod work;
use opportunex_core::{
    account::{AccountError, Accounts, Session, Summary},
    data::Data,
    profile::{self, Completeness, ProfileError, UserProfile},
};
use serde::Serialize;
use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{Manager, State};

const LOCK_SETTING: &str = "lock_minutes";
const DEFAULT_LOCK_MINUTES: u32 = 10;

struct Open {
    session: Session,
    lock_minutes: u32,
    last_activity: Instant,
}
struct App {
    accounts: Accounts,
    data: Data,
    collecting: Mutex<()>,
    open: Mutex<Option<Open>>,
}
impl App {
    fn open(&self) -> MutexGuard<'_, Option<Open>> {
        self.open.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Ferme la session inactive ; la détruire efface la clé.
    fn lock_if_idle(&self) {
        let mut open = self.open();
        let idle = open.as_ref().is_some_and(|o| {
            o.last_activity.elapsed() >= Duration::from_secs(u64::from(o.lock_minutes) * 60)
        });
        if idle {
            *open = None;
        }
    }
    fn start(&self, session: Session) -> Result<Status, Failure> {
        let lock_minutes = session
            .store
            .setting(LOCK_SETTING)
            .map_err(AccountError::from)?
            .and_then(|v| v.parse().ok())
            .unwrap_or(DEFAULT_LOCK_MINUTES);
        let open = Open {
            session,
            lock_minutes,
            last_activity: Instant::now(),
        };
        let status = Status::of(&open);
        *self.open() = Some(open);
        Ok(status)
    }
}

#[derive(Serialize)]
struct Failure {
    code: &'static str,
    wait: Option<u64>,
    field: Option<&'static str>,
}
impl From<AccountError> for Failure {
    fn from(e: AccountError) -> Self {
        Failure {
            code: e.code(),
            wait: match e {
                AccountError::Wait(s) => Some(s),
                _ => None,
            },
            field: None,
        }
    }
}
impl From<ProfileError> for Failure {
    fn from(e: ProfileError) -> Self {
        let (code, field) = match e {
            ProfileError::Invalid(f) => ("invalid", Some(f)),
            ProfileError::Corrupt => ("corrupt", None),
            ProfileError::Database(_) => ("database", None),
        };
        Failure {
            code,
            wait: None,
            field,
        }
    }
}
impl Failure {
    fn code(code: &'static str) -> Self {
        Failure {
            code,
            wait: None,
            field: None,
        }
    }
}
const INTERNAL: Failure = Failure {
    code: "internal",
    wait: None,
    field: None,
};

#[derive(Serialize)]
struct Status {
    id: String,
    name: String,
    email: String,
    lock_minutes: u32,
}
impl Status {
    fn of(o: &Open) -> Self {
        Status {
            id: o.session.id.clone(),
            name: o.session.name.clone(),
            email: o.session.email.clone(),
            lock_minutes: o.lock_minutes,
        }
    }
}
#[derive(Serialize)]
struct Created {
    status: Status,
    phrase: String,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Argon2id occupe le processeur : hors du fil de l'interface.
async fn blocking<T: Send + 'static>(
    app: State<'_, Arc<App>>,
    work: impl FnOnce(&App) -> Result<T, Failure> + Send + 'static,
) -> Result<T, Failure> {
    let app = app.inner().clone();
    tauri::async_runtime::spawn_blocking(move || work(&app))
        .await
        .map_err(|_| INTERNAL)?
}

#[tauri::command]
async fn vault_list(app: State<'_, Arc<App>>) -> Result<Vec<Summary>, Failure> {
    blocking(app, |a| Ok(a.accounts.list()?)).await
}

#[tauri::command]
async fn vault_create(
    app: State<'_, Arc<App>>,
    name: String,
    email: String,
    password: String,
) -> Result<Created, Failure> {
    blocking(app, move |a| {
        let (session, phrase) = a.accounts.create(&name, &email, &password)?;
        Ok(Created {
            status: a.start(session)?,
            phrase,
        })
    })
    .await
}

#[tauri::command]
async fn vault_unlock(
    app: State<'_, Arc<App>>,
    id: String,
    password: String,
) -> Result<Status, Failure> {
    blocking(app, move |a| {
        a.start(a.accounts.unlock(&id, &password, now())?)
    })
    .await
}

#[tauri::command]
async fn vault_recover(
    app: State<'_, Arc<App>>,
    id: String,
    phrase: String,
    password: String,
) -> Result<Status, Failure> {
    blocking(app, move |a| {
        a.start(a.accounts.recover(&id, &phrase, &password, now())?)
    })
    .await
}

#[tauri::command]
fn vault_lock(app: State<'_, Arc<App>>) {
    *app.open() = None;
}

#[tauri::command]
async fn vault_change_password(
    app: State<'_, Arc<App>>,
    old: String,
    new: String,
) -> Result<(), Failure> {
    blocking(app, move |a| {
        let id = a.open().as_ref().map(|o| o.session.id.clone());
        let id = id.ok_or(AccountError::Unknown)?;
        Ok(a.accounts.change_password(&id, &old, &new, now())?)
    })
    .await
}

#[tauri::command]
async fn vault_delete(app: State<'_, Arc<App>>, password: String) -> Result<(), Failure> {
    blocking(app, move |a| {
        let id = a.open().as_ref().map(|o| o.session.id.clone());
        let id = id.ok_or(AccountError::Unknown)?;
        a.accounts.check_password(&id, &password, now())?;
        // La base doit être fermée avant l'effacement (Windows verrouille les fichiers).
        // En cas d'échec ensuite, le profil reste intact et verrouillé.
        *a.open() = None;
        Ok(a.accounts.delete(&id, &password, now())?)
    })
    .await
}

#[tauri::command]
fn session_status(app: State<'_, Arc<App>>) -> Option<Status> {
    app.lock_if_idle();
    app.open().as_ref().map(Status::of)
}

#[tauri::command]
fn session_touch(app: State<'_, Arc<App>>) {
    app.lock_if_idle();
    if let Some(o) = app.open().as_mut() {
        o.last_activity = Instant::now();
    }
}

#[tauri::command]
fn set_lock_minutes(app: State<'_, Arc<App>>, minutes: u32) -> Result<(), Failure> {
    let mut open = app.open();
    let o = open.as_mut().ok_or(AccountError::Unknown)?;
    let minutes = minutes.clamp(1, 240);
    o.session
        .store
        .set_setting(LOCK_SETTING, &minutes.to_string())
        .map_err(AccountError::from)?;
    o.lock_minutes = minutes;
    Ok(())
}

#[derive(Serialize)]
struct ProfileView {
    profile: UserProfile,
    completeness: Completeness,
    goals: Vec<Goal>,
}
#[derive(Serialize)]
struct Goal {
    id: &'static str,
    fr: &'static str,
    en: &'static str,
}
impl ProfileView {
    fn of(profile: UserProfile) -> Self {
        ProfileView {
            completeness: profile::completeness(&profile),
            goals: profile::GOALS
                .iter()
                .map(|&(id, fr, en)| Goal { id, fr, en })
                .collect(),
            profile,
        }
    }
}

#[tauri::command]
fn profile_load(app: State<'_, Arc<App>>) -> Result<ProfileView, Failure> {
    app.lock_if_idle();
    let open = app.open();
    let o = open.as_ref().ok_or(AccountError::Unknown)?;
    Ok(ProfileView::of(profile::load(&o.session.store)?))
}

#[tauri::command]
fn profile_save(app: State<'_, Arc<App>>, profile: UserProfile) -> Result<ProfileView, Failure> {
    app.lock_if_idle();
    let open = app.open();
    let o = open.as_ref().ok_or(AccountError::Unknown)?;
    Ok(ProfileView::of(profile::save(&o.session.store, profile)?))
}

#[tauri::command]
fn profile_summary(profile: UserProfile, lang: String) -> String {
    profile::summary(&profile, lang == "en")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Processus auxiliaire : lire un CV et quitter, sans fenêtre ni profil.
    if cvimport::worker() {
        return;
    }
    tauri::Builder::default()
        // Une seule instance : deux ne doivent pas écrire la même base.
        .plugin(tauri_plugin_single_instance::init(|handle, _, _| {
            monitor::show(handle)
        }))
        .plugin(tauri_plugin_notification::init())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if monitor::options(window.app_handle()).background {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .setup(|tauri| {
            let root = tauri.path().app_local_data_dir()?.join("profils");
            let app = Arc::new(App {
                accounts: Accounts::new(root),
                data: Data::load()?,
                collecting: Mutex::new(()),
                open: Mutex::new(None),
            });
            tauri.manage(app.clone());
            tauri.manage(Arc::new(update::Updates::default()));
            // Le verrouillage ne dépend pas de l'interface.
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(5));
                app.lock_if_idle();
            });
            let options = monitor::options(tauri.handle());
            monitor::apply_tray(tauri.handle(), options.background)?;
            if options.background && std::env::args().any(|a| a == "--reduit") {
                if let Some(window) = tauri.get_webview_window("main") {
                    window.hide()?;
                }
            }
            // La veille a son propre fil : une source lente ne retarde pas le verrouillage.
            let handle = tauri.handle().clone();
            std::thread::spawn(move || {
                let app = handle.state::<Arc<App>>().inner().clone();
                let mut last: Option<(String, Instant)> = None;
                loop {
                    std::thread::sleep(Duration::from_secs(5));
                    let id = app.open().as_ref().map(|o| o.session.id.clone());
                    let Some(id) = id else {
                        last = None;
                        continue;
                    };
                    let due = last.as_ref().is_none_or(|(known, at)| {
                        *known != id || at.elapsed() >= Duration::from_secs(60)
                    });
                    if due {
                        // Un échec ici est repris au passage suivant ; les échecs de
                        // source sont inscrits dans la base.
                        let _ = monitor::tick(&app, &handle);
                        last = Some((id, Instant::now()));
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            vault_list,
            vault_create,
            vault_unlock,
            vault_recover,
            vault_lock,
            vault_change_password,
            vault_delete,
            session_status,
            session_touch,
            set_lock_minutes,
            profile_load,
            profile_save,
            profile_summary,
            work::catalogue,
            work::catalogue_open,
            work::source_readings,
            privacy_commands::security_status,
            work::overview,
            work::sources_list,
            work::source_add,
            work::source_refresh,
            work::source_remove,
            work::search_interpret,
            work::search_run,
            work::opportunity_detail,
            work::opportunity_add,
            work::opportunity_open,
            work::follow,
            work::unfollow,
            work::advance,
            work::save_note,
            work::tracked,
            work::scam_check,
            work::orientation,
            work::cv_view,
            work::cv_save,
            work::cv_coverage,
            work::cv_export,
            vaultfile::backup_view,
            vaultfile::backup_settings,
            vaultfile::backup_now,
            vaultfile::vault_restore,
            cvimport::cv_read,
            cvimport::cv_text,
            cvimport::cv_main,
            cvimport::cv_main_clear,
            cvimport::links_read,
            cvimport::skills_add,
            assistant::ai_key_protect,
            assistant::ai_key_forget,
            assistant::ai_test,
            cvimport::cv_apply,
            cvimport::cv_files,
            cvimport::cv_file_remove,
            exports::export_view,
            exports::export_all,
            exports::export_selection,
            exports::share_export,
            work::search_marks,
            work::weights_view,
            work::weights_save,
            work::share_import,
            about::picks,
            about::components,
            about::diagnostic_export,
            analysis::insight_analyze,
            analysis::insight_plan,
            analysis::insight_compare,
            analysis::insight_stats,
            desk::letter_draft,
            desk::letter_export,
            desk::interview_prepare,
            desk::interview_clarity,
            desk::record_export,
            desk::freelance_price,
            desk::freelance_check,
            assistant::ai_status,
            assistant::ai_assist,
            dossiers::dossier_view,
            dossiers::dossier_dates,
            dossiers::dossier_verdict,
            dossiers::dossier_attach,
            dossiers::dossier_hidden,
            dossiers::archive_days,
            dossiers::set_archive_days,
            dossiers::saved_list,
            dossiers::saved_save,
            dossiers::saved_run,
            dossiers::saved_archive,
            dossiers::saved_remove,
            dossiers::history_list,
            dossiers::history_clear,
            privacy_commands::privacy_view,
            privacy_commands::privacy_erase,
            privacy_commands::data_import,
            assistant::ai_switch,
            support::gift_view,
            support::gift_pay,
            support::gift_check,
            support::support_diagnostics,
            support::support_send,
            support::portal_open,
            update::update_check,
            update::update_progress,
            update::update_download,
            update::update_install,
            desk::record_kinds,
            desk::record_list,
            desk::record_save,
            desk::record_remove,
            desk::agenda_view,
            desk::agenda_export,
            desk::doc_list,
            desk::doc_add,
            desk::doc_copy,
            desk::doc_remove,
            monitor::watch_view,
            monitor::data_view,
            monitor::data_save,
            monitor::autopilot_view,
            monitor::autopilot_save,
            monitor::autopilot_run,
            monitor::watch_save,
            monitor::watch_toggle,
            monitor::watch_remove,
            monitor::watch_run,
            monitor::watch_settings,
            monitor::watch_language,
            monitor::alerts_seen,
            monitor::alerts_unseen,
            monitor::options_load,
            monitor::options_save
        ])
        .run(tauri::generate_context!())
        .expect("erreur au démarrage d'Opportunex");
}
