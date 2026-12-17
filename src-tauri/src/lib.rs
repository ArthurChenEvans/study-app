//! Tauri commands. Each one only locks the app state and forwards to `study_api::App`,
//! where all behaviour lives and is tested.

use std::sync::Mutex;

mod clipboard;
mod portable;
mod updates;

use chrono::{Local, NaiveDate};
use tauri::{Emitter, Manager, State};

use study_api::{
    AnswerResult, ApiError, ApiResult, App, QuestionInput, QuizSetupInput, QuizView, ResultsView,
};
use study_core::bibliography::SourceFields;
use study_core::image::ImageId;
use study_core::progress::Overview;
use study_core::question::{QuestionId, SourceId, TopicId};
use study_core::results::GivenReason;
use study_api::cards::{CardsHome, NoteInput, NoteView, ReviewStep, Suggestion, TopicCards};
use study_core::cards::{CardSettings, Rating};
use study_store::cards::{CardId, NoteId};
use study_api::recall::{Candidate, CheckResult, ChecklistView, Item, PointInput, Preview, RecallHistory, RecallRow};
use study_core::recall::Schedule;
use study_api::backup::{BackupInfo, BackupSettings, BackupStatus, RestorePreview};
use study_api::calendar::{CalendarDay, DayView, DueToday};
use study_api::dates::{DatePanel, DatePreview, DateSave, DateView};
use study_store::dates::DateId;
use study_api::transfer::{ExportFile, ExportRequest, ExportSummary, ImportChoice, ImportPreview, ImportResult};
use study_api::practice::{DrillView, IssueView, ProjectRow, ProjectView, QuizQueue, ReviewChoice, StruggleInput, StruggleView, TopicQuizView};
use study_core::practice::DrillRating;
use study_store::practice::{DrillId, IssueId, ProjectId, SessionId, StruggleId};
use study_store::recall::{ChecklistId, Point, Subject};
use study_store::search::{Hit, SearchQuery};
use study_store::{AttemptId, HistoryRow, ModuleId, ModuleRow, SourceRow, Store, TopicRow};

/// Converts PowerPoint to PDF for the preview. The file arrives as base64 with its name,
/// which works on every IPC path, and the PDF goes back as raw bytes. Nothing is stored.
#[tauri::command]
async fn slides_to_pdf(name: String, data: String) -> ApiResult<tauri::ipc::Response> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|_| ApiError { message: "the slides couldn't be read, try opening the file again".into() })?;
    let pdf = tauri::async_runtime::spawn_blocking(move || {
        study_api::convert::slides_to_pdf(&bytes, &name, None, std::time::Duration::from_secs(90))
    })
    .await
    .map_err(|_| ApiError { message: "the conversion stopped unexpectedly".into() })?
    .map_err(|error| ApiError { message: error.to_string() })?;
    Ok(tauri::ipc::Response::new(pdf))
}

/// R201: a web page opened as a source. Fetched off the main thread, nothing stored.
#[tauri::command]
async fn fetch_page(url: String) -> ApiResult<study_api::web::FetchedPage> {
    tauri::async_runtime::spawn_blocking(move || study_api::web::fetch_page(&url))
        .await
        .map_err(|_| ApiError { message: "the page stopped loading unexpectedly".into() })?
        .map_err(|message| ApiError { message })
}

/// R205: a DOI's or ISBN's citation record.
#[tauri::command]
async fn fetch_record(kind: String, id: String) -> ApiResult<serde_json::Value> {
    tauri::async_runtime::spawn_blocking(move || study_api::web::fetch_record(&kind, &id))
        .await
        .map_err(|_| ApiError { message: "the lookup stopped unexpectedly".into() })?
        .map_err(|message| ApiError { message })
}

/// R201: "Open in browser" for a web source. Only web addresses, never files or programs.
#[tauri::command(async)]
fn open_in_browser(url: String) -> ApiResult<()> {
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) {
        return Err(ApiError { message: "only web addresses open in the browser".into() });
    }
    tauri_plugin_opener::open_url(&url, None::<&str>).map_err(|error| ApiError { message: format!("couldn't open the browser: {error}") })
}

// ---------- Accounts (R206 to R210) ----------

#[tauri::command(async)]
fn cloud_status(state: AppState) -> ApiResult<study_api::cloud::CloudStatus> {
    with(state, |app| app.cloud_status(clock()))
}
#[tauri::command(async)]
fn cloud_request_code(state: AppState, email: String) -> ApiResult<study_api::cloud::CloudStatus> {
    with(state, |app| app.cloud_request_code(&email).and_then(|()| app.cloud_status(clock())))
}
#[tauri::command(async)]
fn cloud_verify_code(state: AppState, email: String, code: String) -> ApiResult<study_api::cloud::CloudStatus> {
    with(state, |app| app.cloud_verify_code(&email, &code, clock()))
}
#[tauri::command(async)]
fn cloud_verify_two_step(state: AppState, code: String) -> ApiResult<study_api::cloud::CloudStatus> {
    with(state, |app| app.cloud_verify_two_step(&code, clock()))
}
#[tauri::command(async)]
fn cloud_two_step_confirm(state: AppState, factor: String, code: String) -> ApiResult<study_api::cloud::CloudStatus> {
    with(state, |app| app.cloud_two_step_confirm(&factor, &code, clock()))
}
#[tauri::command(async)]
fn cloud_two_step_off(state: AppState) -> ApiResult<study_api::cloud::CloudStatus> {
    with(state, |app| app.cloud_two_step_off(clock()))
}
#[tauri::command(async)]
fn cloud_sign_out(state: AppState) -> ApiResult<study_api::cloud::CloudStatus> {
    with(state, |app| app.cloud_sign_out(clock()))
}
#[tauri::command(async)]
fn cloud_sign_out_others(state: AppState) -> ApiResult<study_api::cloud::CloudStatus> {
    with(state, |app| app.cloud_sign_out_others(clock()))
}
#[tauri::command(async)]
fn cloud_signed_in(state: AppState) -> ApiResult<bool> {
    with(state, |app| Ok(app.cloud_signed_in()))
}
#[tauri::command(async)]
fn cloud_keep(state: AppState, here: bool) -> ApiResult<study_api::cloud::CloudStatus> {
    with(state, |app| app.cloud_keep(here, clock()))
}
#[tauri::command(async)]
fn cloud_delete_account(state: AppState) -> ApiResult<study_api::cloud::CloudStatus> {
    with(state, |app| app.cloud_delete_account(clock()))
}
#[tauri::command(async)]
fn cloud_set_images(state: AppState, allowed: bool) -> ApiResult<study_api::cloud::CloudStatus> {
    with(state, |app| app.cloud_set_images(allowed, clock()))
}
#[tauri::command(async)]
fn cloud_two_step_start(state: AppState) -> ApiResult<study_api::cloud::TwoStepSetup> {
    with(state, |app| app.cloud_two_step_start(clock()))
}
#[tauri::command(async)]
fn images_allowed(state: AppState) -> ApiResult<bool> {
    with(state, |app| Ok(app.images_allowed()))
}

