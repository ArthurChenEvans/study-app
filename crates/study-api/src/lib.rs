//! Everything the Study App's Tauri commands do, as plain functions over `App`.
//! The Tauri crate only forwards to these, so all behaviour is tested here.
//!
//! Security rule: a `QuizView` never says which options are correct. Correct answers
//! only leave the backend in study-mode feedback after answering, and in results.

pub mod anki;
pub mod appearance;
pub use appearance::Appearance;
pub mod memory;
pub use memory::MemoryNotes;
pub mod anki_export;
pub mod backup;
pub mod calendar;
pub mod cloud;
pub mod cards;
pub mod convert;
pub mod dates;
pub mod formats;
pub mod markup;
pub mod practice;
pub mod recall;
pub mod seed;
pub mod seed_large;
pub mod sync;
pub mod transfer;
pub mod tree;
#[cfg(not(target_arch = "wasm32"))]
pub mod web;

use rand::SeedableRng;
use rand::rngs::StdRng;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use study_core::assembly::QuestionTypes;
use study_core::assembly::{
    Amount, Difficulty, Mode, Order, Pick, PoolEntry, QuizSettings, assemble,
};
use study_core::short::{Check, Marking, ShortAnswer, mark};
use study_core::attempt::{Attempt, AutoReason, Outcome, Status};
use study_core::bibliography::SourceFields;
use study_core::image::{ImageId, check_image};
use study_core::progress::{Overview, overview};
use study_core::question::{
    AnswerKind, AnswerOption, Citation, Question, QuestionDraft, QuestionId, SourceId, TopicId,
};
use study_core::results::{GivenReason, Summary, review_order, summarise};
use study_store::search::{Hit, SearchQuery};
use study_store::{AttemptId, HistoryRow, ModuleId, ModuleRow, SourceRow, Store, TopicRow};

/// What the frontend gets when something goes wrong: a message it can show as is.
#[derive(Debug, Error, Serialize)]
#[error("{message}")]
pub struct ApiError {
    pub message: String,
}

impl ApiError {
    pub fn new(message: impl ToString) -> Self {
        Self {
            message: message.to_string(),
        }
    }
}

macro_rules! from_error {
    ($($error:ty),*) => { $(impl From<$error> for ApiError { fn from(error: $error) -> Self { Self::new(error) } })* };
}
from_error!(
    study_store::StoreError,
    study_core::tree::TreeError,
    study_core::question::QuestionError,
    study_core::assembly::AssemblyError,
    study_core::attempt::AttemptError,
    study_core::results::ReasonError,
    study_core::image::ImageError,
    study_core::recall::RecallError,
    study_core::cards::CardError,
    study_core::cards::SchedulerError
);

pub type ApiResult<T> = Result<T, ApiError>;

// ---------- Inputs ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptionInput {
    pub text: String,
    pub correct: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CitationInput {
    pub source: SourceId,
    pub location: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestionInput {
    pub topic: TopicId,
    pub text: String,
    pub multiple: bool,
    pub options: Vec<OptionInput>,
    pub explanation: String,
    pub tags: Vec<String>,
    pub citations: Vec<CitationInput>,
    /// Set for a short answer question (R78). Options are then ignored.
    #[serde(default)]
    pub short: Option<ShortAnswer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuizSetupInput {
    pub topics: Vec<TopicId>,
    /// None means all questions.
    pub count: Option<usize>,
    pub even: bool,
    pub shuffle_questions: bool,
    pub shuffle_options: bool,
    pub exam: bool,
    pub total_minutes: Option<u64>,
    pub per_question_seconds: Option<u64>,
    pub easy: bool,
    /// R85: both, only MCQs or only short answers.
    #[serde(default)]
    pub types: QuestionTypes,
}

// ---------- Views ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShownOption {
    /// The option's original index: send this back when answering.
    pub index: usize,
    pub text: String,
}

/// The question being asked. Deliberately has no field saying what's correct.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuizView {
    pub position: usize,
    /// The asked question's place in the quiz from 0, for moving to it or editing it.
    pub index: usize,
    /// The question in the bank, for editing it mid-quiz.
    pub question: QuestionId,
    /// Exam mode without a per-question timer: move freely and change answers until finishing.
    pub can_move: bool,
    pub answered: usize,
    /// The answer already given to this question, when coming back to it.
    pub picked: Vec<usize>,
    pub typed: Option<String>,
    pub total: usize,
    pub exam: bool,
    pub topic: TopicId,
    pub text: String,
    pub options: Vec<ShownOption>,
    pub multiple: bool,
    /// A short answer question: type the answer instead of picking (R83).
    pub short: bool,
    pub answers_to_pick: Option<usize>,
    pub flagged: bool,
    pub total_seconds: Option<u64>,
    pub per_question_seconds: Option<u64>,
    /// Results so far for the progress track: only filled in study mode.
    pub track: Vec<TrackCell>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackCell {
    RightSure,
    RightGuessed,
    Wrong,
    Answered,
    Current,
    Upcoming,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Feedback {
    /// Which asked question this is, for overruling it (R84).
    pub index: usize,
    pub right: bool,
    pub auto_reason: Option<AutoReason>,
    pub correct: Vec<usize>,
    pub explanation: String,
    pub citations: Vec<Citation>,
    pub short: Option<ShortFeedback>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Next {
    Question(QuizView),
    Finished(AttemptId),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerResult {
    /// Study mode only.
    pub feedback: Option<Feedback>,
    pub next: Next,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReviewStatus {
    Right,
    RightGuessed,
    Wrong,
    Unanswered,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewItem {
    pub index: usize,
    pub topic: TopicId,
    pub text: String,
    pub options: Vec<String>,
    pub picked: Vec<usize>,
    pub correct: Vec<usize>,
    pub explanation: String,
    pub status: ReviewStatus,
    pub auto_reason: Option<AutoReason>,
    pub reason: Option<GivenReason>,
    /// Short answer only: what was written and how it was marked.
    pub short: Option<ShortFeedback>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultsView {
    pub attempt: AttemptId,
    pub status: Status,
    pub exam: bool,
    pub summary: Summary,
    pub review: Vec<ReviewItem>,
    pub to_prompt: Vec<usize>,
    pub retry_count: usize,
    /// Where this quiz moved each topic's quiz schedule (R97). Empty for retries and quits.
    pub moves: Vec<practice::MoveView>,
}

/// What a typed answer was and how it was marked (R83, R84).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortFeedback {
    pub typed: String,
    /// The app's own verdict. With `overruled` set, the outcome is the opposite.
    pub marking: Marking,
    /// The model answer, or the first accepted answer.
    pub shown_answer: String,
    pub also_accepted: Vec<String>,
    pub overruled: bool,
}

fn short_feedback(asked: &study_core::attempt::Asked) -> Option<ShortFeedback> {
    let short = asked.snapshot.short()?;
    Some(ShortFeedback {
        typed: asked.typed.clone()?,
        marking: asked.marking.clone()?,
        shown_answer: short.shown_answer(),
        also_accepted: short.also_accepted(),
        overruled: asked.overruled,
    })
}

/// R82: how an answer would be marked, for "Try an answer" in the editor. Nothing is saved.
pub fn try_short_answer(check: &Check, typed: &str) -> Marking {
    mark(check, typed)
}

// ---------- The app ----------

pub struct App {
    store: Store,
    rng: StdRng,
    /// Shuffles card review sessions. Kept apart from `rng` so seeded data stays the same.
    card_rng: StdRng,
    active: Option<Attempt>,
    card_session: Option<cards::CardSession>,
    backups: Option<backup::Backups>,
    pending_import: Option<transfer::PendingImport>,
    pending_anki: Option<(String, anki::Package)>,
    pending_items: Option<formats::PendingItems>,
    progress: Option<Progress>,
    sync: sync::Sync,
    cloud: cloud::Cloud,
}

/// Reports how a long import is going ("Notes", done, total), and says whether to stop.
/// Set by the desktop app around an import so the window can show progress and Stop.
#[derive(Clone)]
pub struct Progress {
    pub report: std::sync::Arc<dyn Fn(&str, usize, usize) + Send + Sync>,
    pub stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl App {
    pub fn set_progress(&mut self, progress: Option<Progress>) {
        self.progress = progress;
    }

    /// Reports progress every so often, and stops the import (adding nothing) if asked to.
    pub(crate) fn step(&self, what: &str, done: usize, total: usize) -> ApiResult<()> {
        if let Some(progress) = &self.progress {
            if progress.stop.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(ApiError::new("stopped, so nothing was imported"));
            }
            if done == total || done % 100 == 0 {
                (progress.report)(what, done, total);
            }
        }
        Ok(())
    }
}

/// No quiz timer runs longer than a week. Keeps the arithmetic on timers from overflowing.
const MAX_TIMER_SECONDS: u64 = 7 * 24 * 60 * 60;

/// The furthest day the app accepts for anything put on the calendar: 1 January 2300.
/// Day numbers count from 1 January 1970.
pub const LAST_DAY: i64 = 120_529;

/// Refuses a day no one means (before 1970 or centuries away), which would otherwise
/// overflow date arithmetic further on.
pub(crate) fn check_day(day: i64) -> ApiResult<i64> {
    if (0..=LAST_DAY).contains(&day) { Ok(day) } else { Err(ApiError::new("pick a date between 1970 and 2300")) }
}

/// The app behind its lock, for the shells' commands. If an earlier command panicked while
/// holding the lock, Rust marks it poisoned and `lock()` fails from then on, which used to
/// leave every later command failing until a restart. Everything saved is in SQLite, where
/// a half-done change was rolled back, so carrying on is safe.
pub fn locked(state: &std::sync::Mutex<App>) -> std::sync::MutexGuard<'_, App> {
    state.lock().unwrap_or_else(|poisoned| {
        state.clear_poison();
        poisoned.into_inner()
    })
}

#[cfg(feature = "trace")]
impl App {
    /// The store itself, for the performance tests to trace statements and read query plans.
    pub fn store_mut(&mut self) -> &mut Store {
        &mut self.store
    }

    /// The read-back check an import, a sync that brought changes and a restore run, so
    /// the performance tests can time it.
    pub fn check_data(&self, today: i64) -> Option<String> {
        self.data_problem(today)
    }
}

impl App {
    /// R211: the whole database as bytes, for the phone to keep in the browser.
    pub fn database_bytes(&mut self) -> ApiResult<Vec<u8>> {
        Ok(self.store.to_bytes()?)
    }

    pub fn new(store: Store) -> Self {
        let active = running_quiz(&store);
        Self {
            store,
            rng: StdRng::from_os_rng(),
            card_rng: StdRng::from_os_rng(),
            active,
            card_session: None,
            backups: None,
            pending_import: None,
            pending_anki: None,
            pending_items: None,
            progress: None,
            sync: sync::Sync::default(),
            cloud: cloud::Cloud::default(),
        }
    }

    /// Deterministic shuffles, for tests.
    pub fn with_seed(store: Store, seed: u64) -> Self {
        let active = running_quiz(&store);
        Self {
            store,
            rng: StdRng::seed_from_u64(seed),
            card_rng: StdRng::seed_from_u64(seed ^ 0x5EED),
            active,
            card_session: None,
            backups: None,
            pending_import: None,
            pending_anki: None,
            pending_items: None,
            progress: None,
            sync: sync::Sync::default(),
            cloud: cloud::Cloud::default(),
        }
    }

    // ---------- Topics and modules ----------

    pub fn modules(&self) -> ApiResult<Vec<ModuleRow>> {
        Ok(self.store.modules()?)
    }

    pub fn create_module(&mut self, name: &str) -> ApiResult<ModuleId> {
        Ok(self
            .store
            .create_module(required(name, "give the module a name")?)?)
    }

    /// R185
    pub fn rename_module(&mut self, module: ModuleId, name: &str) -> ApiResult<()> {
        Ok(self.store.rename_module(module, required(name, "give the module a name")?)?)
    }

    /// R185
    pub fn rename_topic(&mut self, topic: TopicId, name: &str) -> ApiResult<()> {
        Ok(self.store.rename_topic(topic, required(name, "give the topic a name")?)?)
    }

    pub fn delete_module(&mut self, module: ModuleId) -> ApiResult<()> {
        Ok(self.store.delete_module(module)?)
    }

    pub fn topics(&self) -> ApiResult<Vec<TopicRow>> {
        Ok(self.store.topics()?)
    }

    pub fn create_topic(&mut self, name: &str, module: Option<ModuleId>) -> ApiResult<TopicId> {
        Ok(self
            .store
            .create_topic(required(name, "give the topic a name")?, module)?)
    }

    pub fn move_topic(&mut self, topic: TopicId, module: Option<ModuleId>) -> ApiResult<()> {
        Ok(self.store.move_topic(topic, module)?)
    }

    pub fn set_topic_tags(&mut self, topic: TopicId, tags: Vec<String>) -> ApiResult<()> {
        let tags: Vec<&str> = tags.iter().map(String::as_str).collect();
        Ok(self.store.set_topic_tags(topic, &tags)?)
    }

    pub fn delete_topic(&mut self, topic: TopicId) -> ApiResult<()> {
        Ok(self.store.delete_topic(topic)?)
    }

    // ---------- Questions ----------

    pub fn save_question(&mut self, input: QuestionInput) -> ApiResult<QuestionId> {
        Ok(self.store.save_question(&to_question(input)?)?)
    }

    pub fn update_question(&mut self, id: QuestionId, input: QuestionInput) -> ApiResult<()> {
        Ok(self.store.update_question(id, &to_question(input)?)?)
    }

    pub fn question(&self, id: QuestionId) -> ApiResult<QuestionInput> {
        let question = self.store.question(id)?;
        Ok(QuestionInput {
            topic: question.topic(),
            text: question.text().into(),
            multiple: question.kind() == AnswerKind::Multiple,
            options: question
                .options()
                .iter()
                .map(|option| OptionInput {
                    text: option.text.clone(),
                    correct: option.correct,
                })
                .collect(),
            explanation: question.explanation().into(),
            tags: question.tags().to_vec(),
            citations: question
                .citations()
                .iter()
                .map(|citation| CitationInput {
                    source: citation.source,
                    location: citation.location.clone(),
                })
                .collect(),
            short: question.short().cloned(),
        })
    }

    pub fn questions_in(&self, topic: TopicId) -> ApiResult<Vec<(QuestionId, String)>> {
        Ok(self
            .store
            .questions_in(&[topic])?
            .into_iter()
            .map(|(id, question)| (id, question.text().to_string()))
            .collect())
    }

    pub fn delete_question(&mut self, id: QuestionId) -> ApiResult<()> {
        Ok(self.store.delete_question(id)?)
    }

    // ---------- Bibliography ----------

    /// R7: a pasted or picked image. Returns the id the Markdown points at (image:<id>).
    pub fn add_image(&mut self, bytes: &[u8]) -> ApiResult<ImageId> {
        // R210: with an account, images are only added while the admin allows it.
        if !self.images_allowed() {
            return Err(ApiError::new(cloud::IMAGES_OFF));
        }
        let format = check_image(bytes)?;
        Ok(self.store.save_image(format, bytes)?)
    }

    pub fn image(&self, id: ImageId) -> ApiResult<Vec<u8>> {
        Ok(self.store.image(id)?.1)
    }

    pub fn add_source(&mut self, fields: SourceFields) -> ApiResult<SourceId> {
        required(&fields.title, "give the source a title")?;
        Ok(self.store.add_source(&fields)?)
    }

    pub fn update_source(&mut self, id: SourceId, fields: SourceFields) -> ApiResult<()> {
        required(&fields.title, "give the source a title")?;
        Ok(self.store.update_source(id, &fields)?)
    }

    /// Returns how many questions cited the source.
    pub fn delete_source(&mut self, id: SourceId) -> ApiResult<usize> {
        Ok(self.store.delete_source(id)?)
    }

    pub fn sources(&self) -> ApiResult<Vec<SourceRow>> {
        Ok(self.store.sources()?)
    }

    // ---------- Quiz ----------

    pub fn start_quiz(&mut self, setup: QuizSetupInput) -> ApiResult<QuizView> {
        // A topic named twice is still one topic (and a list of thousands mustn't stall).
        let mut topics = setup.topics;
        let mut seen = std::collections::HashSet::new();
        topics.retain(|topic| seen.insert(*topic));
        let settings = QuizSettings {
            topics,
            amount: setup.count.map_or(Amount::All, Amount::Count),
            pick: if setup.even { Pick::Even } else { Pick::Random },
            question_order: if setup.shuffle_questions {
                Order::Shuffle
            } else {
                Order::Keep
            },
            option_order: if setup.shuffle_options {
                Order::Shuffle
            } else {
                Order::Keep
            },
            mode: if setup.exam { Mode::Exam } else { Mode::Study },
            total_timer: setup
                .total_minutes
                .map(|minutes| minutes.checked_mul(60).filter(|seconds| *seconds <= MAX_TIMER_SECONDS).map(std::time::Duration::from_secs).ok_or_else(|| ApiError::new("that timer is longer than a week, pick a shorter one")))
                .transpose()?,
            per_question_timer: setup
                .per_question_seconds
                .map(|seconds| if seconds <= MAX_TIMER_SECONDS { Ok(std::time::Duration::from_secs(seconds)) } else { Err(ApiError::new("that timer is longer than a week, pick a shorter one")) })
                .transpose()?,
            difficulty: if setup.easy {
                Difficulty::Easy
            } else {
                Difficulty::Hard
            },
            types: setup.types,
        };
        let questions = self.store.questions_in(&settings.topics)?;
        let pool: Vec<PoolEntry> = questions
            .iter()
            .map(|(id, question)| PoolEntry { id: *id, question })
            .collect();
        let items = assemble(&pool, &settings, &mut self.rng)?;
        let lookup = |id: QuestionId| {
            questions
                .iter()
                .find(|(qid, _)| *qid == id)
                .map(|(_, q)| q.clone())
                .expect("assembled from this pool")
        };
        self.active = Some(Attempt::start(settings, items, lookup));
        self.keep_running()?;
        self.current_question()
    }

    pub fn current_question(&self) -> ApiResult<QuizView> {
        let attempt = self
            .active
            .as_ref()
            .ok_or_else(|| ApiError::new("no quiz is running"))?;
        view_of(attempt).ok_or_else(|| ApiError::new("no quiz is running"))
    }

    /// Exam mode: jump to any question to answer it or change the answer.
    pub fn go_to_question(&mut self, index: usize) -> ApiResult<QuizView> {
        self.active_mut()?.go_to(index)?;
        self.keep_running()?;
        self.current_question()
    }

    /// Exam mode: done, mark it and save it. Questions left blank count as unanswered.
    pub fn finish_quiz(&mut self, today: i64) -> ApiResult<AttemptId> {
        self.active_mut()?.finish()?;
        self.save_active(today)
    }

    /// After editing a question mid-quiz: shows the new version, marking any answer again.
    pub fn refresh_quiz_question(&mut self, index: usize) -> ApiResult<QuizView> {
        let attempt = self.active.as_ref().ok_or_else(|| ApiError::new("no quiz is running"))?;
        let asked = attempt.asked().get(index).ok_or_else(|| ApiError::new("that question isn't in this quiz"))?;
        let shuffle = attempt.settings().option_order == study_core::assembly::Order::Shuffle;
        // A question deleted since stays as it was asked.
        if let Ok(question) = self.store.question(asked.item.question) {
            let mut order: Vec<usize> = (0..question.options().len()).collect();
            if shuffle {
                use rand::seq::SliceRandom;
                order.shuffle(&mut self.rng);
            }
            self.active_mut()?.refresh(index, question, order)?;
            self.keep_running()?;
        }
        self.current_question()
    }

    pub fn toggle_flag(&mut self) -> ApiResult<QuizView> {
        self.active_mut()?.toggle_flag()?;
        self.keep_running()?;
        self.current_question()
    }

    pub fn answer(&mut self, picked: Vec<usize>, today: i64) -> ApiResult<AnswerResult> {
        let attempt = self.active_mut()?;
        let index = current_index(attempt);
        let feedback_given = attempt.submit(&picked)?.is_some();
        let feedback = feedback_given.then(|| feedback_for(attempt, index));
        Ok(AnswerResult {
            feedback,
            next: self.next(today)?,
        })
    }

    /// R83: a typed answer to a short answer question.
    pub fn answer_text(&mut self, typed: String, today: i64) -> ApiResult<AnswerResult> {
        let attempt = self.active_mut()?;
        let index = current_index(attempt);
        let feedback_given = attempt.submit_text(&typed)?.is_some();
        let feedback = feedback_given.then(|| feedback_for(attempt, index));
        Ok(AnswerResult {
            feedback,
            next: self.next(today)?,
        })
    }

    /// R84: overrule an answer straight after it's marked. `attempt` is set once the quiz
    /// has finished and been saved (the last question), otherwise it's the running quiz.
    pub fn overrule_answer(&mut self, attempt: Option<AttemptId>, index: usize) -> ApiResult<Feedback> {
        match attempt {
            None => {
                let active = self.active_mut()?;
                active.overrule(index)?;
                let feedback = feedback_for(active, index);
                self.keep_running()?;
                Ok(feedback)
            }
            Some(id) => {
                let saved = self.overrule_saved(id, index)?;
                Ok(feedback_for(&saved, index))
            }
        }
    }

    /// R229: flags an answered question as guessed, or unflags it, after the answer. Once the
    /// quiz has finished the last answer is in the saved attempt (`attempt`). Returns the new flag.
    pub fn flag_answer(&mut self, attempt: Option<AttemptId>, index: usize) -> ApiResult<bool> {
        match attempt {
            None => {
                let active = self.active_mut()?;
                active.toggle_flag_at(index)?;
                let flagged = active.asked()[index].flagged_guessed;
                self.keep_running()?;
                Ok(flagged)
            }
            Some(id) => {
                let (mut saved, _) = self.store.attempt(id)?;
                saved.toggle_flag_at(index)?;
                self.store.update_attempt(id, &saved)?;
                self.redo_quiz_schedules(id, &saved)?;
                Ok(saved.asked()[index].flagged_guessed)
            }
        }
    }

    /// R84: overrule a short answer on the results page.
    pub fn overrule_result(&mut self, attempt: AttemptId, index: usize) -> ApiResult<ResultsView> {
        self.overrule_saved(attempt, index)?;
        self.results(attempt)
    }

    fn overrule_saved(&mut self, id: AttemptId, index: usize) -> ApiResult<Attempt> {
        let (mut saved, mut reasons) = self.store.attempt(id)?;
        let outcome = saved.overrule(index)?;
        self.store.update_attempt(id, &saved)?;
        self.redo_quiz_schedules(id, &saved)?;
        // A reason only belongs on a wrong answer.
        if outcome == Outcome::Right && reasons.0.remove(&index).is_some() {
            self.store.save_reasons(id, &reasons)?;
        }
        Ok(saved)
    }

    pub fn question_timed_out(&mut self, today: i64) -> ApiResult<AnswerResult> {
        let attempt = self.active_mut()?;
        let index = current_index(attempt);
        attempt.question_timed_out()?;
        let feedback =
            (attempt.settings().mode == Mode::Study).then(|| feedback_for(attempt, index));
        Ok(AnswerResult {
            feedback,
            next: self.next(today)?,
        })
    }

    pub fn total_timed_out(&mut self, today: i64) -> ApiResult<AttemptId> {
        self.active_mut()?.total_timed_out();
        self.save_active(today)
    }

    pub fn quit_quiz(&mut self, today: i64) -> ApiResult<AttemptId> {
        self.active_mut()?.quit();
        self.save_active(today)
    }

    pub fn retry(&mut self, attempt: AttemptId) -> ApiResult<QuizView> {
        let (saved, _) = self.store.attempt(attempt)?;
        // R42: a retry of a retry uses its own questions but links to the original quiz.
        let original = saved.retry_of().unwrap_or(attempt.0 as usize);
        self.active = Some(saved.retry(original)?);
        self.keep_running()?;
        self.current_question()
    }

    // ---------- After a quiz ----------

    pub fn results(&self, attempt: AttemptId) -> ApiResult<ResultsView> {
        let (saved, reasons) = self.store.attempt(attempt)?;
        let review = review_order(&saved)
            .into_iter()
            .map(|index| {
                let asked = &saved.asked()[index];
                let (status, auto_reason) = match asked.outcome {
                    Some(Outcome::Right) if asked.flagged_guessed => {
                        (ReviewStatus::RightGuessed, None)
                    }
                    Some(Outcome::Right) => (ReviewStatus::Right, None),
                    Some(Outcome::Wrong(auto)) => (ReviewStatus::Wrong, auto),
                    None => (ReviewStatus::Unanswered, None),
                };
                ReviewItem {
                    index,
                    topic: asked.snapshot.topic(),
                    text: asked.snapshot.text().into(),
                    options: asked
                        .snapshot
                        .options()
                        .iter()
                        .map(|option| option.text.clone())
                        .collect(),
                    picked: asked.picked.iter().copied().collect(),
                    correct: asked.snapshot.correct_indices(),
                    explanation: asked.snapshot.explanation().into(),
                    status,
                    auto_reason,
                    reason: reasons.0.get(&index).cloned(),
                    short: short_feedback(asked),
                }
            })
            .collect();
        let retry_count = saved.retry(0).map(|retry| retry.asked().len()).unwrap_or(0);
        Ok(ResultsView {
            attempt,
            status: saved.status(),
            exam: saved.settings().mode == Mode::Exam,
            summary: summarise(&saved),
            review,
            to_prompt: reasons.to_prompt(&saved),
            retry_count,
            moves: self.move_views(attempt)?,
        })
    }

    pub fn give_reason(
        &mut self,
        attempt: AttemptId,
        index: usize,
        reason: GivenReason,
    ) -> ApiResult<ResultsView> {
        let (saved, mut reasons) = self.store.attempt(attempt)?;
        reasons.give(&saved, index, reason)?;
        self.store.save_reasons(attempt, &reasons)?;
        self.results(attempt)
    }

    pub fn history(&self) -> ApiResult<Vec<HistoryRow>> {
        Ok(self.store.history()?)
    }

    pub fn overview(&self, today: i64) -> ApiResult<Overview> {
        let topics: Vec<TopicId> = self
            .store
            .topics()?
            .into_iter()
            .map(|topic| topic.id)
            .collect();
        Ok(overview(&self.store.attempt_records()?, today, &topics))
    }

    pub fn search(&self, query: SearchQuery) -> ApiResult<Vec<Hit>> {
        Ok(self.store.search(&query)?)
    }

    // ---------- Helpers ----------

    fn active_mut(&mut self) -> ApiResult<&mut Attempt> {
        self.active
            .as_mut()
            .ok_or_else(|| ApiError::new("no quiz is running"))
    }

    fn next(&mut self, today: i64) -> ApiResult<Next> {
        match self.current_question() {
            Ok(view) => {
                self.keep_running()?;
                Ok(Next::Question(view))
            }
            Err(_) => Ok(Next::Finished(self.save_active(today)?)),
        }
    }

    /// Why the data can't all be read back, if it can't: SQLite's own checks, then every
    /// list and detail the screens load. A file from outside (an import, another
    /// computer's sync lines, a backup) can hold values this version doesn't understand,
    /// and one such row used to fail whole screens. So what comes from outside is checked
    /// with this before it's kept.
    pub(crate) fn data_problem(&self, today: i64) -> Option<String> {
        fn failed<T>(what: &str, result: ApiResult<T>) -> Result<T, String> {
            result.map_err(|error| format!("{what}: {}", error.message))
        }
        let check = || -> Result<(), String> {
            if let Some(problem) = self.store.health().map_err(|error| error.to_string())?.into_iter().next() {
                return Err(problem);
            }
            let topics = failed("topics", self.topics())?;
            failed("modules", self.modules())?;
            let history = failed("history", self.history())?;
            failed("overview", self.overview(today))?;
            failed("sources", self.sources())?;
            failed("cards", self.cards_home(today))?;
            failed("card suggestions", self.card_suggestions(today))?;
            failed("card settings", self.card_settings())?;
            failed("projects", self.projects(today))?;
            failed("issues", self.issues())?;
            failed("drills", self.drills_due(today))?;
            failed("quiz schedules", self.topic_quizzes(today))?;
            failed("quiz queue", self.quiz_queue(today))?;
            failed("what's due", self.due_today(today))?;
            failed("dates", self.dates(today))?;
            failed("calendar", self.calendar_day(today, today))?;
            failed("recall schedule", self.schedule())?;
            for row in failed("recall", self.recall_list(today))? {
                failed("a recall checklist", self.checklist(row.id, today))?;
                failed("a checklist's history", self.recall_history(row.id))?;
            }
            // Every question and every card, each read once.
            failed("questions", self.store.questions_in(&topics.iter().map(|topic| topic.id).collect::<Vec<_>>()).map_err(ApiError::from))?;
            failed("cards", self.store.cards().map_err(ApiError::from))?;
            for project in failed("projects", self.projects(today))? {
                failed("a project", self.project_view(project.id, today))?;
            }
            let _ = &history;
            Ok(())
        };
        check().err()
    }

    /// Runs `work` so that its changes are only kept if it succeeds and the data can
    /// still all be read back afterwards. Otherwise everything it wrote is undone.
    /// `changed` says whether `work` wrote anything worth checking: a sync that brought
    /// nothing in skips the read-back, which takes a moment on years of data.
    pub(crate) fn kept_only_if_readable<T>(&mut self, today: i64, refused: &str, changed: impl FnOnce(&T) -> bool, work: impl FnOnce(&mut Self) -> ApiResult<T>) -> ApiResult<T> {
        self.store.begin_trial()?;
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(self)));
        let verdict = match outcome {
            Ok(Ok(value)) => match changed(&value).then(|| self.data_problem(today)).flatten() {
                None => Ok(value),
                Some(problem) => Err(ApiError::new(format!("{refused} ({problem})"))),
            },
            Ok(Err(error)) => Err(error),
            Err(panic) => {
                let _ = self.store.end_trial(false);
                std::panic::resume_unwind(panic);
            }
        };
        self.store.end_trial(verdict.is_ok())?;
        verdict
    }

    /// Saves the running quiz as it stands, so closing the app, a crash or a power cut
    /// loses nothing: the next start picks it up at the same question.
    fn keep_running(&mut self) -> ApiResult<()> {
        Ok(self.store.set_running_quiz(self.active.as_ref())?)
    }

    /// Drops any running quiz, in memory and saved. For when the data underneath it is
    /// replaced (a restore or an import).
    pub(crate) fn forget_running_quiz(&mut self) -> ApiResult<()> {
        self.active = None;
        Ok(self.store.set_running_quiz(None)?)
    }

    fn save_active(&mut self, today: i64) -> ApiResult<AttemptId> {
        let attempt = self
            .active
            .take()
            .ok_or_else(|| ApiError::new("no quiz is running"))?;
        let id = match self.store.save_finished_quiz(&attempt, today) {
            Ok(id) => id,
            Err(error) => {
                // Not saved (a full disk, say): keep the quiz so finishing can be tried again.
                self.active = Some(attempt);
                return Err(error.into());
            }
        };
        self.move_quiz_schedules(id, &attempt, today)?;
        Ok(id)
    }
}

/// The quiz that was running when the app last closed, if it can still be carried on.
fn running_quiz(store: &Store) -> Option<Attempt> {
    let saved = store.running_quiz().ok().flatten()?;
    let attempt: Attempt = serde_json::from_str(&saved).ok()?;
    view_of(&attempt).is_some().then_some(attempt)
}

pub(crate) fn required<'a>(text: &'a str, message: &str) -> ApiResult<&'a str> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        Err(ApiError::new(message))
    } else {
        Ok(trimmed)
    }
}