// ---------- Updates (R165 to R168) ----------

#[tauri::command(async)]
fn app_version(app: tauri::AppHandle) -> String {
    app.package_info().version.to_string()
}
#[tauri::command(async)]
fn update_set_auto(app: tauri::AppHandle, on: bool) {
    updates::set_auto(&app, on);
}
#[tauri::command]
async fn update_check(app: tauri::AppHandle) -> ApiResult<Option<updates::UpdateInfo>> {
    updates::check(&app).await
}
#[tauri::command]
async fn update_download(app: tauri::AppHandle) -> ApiResult<updates::UpdateInfo> {
    updates::download(&app).await
}
/// Installs, then restarts into the new version (or quits, when closing).
#[tauri::command(async)]
fn update_install(app: tauri::AppHandle, restart: bool) -> ApiResult<()> {
    updates::install(&app)?;
    if restart {
        app.restart();
    }
    app.exit(0);
    Ok(())
}

type AppState<'a> = State<'a, Mutex<App>>;

/// Today as days since 1970-01-01 in local time, the day number the core uses.
fn today() -> i64 {
    let epoch = NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid date");
    (Local::now().date_naive() - epoch).num_days()
}

/// Now, for sessions and struggles: the day, minutes after midnight and unix seconds.
fn clock() -> study_api::practice::Clock {
    use chrono::Timelike;
    let now = Local::now();
    study_api::practice::Clock { day: today(), minute: now.hour() * 60 + now.minute(), unix: now.timestamp() }
}

// Every command is `#[tauri::command(async)]`: it runs on a worker thread, never on the
// window's main thread. A sync waits on the network while it holds the app, and a command
// on the main thread would freeze the whole window (typing included) until it finished.
/// Set once the closing sync has run, so the second close request goes through.
static SYNCED_ON_CLOSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn with<T>(state: AppState, action: impl FnOnce(&mut App) -> ApiResult<T>) -> ApiResult<T> {
    // A panic in an earlier command doesn't lock the app for good (see study_api::locked).
    let mut app = study_api::locked(&state);
    action(&mut app)
}

#[tauri::command(async)]
fn modules(state: AppState) -> ApiResult<Vec<ModuleRow>> {
    with(state, |app| app.modules())
}
#[tauri::command(async)]
fn create_module(state: AppState, name: String) -> ApiResult<ModuleId> {
    with(state, |app| app.create_module(&name))
}
#[tauri::command(async)]
fn topics(state: AppState) -> ApiResult<Vec<TopicRow>> {
    with(state, |app| app.topics())
}
#[tauri::command(async)]
fn create_topic(state: AppState, name: String, module: Option<ModuleId>) -> ApiResult<TopicId> {
    with(state, |app| app.create_topic(&name, module))
}
#[tauri::command(async)]
fn move_topic(state: AppState, topic: TopicId, module: Option<ModuleId>) -> ApiResult<()> {
    with(state, |app| app.move_topic(topic, module))
}
// R217 to R220: nested modules, related topics, the graph and query search.
#[tauri::command(async)]
fn create_submodule(state: AppState, name: String, parent: Option<ModuleId>) -> ApiResult<ModuleId> {
    with(state, |app| app.create_submodule(&name, parent))
}
#[tauri::command(async)]
fn move_module(state: AppState, module: ModuleId, parent: Option<ModuleId>) -> ApiResult<()> {
    with(state, |app| app.move_module(module, parent))
}
#[tauri::command(async)]
fn module_delete_preview(state: AppState, module: ModuleId) -> ApiResult<study_api::tree::DeletePreviewView> {
    with(state, |app| app.module_delete_preview(module))
}
#[tauri::command(async)]
fn delete_module_with(state: AppState, module: ModuleId, choice: study_api::tree::DeleteChoice) -> ApiResult<()> {
    with(state, |app| app.delete_module_with(module, choice))
}
#[tauri::command(async)]
fn default_module(state: AppState) -> ApiResult<Option<ModuleId>> {
    with(state, |app| app.default_module())
}
#[tauri::command(async)]
fn module_tree(state: AppState) -> ApiResult<study_api::tree::TreeView> {
    with(state, |app| app.module_tree(today()))
}
#[tauri::command(async)]
fn topics_under(state: AppState, module: ModuleId, excluded: Vec<ModuleId>) -> ApiResult<Vec<TopicId>> {
    with(state, |app| app.topics_under(module, &excluded))
}
#[tauri::command(async)]
fn link_related(state: AppState, first: TopicId, second: TopicId) -> ApiResult<()> {
    with(state, |app| app.link_related(first, second))
}
#[tauri::command(async)]
fn unlink_related(state: AppState, first: TopicId, second: TopicId) -> ApiResult<()> {
    with(state, |app| app.unlink_related(first, second))
}
#[tauri::command(async)]
fn related_topics(state: AppState, topic: TopicId) -> ApiResult<Vec<TopicId>> {
    with(state, |app| app.related_topics(topic))
}
#[tauri::command(async)]
fn query_search(state: AppState, input: String) -> ApiResult<study_api::tree::QuerySearch> {
    with(state, |app| app.query_search(&input, today()))
}
#[tauri::command(async)]
fn set_topic_tags(state: AppState, topic: TopicId, tags: Vec<String>) -> ApiResult<()> {
    with(state, |app| app.set_topic_tags(topic, tags))
}
#[tauri::command(async)]
fn delete_topic(state: AppState, topic: TopicId) -> ApiResult<()> {
    with(state, |app| app.delete_topic(topic))
}

#[tauri::command(async)]
fn save_question(state: AppState, input: QuestionInput) -> ApiResult<QuestionId> {
    with(state, |app| app.save_question(input))
}
#[tauri::command(async)]
fn update_question(state: AppState, id: QuestionId, input: QuestionInput) -> ApiResult<()> {
    with(state, |app| app.update_question(id, input))
}
#[tauri::command(async)]
fn question(state: AppState, id: QuestionId) -> ApiResult<QuestionInput> {
    with(state, |app| app.question(id))
}
#[tauri::command(async)]
fn questions_in(state: AppState, topic: TopicId) -> ApiResult<Vec<(QuestionId, String)>> {
    with(state, |app| app.questions_in(topic))
}
#[tauri::command(async)]
fn delete_question(state: AppState, id: QuestionId) -> ApiResult<()> {
    with(state, |app| app.delete_question(id))
}

/// R7: a pasted or picked image, sent as base64 like the slides. Returns its id.
#[tauri::command(async)]
fn add_image(state: AppState, data: String) -> ApiResult<ImageId> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|_| ApiError { message: "the image couldn't be read, try adding it again".into() })?;
    with(state, |app| app.add_image(&bytes))
}
/// R7: images pasted from the system clipboard, since WebKitGTK doesn't give them to the page.
/// Returns the new images' ids, or none if the clipboard holds no image.
#[tauri::command(async)]
fn paste_image(state: AppState) -> ApiResult<Vec<ImageId>> {
    let Some(mut system) = clipboard::System::open() else { return Ok(vec![]) };
    let found = clipboard::images(&mut system);
    with(state, |app| found.iter().map(|bytes| app.add_image(bytes)).collect())
}
/// R7: image files dropped on the window. WebKitGTK doesn't give dropped files to the page, so
/// Tauri passes their paths and the app reads them. Files that aren't images are skipped.
#[tauri::command(async)]
fn add_image_files(state: AppState, paths: Vec<std::path::PathBuf>) -> ApiResult<Vec<ImageId>> {
    let found = clipboard::image_files(paths);
    with(state, |app| found.iter().map(|bytes| app.add_image(bytes)).collect())
}
/// The image's raw bytes, which the frontend shows through a blob: URL.
#[tauri::command(async)]
fn image(state: AppState, id: ImageId) -> ApiResult<tauri::ipc::Response> {
    with(state, |app| app.image(id)).map(tauri::ipc::Response::new)
}

#[tauri::command(async)]
fn add_source(state: AppState, fields: SourceFields) -> ApiResult<SourceId> {
    with(state, |app| app.add_source(fields))
}
#[tauri::command(async)]
fn update_source(state: AppState, id: SourceId, fields: SourceFields) -> ApiResult<()> {
    with(state, |app| app.update_source(id, fields))
}
#[tauri::command(async)]
fn delete_source(state: AppState, id: SourceId) -> ApiResult<usize> {
    with(state, |app| app.delete_source(id))
}
#[tauri::command(async)]
fn rename_module(state: AppState, module: ModuleId, name: String) -> ApiResult<()> {
    with(state, |app| app.rename_module(module, &name))
}
#[tauri::command(async)]
fn rename_topic(state: AppState, topic: TopicId, name: String) -> ApiResult<()> {
    with(state, |app| app.rename_topic(topic, &name))
}
#[tauri::command(async)]
fn update_project(state: AppState, id: ProjectId, name: String, kind: String) -> ApiResult<()> {
    with(state, |app| app.update_project(id, &name, &kind))
}
#[tauri::command(async)]
fn delete_module(state: AppState, module: ModuleId) -> ApiResult<()> {
    with(state, |app| app.delete_module(module))
}
#[tauri::command(async)]
fn sources(state: AppState) -> ApiResult<Vec<SourceRow>> {
    with(state, |app| app.sources())
}

#[tauri::command(async)]
fn start_quiz(state: AppState, setup: QuizSetupInput) -> ApiResult<QuizView> {
    with(state, |app| app.start_quiz(setup))
}
#[tauri::command(async)]
fn current_question(state: AppState) -> ApiResult<QuizView> {
    with(state, |app| app.current_question())
}
#[tauri::command(async)]
fn toggle_flag(state: AppState) -> ApiResult<QuizView> {
    with(state, |app| app.toggle_flag())
}
#[tauri::command(async)]
fn answer(state: AppState, picked: Vec<usize>) -> ApiResult<AnswerResult> {
    with(state, |app| app.answer(picked, today()))
}
/// R83: a typed answer to a short answer question.
#[tauri::command(async)]
fn answer_text(state: AppState, typed: String) -> ApiResult<AnswerResult> {
    with(state, |app| app.answer_text(typed, today()))
}
/// R84: overrule a short answer during the quiz (attempt is set once it has finished).
#[tauri::command(async)]
fn flag_answer(state: AppState, attempt: Option<AttemptId>, index: usize) -> ApiResult<bool> {
    with(state, |app| app.flag_answer(attempt, index))
}
#[tauri::command(async)]
fn overrule_answer(state: AppState, attempt: Option<AttemptId>, index: usize) -> ApiResult<study_api::Feedback> {
    with(state, |app| app.overrule_answer(attempt, index))
}
#[tauri::command(async)]
fn overrule_result(state: AppState, attempt: AttemptId, index: usize) -> ApiResult<ResultsView> {
    with(state, |app| app.overrule_result(attempt, index))
}
/// R82: how an answer would be marked, for "Try an answer". Nothing is saved.
#[tauri::command(async)]
fn try_short_answer(check: study_core::short::Check, typed: String) -> study_core::short::Marking {
    study_api::try_short_answer(&check, &typed)
}
#[tauri::command(async)]
fn question_timed_out(state: AppState) -> ApiResult<AnswerResult> {
    with(state, |app| app.question_timed_out(today()))
}
#[tauri::command(async)]
fn total_timed_out(state: AppState) -> ApiResult<AttemptId> {
    with(state, |app| app.total_timed_out(today()))
}
#[tauri::command(async)]
fn quit_quiz(state: AppState) -> ApiResult<AttemptId> {
    with(state, |app| app.quit_quiz(today()))
}
#[tauri::command(async)]
fn go_to_question(state: AppState, index: usize) -> ApiResult<QuizView> {
    with(state, |app| app.go_to_question(index))
}
#[tauri::command(async)]
fn finish_quiz(state: AppState) -> ApiResult<AttemptId> {
    with(state, |app| app.finish_quiz(today()))
}
#[tauri::command(async)]
fn refresh_quiz_question(state: AppState, index: usize) -> ApiResult<QuizView> {
    with(state, |app| app.refresh_quiz_question(index))
}
#[tauri::command(async)]
fn retry(state: AppState, attempt: AttemptId) -> ApiResult<QuizView> {
    with(state, |app| app.retry(attempt))
}