fn to_question(input: QuestionInput) -> ApiResult<Question> {
    Ok(Question::new(QuestionDraft {
        topic: input.topic,
        text: input.text,
        kind: if input.short.is_some() {
            AnswerKind::Short
        } else if input.multiple {
            AnswerKind::Multiple
        } else {
            AnswerKind::Single
        },
        options: input
            .options
            .into_iter()
            .map(|option| AnswerOption {
                text: option.text,
                correct: option.correct,
            })
            .collect(),
        explanation: input.explanation,
        tags: input
            .tags
            .into_iter()
            .map(|tag| tag.trim().to_string())
            .filter(|tag| !tag.is_empty())
            .collect(),
        citations: input
            .citations
            .into_iter()
            .map(|citation| Citation {
                source: citation.source,
                location: citation.location,
            })
            .collect(),
        short: input.short,
    })?)
}

fn current_index(attempt: &Attempt) -> usize {
    attempt.position()
}

fn view_of(attempt: &Attempt) -> Option<QuizView> {
    let asked = attempt.current()?;
    let settings = attempt.settings();
    let exam = settings.mode == Mode::Exam;
    let index = current_index(attempt);
    let track = attempt
        .asked()
        .iter()
        .enumerate()
        .map(
            |(position, earlier)| match (position.cmp(&index), earlier.outcome) {
                // A quiz that moves shows which are answered, in any order.
                (std::cmp::Ordering::Equal, _) if attempt.can_move() => TrackCell::Current,
                (_, Some(_)) if attempt.can_move() => TrackCell::Answered,
                (_, None) if attempt.can_move() => TrackCell::Upcoming,
                (std::cmp::Ordering::Equal, _) => TrackCell::Current,
                (std::cmp::Ordering::Greater, _) | (_, None) => TrackCell::Upcoming,
                (_, Some(_)) if exam => TrackCell::Answered,
                (_, Some(Outcome::Right)) if earlier.flagged_guessed => TrackCell::RightGuessed,
                (_, Some(Outcome::Right)) => TrackCell::RightSure,
                (_, Some(Outcome::Wrong(_))) => TrackCell::Wrong,
            },
        )
        .collect();
    Some(QuizView {
        position: index + 1,
        index,
        question: asked.item.question,
        can_move: attempt.can_move(),
        answered: attempt.asked().iter().filter(|asked| asked.outcome.is_some()).count(),
        picked: asked.picked.iter().copied().collect(),
        typed: asked.typed.clone(),
        total: attempt.asked().len(),
        exam,
        topic: asked.snapshot.topic(),
        text: asked.snapshot.text().into(),
        options: asked
            .item
            .option_order
            .iter()
            .map(|&original| ShownOption {
                index: original,
                text: asked.snapshot.options()[original].text.clone(),
            })
            .collect(),
        multiple: asked.snapshot.kind() == AnswerKind::Multiple,
        short: asked.snapshot.kind() == AnswerKind::Short,
        answers_to_pick: attempt.answers_to_pick(),
        flagged: asked.flagged_guessed,
        total_seconds: settings.total_timer.map(|timer| timer.as_secs()),
        per_question_seconds: settings.per_question_timer.map(|timer| timer.as_secs()),
        track,
    })
}

fn feedback_for(attempt: &Attempt, index: usize) -> Feedback {
    let asked = &attempt.asked()[index];
    let (right, auto_reason) = match asked.outcome {
        Some(Outcome::Right) => (true, None),
        Some(Outcome::Wrong(auto)) => (false, auto),
        None => (false, None),
    };
    Feedback {
        index,
        right,
        auto_reason,
        correct: asked.snapshot.correct_indices(),
        explanation: asked.snapshot.explanation().into(),
        citations: asked.snapshot.citations().to_vec(),
        short: short_feedback(asked),
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod short_tests;
#[cfg(test)]
mod practice_tests;
#[cfg(test)]
mod ids_tests;
#[cfg(test)]
mod transfer_tests;
#[cfg(test)]
mod anki_tests;
#[cfg(test)]
mod formats_tests;
#[cfg(test)]
mod sync_tests;
#[cfg(test)]
mod dates_tests;
#[cfg(test)]
mod audit_tests;
#[cfg(test)]
mod tree_tests;