#[tauri::command(async)]
fn results(state: AppState, attempt: AttemptId) -> ApiResult<ResultsView> {
    with(state, |app| app.results(attempt))
}
#[tauri::command(async)]
fn give_reason(
    state: AppState,
    attempt: AttemptId,
    index: usize,
    reason: GivenReason,
) -> ApiResult<ResultsView> {
    with(state, |app| app.give_reason(attempt, index, reason))
}
#[tauri::command(async)]
fn history(state: AppState) -> ApiResult<Vec<HistoryRow>> {
    with(state, |app| app.history())
}
#[tauri::command(async)]
fn overview(state: AppState) -> ApiResult<Overview> {
    with(state, |app| app.overview(today()))
}
#[tauri::command(async)]
fn today_day() -> i64 {
    today()
}
#[tauri::command(async)]
fn search(state: AppState, query: SearchQuery) -> ApiResult<Vec<Hit>> {
    with(state, |app| app.search(query))
}


// ---------- Flashcards (R62 to R77) ----------

#[tauri::command(async)]
fn cards_home(state: AppState) -> ApiResult<CardsHome> {
    with(state, |app| app.cards_home(today()))
}
#[tauri::command(async)]
fn cards_due_count(state: AppState) -> ApiResult<usize> {
    with(state, |app| app.cards_due_count(today()))
}
#[tauri::command(async)]
fn browse_cards(state: AppState) -> ApiResult<Vec<study_api::cards::BrowseRow>> {
    with(state, |app| app.browse_cards(today()))
}

#[tauri::command(async)]
fn topic_cards(state: AppState, topic: TopicId) -> ApiResult<TopicCards> {
    with(state, |app| app.topic_cards(topic, today()))
}
#[tauri::command(async)]
fn note_view(state: AppState, id: NoteId) -> ApiResult<NoteView> {
    with(state, |app| app.note_view(id, today()))
}
#[tauri::command(async)]
fn save_note(state: AppState, id: Option<NoteId>, input: NoteInput) -> ApiResult<NoteId> {
    with(state, |app| app.save_note(id, input, today()))
}
#[tauri::command(async)]
fn delete_note(state: AppState, id: NoteId) -> ApiResult<()> {
    with(state, |app| app.delete_note(id))
}
#[tauri::command(async)]
fn archive_card(state: AppState, id: CardId, archived: bool) -> ApiResult<()> {
    with(state, |app| app.archive_card(id, archived))
}
#[tauri::command(async)]
fn start_review(state: AppState, scope: Option<Subject>, only: Option<study_api::cards::CardKind>, order: Option<study_core::cards::SessionOrder>) -> ApiResult<ReviewStep> {
    with(state, |app| app.start_review_planned(scope, only, order, today()))
}
#[tauri::command(async)]
fn review_plan(state: AppState, scope: Option<Subject>) -> ApiResult<study_api::cards::ReviewPlan> {
    with(state, |app| app.review_plan(scope, today()))
}
#[tauri::command(async)]
fn current_card(state: AppState) -> ApiResult<ReviewStep> {
    with(state, |app| app.current_card(today()))
}
#[tauri::command(async)]
fn grade_card(state: AppState, rating: Rating, seconds: u32) -> ApiResult<ReviewStep> {
    with(state, |app| app.grade_card(rating, seconds, today()))
}
#[tauri::command(async)]
fn undo_card(state: AppState) -> ApiResult<ReviewStep> {
    with(state, |app| app.undo_card(today()))
}
#[tauri::command(async)]
fn appearance(state: AppState) -> ApiResult<Option<study_api::Appearance>> {
    with(state, |app| app.appearance())
}
#[tauri::command(async)]
fn set_appearance(state: AppState, appearance: study_api::Appearance) -> ApiResult<()> {
    with(state, |app| app.set_appearance(appearance))
}
#[tauri::command(async)]
fn memory_notes(state: AppState) -> ApiResult<study_api::MemoryNotes> {
    with(state, |app| app.memory_notes())
}
#[tauri::command(async)]
fn set_memory_notes(state: AppState, notes: study_api::MemoryNotes) -> ApiResult<()> {
    with(state, |app| app.set_memory_notes(notes))
}
#[tauri::command(async)]
fn redo_card(state: AppState) -> ApiResult<ReviewStep> {
    with(state, |app| app.redo_card(today()))
}
#[tauri::command(async)]
fn set_aside_in_review(state: AppState, note: NoteId) -> ApiResult<ReviewStep> {
    with(state, |app| app.set_aside_in_review(note, today()))
}
#[tauri::command(async)]
fn restore_in_review(state: AppState, note: NoteId) -> ApiResult<ReviewStep> {
    with(state, |app| app.restore_in_review(note, today()))
}
#[tauri::command(async)]
fn leave_review(state: AppState) -> ApiResult<()> {
    with(state, |app| { app.leave_review(); Ok(()) })
}
#[tauri::command(async)]
fn card_suggestions(state: AppState) -> ApiResult<Vec<Suggestion>> {
    with(state, |app| app.card_suggestions(today()))
}
#[tauri::command(async)]
fn dismiss_suggestion(state: AppState, key: String) -> ApiResult<()> {
    with(state, |app| app.dismiss_suggestion(&key))
}
#[tauri::command(async)]
fn card_settings(state: AppState) -> ApiResult<CardSettings> {
    with(state, |app| app.card_settings())
}
#[tauri::command(async)]
fn set_card_settings(state: AppState, settings: CardSettings) -> ApiResult<()> {
    with(state, |app| app.set_card_settings(settings))
}
#[tauri::command(async)]
fn reset_card_settings(state: AppState) -> ApiResult<CardSettings> {
    with(state, |app| app.reset_card_settings())
}
#[tauri::command(async)]
fn fit_scheduler(state: AppState) -> ApiResult<usize> {
    with(state, |app| app.fit_scheduler())
}

// ---------- Free recall (R52 to R61) ----------

#[tauri::command(async)]
fn recall_list(state: AppState) -> ApiResult<Vec<RecallRow>> {
    with(state, |app| app.recall_list(today()))
}
#[tauri::command(async)]
fn recall_due_count(state: AppState) -> ApiResult<usize> {
    with(state, |app| app.recall_due_count(today()))
}
#[tauri::command(async)]
fn create_checklist(state: AppState, subject: Subject) -> ApiResult<ChecklistId> {
    with(state, |app| app.create_checklist(subject, today()))
}
#[tauri::command(async)]
fn delete_checklist(state: AppState, id: ChecklistId) -> ApiResult<()> {
    with(state, |app| app.delete_checklist(id))
}
#[tauri::command(async)]
fn checklist(state: AppState, id: ChecklistId) -> ApiResult<ChecklistView> {
    with(state, |app| app.checklist(id, today()))
}
#[tauri::command(async)]
fn save_points(state: AppState, id: ChecklistId, points: Vec<PointInput>) -> ApiResult<Vec<Point>> {
    with(state, |app| app.save_points(id, points))
}
#[tauri::command(async)]
fn recall_candidates(state: AppState, id: ChecklistId) -> ApiResult<Vec<Candidate>> {
    with(state, |app| app.recall_candidates(id))
}
#[tauri::command(async)]
fn add_from_items(state: AppState, id: ChecklistId, add: Vec<Item>, remove: Vec<Item>) -> ApiResult<Vec<Point>> {
    with(state, |app| app.add_from_items(id, add, remove))
}
#[tauri::command(async)]
fn preview_check(state: AppState, id: ChecklistId, recalled: usize) -> ApiResult<Preview> {
    with(state, |app| app.preview_check(id, recalled, today()))
}
#[tauri::command(async)]
fn finish_check(state: AppState, id: ChecklistId, dump: Option<String>, recalled: Vec<usize>) -> ApiResult<CheckResult> {
    with(state, |app| app.finish_check(id, dump, recalled, today()))
}
#[tauri::command(async)]
fn recall_history(state: AppState, id: ChecklistId) -> ApiResult<RecallHistory> {
    with(state, |app| app.recall_history(id))
}
#[tauri::command(async)]
fn recall_schedule(state: AppState) -> ApiResult<Schedule> {
    with(state, |app| app.schedule())
}
#[tauri::command(async)]
fn set_recall_schedule(state: AppState, schedule: Schedule) -> ApiResult<()> {
    with(state, |app| app.set_schedule(schedule))
}
#[tauri::command(async)]
fn reset_recall_schedule(state: AppState) -> ApiResult<Schedule> {
    with(state, |app| app.reset_schedule())
}

// ---------- Projects, drills, quiz schedules and the calendar (R87 to R100) ----------

#[tauri::command(async)]
fn projects(state: AppState) -> ApiResult<Vec<ProjectRow>> {
    with(state, |app| app.projects(today()))
}
#[tauri::command(async)]
fn create_project(state: AppState, name: String, kind: String) -> ApiResult<ProjectId> {
    with(state, |app| app.create_project(&name, &kind, today()))
}
#[tauri::command(async)]
fn delete_project(state: AppState, id: ProjectId) -> ApiResult<()> {
    with(state, |app| app.delete_project(id))
}
#[tauri::command(async)]
fn project(state: AppState, id: ProjectId) -> ApiResult<ProjectView> {
    with(state, |app| app.project_view(id, today()))
}
#[tauri::command(async)]
fn start_project_session(state: AppState, project: ProjectId) -> ApiResult<ProjectView> {
    with(state, |app| app.start_session(project, clock()))
}
#[tauri::command(async)]
fn end_project_session(state: AppState, project: ProjectId) -> ApiResult<SessionId> {
    with(state, |app| app.end_session(project, clock()))
}
#[tauri::command(async)]
fn log_struggle(state: AppState, project: ProjectId, input: StruggleInput) -> ApiResult<StruggleView> {
    with(state, |app| app.log_struggle(project, input, clock()))
}
#[tauri::command(async)]
fn delete_struggle(state: AppState, id: StruggleId) -> ApiResult<()> {
    with(state, |app| app.delete_struggle(id))
}
#[tauri::command(async)]
fn update_struggle(state: AppState, id: StruggleId, what: String, why: String) -> ApiResult<()> {
    with(state, |app| app.update_struggle(id, &what, &why))
}
#[tauri::command(async)]
fn rename_issue(state: AppState, id: IssueId, name: String) -> ApiResult<()> {
    with(state, |app| app.rename_issue(id, &name))
}
#[tauri::command(async)]
fn delete_issue(state: AppState, id: IssueId) -> ApiResult<()> {
    with(state, |app| app.delete_issue(id))
}
#[tauri::command(async)]
fn update_drill(state: AppState, id: DrillId, task: String, hints: String) -> ApiResult<()> {
    with(state, |app| app.update_drill(id, &task, &hints))
}
#[tauri::command(async)]
fn delete_drill(state: AppState, id: DrillId) -> ApiResult<()> {
    with(state, |app| app.delete_drill(id))
}
#[tauri::command(async)]
fn struggles_to_review(state: AppState, project: ProjectId) -> ApiResult<Vec<StruggleView>> {
    with(state, |app| app.struggles_to_review(project))
}
#[tauri::command(async)]
fn review_struggle(state: AppState, id: StruggleId, choice: ReviewChoice) -> ApiResult<StruggleView> {
    with(state, |app| app.review_struggle(id, choice, today()))
}
#[tauri::command(async)]
fn issues(state: AppState) -> ApiResult<Vec<IssueView>> {
    with(state, |app| app.issues())
}
#[tauri::command(async)]
fn known_drill(state: AppState, issue: String) -> ApiResult<Option<DrillView>> {
    with(state, |app| app.known_drill(&issue))
}
#[tauri::command(async)]
fn drill(state: AppState, id: DrillId) -> ApiResult<DrillView> {
    with(state, |app| app.drill_view(id))
}
#[tauri::command(async)]
fn drills_due(state: AppState) -> ApiResult<Vec<DrillView>> {
    with(state, |app| app.drills_due(today()))
}
#[tauri::command(async)]
fn rate_drill(state: AppState, id: DrillId, rating: DrillRating, seconds: u32, note: String) -> ApiResult<DrillView> {
    with(state, |app| app.rate_drill(id, rating, seconds, &note, today()))
}
#[tauri::command(async)]
fn move_drill(state: AppState, id: DrillId, day: i64) -> ApiResult<DrillView> {
    with(state, |app| app.move_drill(id, day, today()))
}
#[tauri::command(async)]
fn quiz_schedule(state: AppState) -> ApiResult<Schedule> {
    with(state, |app| app.quiz_schedule())
}
#[tauri::command(async)]
fn set_quiz_schedule(state: AppState, schedule: Schedule) -> ApiResult<()> {
    with(state, |app| app.set_quiz_schedule(schedule))
}
#[tauri::command(async)]
fn reset_quiz_schedule(state: AppState) -> ApiResult<Schedule> {
    with(state, |app| app.reset_quiz_schedule())
}
#[tauri::command(async)]
fn topic_quizzes(state: AppState) -> ApiResult<Vec<TopicQuizView>> {
    with(state, |app| app.topic_quizzes(today()))
}
#[tauri::command(async)]
fn calendar_month(state: AppState, from: i64, to: i64) -> ApiResult<Vec<CalendarDay>> {
    with(state, |app| app.calendar_month(from, to, today()))
}
#[tauri::command(async)]
fn calendar_day(state: AppState, day: i64) -> ApiResult<DayView> {
    with(state, |app| app.calendar_day(day, today()))
}
#[tauri::command(async)]
fn due_today(state: AppState) -> ApiResult<DueToday> {
    with(state, |app| app.due_today(today()))
}

#[tauri::command(async)]
fn quiz_queue(state: AppState) -> ApiResult<QuizQueue> {
    with(state, |app| app.quiz_queue(today()))
}
#[tauri::command(async)]
fn celebrations(state: AppState) -> ApiResult<Option<String>> {
    with(state, |app| app.celebrations())
}
#[tauri::command(async)]
fn set_celebrations(state: AppState, json: String) -> ApiResult<()> {
    with(state, |app| app.set_celebrations(json))
}
#[tauri::command(async)]
fn reset_celebrations(state: AppState) -> ApiResult<()> {
    with(state, |app| app.reset_celebrations())
}
#[tauri::command(async)]
fn quizzes_a_day(state: AppState) -> ApiResult<usize> {
    with(state, |app| app.quizzes_a_day())
}
#[tauri::command(async)]
fn set_quizzes_a_day(state: AppState, count: usize) -> ApiResult<()> {
    with(state, |app| app.set_quizzes_a_day(count))
}

// ---------- Dates on the calendar (R130 to R137) ----------

#[tauri::command(async)]
fn dates(state: AppState) -> ApiResult<Vec<DateView>> {
    with(state, |app| app.dates(today()))
}
#[tauri::command(async)]
fn add_date(state: AppState, date: DateSave) -> ApiResult<DateId> {
    with(state, |app| app.add_date(date))
}
#[tauri::command(async)]
fn update_date(state: AppState, id: DateId, date: DateSave) -> ApiResult<()> {
    with(state, |app| app.update_date(id, date))
}
#[tauri::command(async)]
fn delete_date(state: AppState, id: DateId) -> ApiResult<()> {
    with(state, |app| app.delete_date(id))
}
#[tauri::command(async)]
fn preview_date(state: AppState, id: Option<DateId>, date: DateSave) -> ApiResult<DatePreview> {
    with(state, |app| app.preview_date(id, date, today()))
}
#[tauri::command(async)]
fn date_panel(state: AppState, id: DateId) -> ApiResult<DatePanel> {
    with(state, |app| app.date_panel(id, today()))
}

// ---------- Backups (R101 to R108) ----------

#[tauri::command(async)]
fn backup_status(state: AppState) -> ApiResult<BackupStatus> {
    with(state, |app| app.backup_status())
}
#[tauri::command(async)]
fn backups(state: AppState) -> ApiResult<Vec<BackupInfo>> {
    with(state, |app| app.backups())
}
#[tauri::command(async)]
fn back_up_now(state: AppState) -> ApiResult<BackupInfo> {
    with(state, |app| app.back_up_now(clock()))
}
#[tauri::command(async)]
fn daily_backup(state: AppState) -> ApiResult<Option<BackupInfo>> {
    with(state, |app| app.daily_backup(clock()))
}
#[tauri::command(async)]
fn restore_preview(state: AppState, name: String) -> ApiResult<RestorePreview> {
    with(state, |app| app.restore_preview(&name))
}
#[tauri::command(async)]
fn restore_backup(state: AppState, name: String) -> ApiResult<BackupInfo> {
    with(state, |app| app.restore_backup(&name, clock()))
}
// ---------- Export and import (R112 to R118) ----------

#[tauri::command(async)]
fn export_summary(state: AppState, request: ExportRequest) -> ApiResult<ExportSummary> {
    with(state, |app| app.export_summary(&request, today()))
}
/// The desktop app saves exports to Downloads and says where.
#[tauri::command(async)]
fn export_file(handle: tauri::AppHandle, state: AppState, request: ExportRequest) -> ApiResult<ExportFile> {
    let (name, bytes) = with(state, |app| app.export(&request, today()))?;
    // The desktop's Downloads folder, or ~/Downloads when it doesn't name one.
    let folder = handle
        .path()
        .download_dir()
        .or_else(|_| handle.path().home_dir().map(|home| home.join("Downloads")))
        .map_err(|_| ApiError { message: "couldn't find your Downloads folder".into() })?;
    std::fs::create_dir_all(&folder).map_err(|error| ApiError { message: format!("couldn't make {}: {error}", folder.display()) })?;
    let path = study_api::transfer::free_path(&folder, &name);
    std::fs::write(&path, bytes).map_err(|error| ApiError { message: format!("couldn't save {}: {error}", path.display()) })?;
    Ok(ExportFile { name, path: Some(path.display().to_string()), data: None })
}
#[tauri::command(async)]
fn import_preview(state: AppState, name: String, data: String) -> ApiResult<ImportPreview> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD.decode(data).map_err(|_| ApiError { message: "that file couldn't be read, try picking it again".into() })?;
    with(state, |app| app.import_preview(&bytes, &name))
}
#[tauri::command(async)]
fn import_apply(state: AppState, choice: ImportChoice) -> ApiResult<ImportResult> {
    with(state, |app| app.import_apply(choice, clock()))
}
#[tauri::command(async)]
fn cancel_import(state: AppState) -> ApiResult<()> {
    with(state, |app| {
        app.cancel_import();
        Ok(())
    })
}
// ---------- import-export.feature: Anki, spreadsheets and the rest (R171 to R178) ----------

fn decoded(data: &str) -> ApiResult<Vec<u8>> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.decode(data).map_err(|_| ApiError { message: "that file couldn't be read, try picking it again".into() })
}

/// Set while an import runs, so Stop can reach it without waiting for the app.
#[derive(Default)]
struct ImportStop(std::sync::Arc<std::sync::atomic::AtomicBool>);

/// A long import runs off the window's thread, telling the window how it's going.
async fn importing<T: Send + 'static>(handle: tauri::AppHandle, work: impl FnOnce(&mut App) -> ApiResult<T> + Send + 'static) -> ApiResult<T> {
    tauri::async_runtime::spawn_blocking(move || {
        let stop = handle.state::<ImportStop>().0.clone();
        stop.store(false, std::sync::atomic::Ordering::SeqCst);
        let state = handle.state::<Mutex<App>>();
        let mut app = study_api::locked(&state);
        let reporter = handle.clone();
        app.set_progress(Some(study_api::Progress {
            report: std::sync::Arc::new(move |what: &str, done, total| {
                let _ = reporter.emit("import-progress", serde_json::json!({ "what": what, "done": done, "total": total }));
            }),
            stop,
        }));
        let result = work(&mut app);
        app.set_progress(None);
        result
    })
    .await
    .map_err(|error| ApiError { message: format!("the import stopped unexpectedly: {error}") })?
}

#[tauri::command]
async fn anki_preview(handle: tauri::AppHandle, name: String, data: String) -> ApiResult<study_api::anki::AnkiPreview> {
    let bytes = decoded(&data)?;
    importing(handle, move |app| app.anki_preview(&bytes, &name)).await
}
#[tauri::command]
async fn anki_apply(handle: tauri::AppHandle, choice: study_api::anki::AnkiChoice) -> ApiResult<ImportResult> {
    importing(handle, move |app| app.anki_apply(choice, clock())).await
}
#[tauri::command]
async fn items_preview(handle: tauri::AppHandle, name: String, data: String, mapping: Option<study_api::formats::CsvMapping>) -> ApiResult<study_api::formats::ItemsPreview> {
    let bytes = decoded(&data)?;
    importing(handle, move |app| app.items_preview(&bytes, &name, mapping)).await
}
#[tauri::command]
async fn items_apply(handle: tauri::AppHandle, choice: study_api::formats::ItemsChoice) -> ApiResult<ImportResult> {
    importing(handle, move |app| app.items_apply(choice, clock())).await
}
#[tauri::command(async)]
fn stop_import(stop: State<ImportStop>) {
    stop.0.store(true, std::sync::atomic::Ordering::SeqCst);
}
#[tauri::command(async)]
fn last_import(state: AppState) -> ApiResult<Option<study_api::transfer::LastImport>> {
    with(state, |app| app.last_import())
}
#[tauri::command(async)]
fn undo_last_import(state: AppState) -> ApiResult<BackupInfo> {
    with(state, |app| app.undo_last_import(clock()))
}
/// "Show in folder" after an export.
#[tauri::command(async)]
fn show_in_folder(path: String) -> ApiResult<()> {
    tauri_plugin_opener::reveal_item_in_dir(&path).map_err(|error| ApiError { message: format!("couldn't open the folder: {error}") })
}

#[derive(serde::Serialize)]
struct PickedFile {
    name: String,
    data: String,
}

/// A file dropped on the window, or opened with the app, read for importing.
#[tauri::command(async)]
fn read_file_at(path: String) -> ApiResult<PickedFile> {
    use base64::Engine;
    let path = std::path::PathBuf::from(path);
    let bytes = std::fs::read(&path).map_err(|error| ApiError { message: format!("couldn't read {}: {error}", path.display()) })?;
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
    Ok(PickedFile { name, data: base64::engine::general_purpose::STANDARD.encode(bytes) })
}

/// The file the app was opened with (double-clicking a .studyapp), once.
#[derive(Default)]
struct OpenedWith(Mutex<Option<String>>);

#[tauri::command(async)]
fn take_opened_file(opened: State<OpenedWith>) -> Option<String> {
    opened.0.lock().ok().and_then(|mut path| path.take())
}

/// A file named on the command line (the desktop passes the file that was opened).
fn file_argument(args: &[String]) -> Option<String> {
    args.iter().skip(1).find(|arg| !arg.starts_with('-') && std::path::Path::new(arg).is_file()).cloned()
}

#[tauri::command(async)]
fn set_backup_settings(state: AppState, settings: BackupSettings) -> ApiResult<BackupStatus> {
    with(state, |app| app.set_backup_settings(settings, clock()))
}

#[tauri::command(async)]
fn sync_status(state: AppState) -> ApiResult<study_api::sync::SyncStatus> {
    with(state, |app| app.sync_status(clock()))
}
#[tauri::command(async)]
fn sync_now(state: AppState, auto: bool) -> ApiResult<study_api::sync::SyncResult> {
    with(state, |app| app.sync_now(auto, clock()))
}
#[tauri::command(async)]
fn sync_setup(state: AppState, setup: study_api::sync::SyncSetup) -> ApiResult<study_api::sync::SyncResult> {
    with(state, |app| app.sync_setup(setup, clock()))
}
#[tauri::command(async)]
fn sync_rename(state: AppState, name: String) -> ApiResult<study_api::sync::SyncStatus> {
    with(state, |app| {
        app.sync_rename(&name)?;
        app.sync_status(clock())
    })
}
#[tauri::command(async)]
fn sync_off(state: AppState) -> ApiResult<study_api::sync::SyncStatus> {
    with(state, |app| app.sync_off())
}
#[tauri::command(async)]
fn sync_resume(state: AppState) -> ApiResult<study_api::sync::SyncResult> {
    with(state, |app| app.sync_resume(clock()))
}
#[tauri::command(async)]
fn sync_to_check(state: AppState) -> ApiResult<Vec<study_api::sync::ToCheck>> {
    with(state, |app| app.sync_to_check())
}
#[tauri::command(async)]
fn sync_settle(state: AppState, n: i64, other: bool) -> ApiResult<Vec<study_api::sync::ToCheck>> {
    with(state, |app| app.sync_settle(n, other, clock()))
}

pub fn run() {
    // R227: a portable copy keeps everything in `data` beside it, the WebView's storage included.
    let portable = portable::here();
    #[cfg(windows)]
    if let Some(dir) = &portable {
        // Before any WebView exists, so nothing has read it yet.
        unsafe { std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", dir.join("webview")) };
    }
    let updates = updates::Updates::with_feed(std::env::var(updates::FEED_OVERRIDE).ok());
    // The updater can only run the installer, so a portable copy never offers updates.
    let updates = match &portable {
        Some(dir) => updates.managed_by(dir.with_file_name(portable::MARKER)),
        None => updates,
    };
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            // A second launch (double-clicking a .studyapp) hands its file to this window.
            if let Some(path) = file_argument(&args) {
                let _ = app.emit("open-file", path);
            }
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .manage(ImportStop::default())
        .manage(OpenedWith(Mutex::new(file_argument(&std::env::args().collect::<Vec<_>>()))))
        .manage(updates)
        .on_window_event(|window, event| {
            let tauri::WindowEvent::CloseRequested { api, .. } = event else { return };
            // R121: the last sync happens as the app closes. The window hides at once, the
            // sync runs, then it closes for real. A sync stuck on the network gives up after
            // 15 seconds: the changes are safe here and go up next time the app opens.
            if !SYNCED_ON_CLOSE.swap(true, std::sync::atomic::Ordering::SeqCst) {
                api.prevent_close();
                let _ = window.hide();
                let handle = window.app_handle().clone();
                let label = window.label().to_string();
                let (done, finished) = std::sync::mpsc::channel::<()>();
                let syncing = handle.clone();
                std::thread::spawn(move || {
                    if let Some(state) = syncing.try_state::<Mutex<App>>() {
                        let mut app = study_api::locked(&state);
                        if let Err(error) = app.sync_now(true, clock()) {
                            eprintln!("couldn't sync on closing: {}", error.message);
                        }
                    }
                    let _ = done.send(());
                });
                std::thread::spawn(move || {
                    let _ = finished.recv_timeout(std::time::Duration::from_secs(15));
                    if let Some(window) = handle.get_webview_window(&label) {
                        let _ = window.close();
                    }
                });
                return;
            }
            // Auto update installs a ready update as the app closes (R166).
            if updates::on_close(window.app_handle()) {
                api.prevent_close();
            }
        })
        .setup(move |handle| {
            let dir = match portable.clone() {
                Some(dir) => dir,
                None => handle.path().app_data_dir()?,
            };
            std::fs::create_dir_all(&dir)?;
            let database = dir.join("study.sqlite");
            let backups = dir.join("backups");
            // An update that upgrades the database copies it first (R102).
            study_api::backup::before_update(&database, &backups, clock()).map_err(|error| error.message)?;
            let store = Store::open(&database).map_err(|error| error.to_string())?;
            let mut app = App::new(store);
            app.set_backups(backups);
            app.set_sync_home(&dir);
            app.set_cloud_home(&dir);
            if let Err(error) = app.daily_backup(clock()) {
                eprintln!("couldn't make today's backup: {}", error.message);
            }
            handle.manage(Mutex::new(app));
            if std::env::args().any(|arg| arg == "--update-now") {
                updates::run_headless(handle.handle().clone());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            fetch_page,
            cloud_status,
            cloud_request_code,
            cloud_verify_code,
            cloud_verify_two_step,
            cloud_two_step_confirm,
            cloud_two_step_off,
            cloud_sign_out,
            cloud_sign_out_others,
            cloud_keep,
            cloud_signed_in,
            cloud_delete_account,
            cloud_set_images,
            cloud_two_step_start,
            images_allowed,
            fetch_record,
            open_in_browser,
            app_version,
            update_set_auto,
            update_check,
            update_download,
            update_install,
            slides_to_pdf,
            backup_status,
            backups,
            back_up_now,
            daily_backup,
            restore_preview,
            restore_backup,
            set_backup_settings,
            export_summary,
            export_file,
            import_preview,
            import_apply,
            cancel_import,
            sync_status,
            sync_now,
            sync_setup,
            sync_rename,
            sync_off,
            sync_resume,
            sync_to_check,
            sync_settle,
            projects,
            create_project,
            delete_project,
            project,
            start_project_session,
            end_project_session,
            log_struggle,
            delete_struggle,
            rename_issue,
            update_struggle,
            delete_issue,
            update_drill,
            delete_drill,
            struggles_to_review,
            review_struggle,
            issues,
            known_drill,
            drill,
            drills_due,
            rate_drill,
            move_drill,
            quiz_schedule,
            set_quiz_schedule,
            reset_quiz_schedule,
            topic_quizzes,
            calendar_month,
            calendar_day,
            due_today,
            quiz_queue,
            quizzes_a_day,
            celebrations,
            set_celebrations,
            reset_celebrations,
            set_quizzes_a_day,
            dates,
            add_date,
            update_date,
            delete_date,
            preview_date,
            date_panel,
            cards_home,
            cards_due_count,
            topic_cards,
            browse_cards,
            note_view,
            save_note,
            delete_note,
            archive_card,
            start_review,
            review_plan,
            current_card,
            grade_card,
            undo_card,
            redo_card,
            appearance,
            set_appearance,
            memory_notes,
            set_memory_notes,
            leave_review,
            set_aside_in_review,
            restore_in_review,
            card_suggestions,
            dismiss_suggestion,
            card_settings,
            set_card_settings,
            reset_card_settings,
            fit_scheduler,
            recall_list,
            recall_due_count,
            create_checklist,
            delete_checklist,
            checklist,
            save_points,
            recall_candidates,
            add_from_items,
            preview_check,
            finish_check,
            recall_history,
            recall_schedule,
            set_recall_schedule,
            reset_recall_schedule,
            modules,
            create_module,
            delete_module,
            rename_module,
            rename_topic,
            update_project,
            update_source,
            delete_source,
            topics,
            create_topic,
            move_topic,
            create_submodule,
            move_module,
            module_delete_preview,
            delete_module_with,
            default_module,
            module_tree,
            topics_under,
            link_related,
            unlink_related,
            related_topics,
            query_search,
            set_topic_tags,
            delete_topic,
            save_question,
            update_question,
            question,
            questions_in,
            delete_question,
            add_image,
            paste_image,
            anki_preview,
            anki_apply,
            items_preview,
            items_apply,
            stop_import,
            last_import,
            undo_last_import,
            show_in_folder,
            read_file_at,
            take_opened_file,
            add_image_files,
            image,
            add_source,
            sources,
            start_quiz,
            current_question,
            toggle_flag,
            answer,
            question_timed_out,
            answer_text,
            overrule_answer,
            flag_answer,
            overrule_result,
            try_short_answer,
            total_timed_out,
            quit_quiz,
            go_to_question,
            finish_quiz,
            refresh_quiz_question,
            retry,
            results,
            give_reason,
            history,
            overview,
            today_day,
            search
        ])
        .run(tauri::generate_context!())
        .expect("error while running Shudhana");
}
