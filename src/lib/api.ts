// Typed wrappers around the commands in src-tauri/src/lib.rs (desktop) and
// crates/study-web (browser). Each one forwards to study-api, where the behaviour is tested.
import { invoke } from "./transport";

export type Id = number;

export interface ModuleRow { id: Id; name: string; parent?: Id | null; is_default?: boolean }
export interface TopicRow { id: Id; name: string; module: Id | null; tags: string[]; question_count: number; short_count: number }

export interface OptionInput { text: string; correct: boolean }
export interface CitationInput { source: Id; location: string }
export interface QuestionInput {
  topic: Id;
  text: string;
  multiple: boolean;
  options: OptionInput[];
  explanation: string;
  tags: string[];
  citations: CitationInput[];
  /** Set for a short answer question (R78). Options are then ignored. */
  short: ShortAnswer | null;
}
// ---------- Short answer (R78 to R86) ----------
export interface Keyword { word: string; also: string[] }
export type ShortCheck = { Accepted: { answers: string[]; typos: boolean } } | { Keywords: { keywords: Keyword[]; needed: number | null } };
export interface ShortAnswer { check: ShortCheck; model_answer: string }
export type MarkingDetail = { Matched: { answer: string; typo: string | null } } | "NoMatch" | { Keywords: { hit: string[]; missed: string[]; needed: number } };
export interface Marking { right: boolean; detail: MarkingDetail }
export interface ShortFeedback { typed: string; marking: Marking; shown_answer: string; also_accepted: string[]; overruled: boolean }
export type QuestionTypes = "Both" | "Mcq" | "Short";

export interface CloudDevice { id: string; name: string; this_one: boolean; last_seen: number | null }
export interface CloudStatus { signed_in: boolean; email: string | null; two_step: boolean; needs_two_step: boolean; images_allowed: boolean; admin: boolean; devices: CloudDevice[]; last_synced: number | null; problem: string | null; choose: CloudChoice | null }
export interface CloudChoice { here: { topics: number; questions: number; notes: number; card_reviews: number; quizzes: number; recall_checks: number; drill_runs: number; struggles: number }; computers: number; computer_names: string[]; last_seen: number | null }
export interface TwoStepSetup { factor: string; qr: string; secret: string }
export interface SourceFields {
  authors: string;
  year: string | null;
  title: string;
  edition: string | null;
  description: string | null;
  publisher: string | null;
  url: string | null;
}
export interface SourceRow { id: Id; fields: SourceFields; apa: string; used_by: Id[]; cited_by_questions: number }

export interface QuizSetupInput {
  topics: Id[];
  count: number | null;
  even: boolean;
  shuffle_questions: boolean;
  shuffle_options: boolean;
  exam: boolean;
  total_minutes: number | null;
  per_question_seconds: number | null;
  easy: boolean;
  types: QuestionTypes;
}

export type TrackCell = "RightSure" | "RightGuessed" | "Wrong" | "Answered" | "Current" | "Upcoming";
export interface QuizView {
  position: number;
  /** This question's place in the quiz, from 0. */
  index: number;
  /** The question in the bank, for editing it mid-quiz. */
  question: Id;
  /** Exam mode without a per-question timer: move freely and change answers until finishing. */
  can_move: boolean;
  answered: number;
  /** The answer already given, when coming back to a question. */
  picked: number[];
  typed: string | null;
  total: number;
  exam: boolean;
  topic: Id;
  text: string;
  options: { index: number; text: string }[];
  multiple: boolean;
  short: boolean;
  answers_to_pick: number | null;
  flagged: boolean;
  total_seconds: number | null;
  per_question_seconds: number | null;
  track: TrackCell[];
}

export type AutoReason = "Incomplete" | "TimedOut";
export interface Feedback { index: number; right: boolean; auto_reason: AutoReason | null; correct: number[]; explanation: string; citations: { source: Id; location: string }[]; short: ShortFeedback | null }
export type Next = { Question: QuizView } | { Finished: Id };
export interface AnswerResult { feedback: Feedback | null; next: Next }

export interface Tally { right_sure: number; right_guessed: number; wrong: number; wrong_flagged: number; unanswered: number }
export interface Summary { overall: Tally; per_topic: Record<string, Tally> }
export type Status = "InProgress" | "Finished" | "Incomplete";
export type GivenReason =
  | "Blank" | "Misremembered" | "ConfusedWithSimilar" | "MisreadQuestion" | "CarelessSlip" | "SecondGuessed" | "NeverLearned"
  | { Other: string };
export interface ReviewItem {
  index: number;
  topic: Id;
  text: string;
  options: string[];
  picked: number[];
  correct: number[];
  explanation: string;
  status: "Right" | "RightGuessed" | "Wrong" | "Unanswered";
  auto_reason: AutoReason | null;
  reason: GivenReason | null;
  short: ShortFeedback | null;
}
export interface MoveView { topic: Id; name: string; score: number; passed: boolean; from: string | null; to: string; next_due: number; tightened_due: number | null; tightened_for: string | null }
export interface ResultsView { attempt: Id; status: Status; exam: boolean; summary: Summary; review: ReviewItem[]; to_prompt: number[]; retry_count: number; moves: MoveView[] }
export interface HistoryRow { id: Id; day: number; status: Status; retry_of: Id | null; topics: Id[]; summary: Summary }

export interface ScorePoint { day: number; percent: number; retry: boolean }
export interface Progress {
  accuracy: number | null;
  change: number | null;
  answered_last_7_days: number;
  quizzes_last_7_days: number;
  guessed_share: number | null;
  scores: ScorePoint[];
  weakest_topics: [Id, Tally][];
  never_quizzed: Id[];
  reasons: [string, number][];
}
export type Overview = "FirstRun" | { Progress: Progress };

/** Where a question matched, when it wasn't its own text. */
export type Matched = { Option: string } | { Explanation: string } | { Tag: string };
export type SearchHit =
  | { Question: { id: Id; text: string; topic: Id; topic_name: string; tags: string[]; edited: string; matched?: Matched | null } }
  | { Module: { id: Id; name: string } }
  | { Topic: { id: Id; name: string } }
  | { Tag: { name: string } }
  | { Source: { id: Id; apa: string } };
export interface SearchQuery { text: string; tab: "All" | "Questions" | "Modules" | "Topics" | "Tags" | "Sources"; module: Id | null; tag: string | null; sort: "Question" | "Topic" | "Edited"; descending: boolean }


// ---------- Free recall (R52 to R61) ----------
export type ChecklistId = number;
export type Subject = { Module: Id } | { Topic: Id };
export interface RecallPoint { text: string; question: Id | null; note: Id | null }
export interface RecallRow {
  id: ChecklistId;
  subject_name: string;
  module: boolean;
  subject_exists: boolean;
  points: number;
  step: string | null;
  next_step: string;
  position: [number, number] | null;
  due: number;
  due_today: boolean;
  days_late: number;
  last_score: number | null;
}
export interface ChecklistView { row: RecallRow; points: RecallPoint[]; topics: string[] }
/** Something a checklist point can come from (R54). */
export type RecallItem = { Question: Id } | { Note: Id };
export interface Candidate { item: RecallItem; kind: string; topic_name: string; text: string; answer: string; in_checklist: boolean }
export interface Preview { score: number; passed: boolean; to: string; next_due: number }
export interface Missed { text: string; missed: number; checks: number }
export interface CheckResult {
  score: number; recalled: number; total: number; passed: boolean; previous_score: number | null;
  from: string | null; to: string; position: [number, number]; next_step: string; next_due: number; missed: Missed[];
}
export interface CheckView { day: number; score: number; passed: boolean; from: string | null; to: string; dump: string | null }
export interface RecallHistory { checks: CheckView[]; most_missed: Missed[]; pass_mark: number }
export type Unit = "Days" | "Weeks" | "Months" | "Years";
export interface ScheduleStep { name: string; every: { count: number; unit: Unit }; repeats: number }
export interface Schedule { steps: ScheduleStep[]; pass_mark: number; under_pass: "BackOneStep" | "Stay" }


// ---------- Flashcards (R62 to R77) ----------
export type NoteKind = "Basic" | "Reversed" | "Cloze";
export interface Note { topic: Id; kind: NoteKind; front: string; back: string; cues: string[]; text: string; extra: string; tags?: string[] }
export interface NoteInput { note: Note; suggestion: string | null }
export interface DueCounts { new: number; learning: number; review: number }
export interface TopicCounts { topic: Id; name: string; module: string | null; due: DueCounts; total: number; retention: number | null }
export interface CardsHome { due: DueCounts; total_cards: number; minutes: number; forecast: number[]; retention: number | null; target: number; per_topic: TopicCounts[]; suggestions: number }
export interface CardListRow { id: Id; note: Id; front: string; kind: string; source: string | null; due: number; is_new: boolean; lapses: number; leech: boolean; archived: boolean }
/** One card on Browse all (R191). `back` is null while the card is due today. */
export interface BrowseRow { id: Id; note: Id; topic: Id; topic_name: string; module: Id | null; module_name: string | null; tags: string[]; front: string; back: string | null; kind: "Basic" | "Reversed" | "Cloze"; due: number; is_new: boolean; learning: boolean; archived: boolean; lapses: number }
export interface TopicCards { topic: Id; name: string; module: string | null; due: number; cards: CardListRow[] }
export interface CardDetail { id: Id; key: string; reps: number; lapses: number; leech: boolean; due: number; is_new: boolean; archived: boolean; remember_now: number | null }
export interface NoteView { id: Id; note: Note; source: string | null; cards: CardDetail[] }
export interface ReviewCard {
  card: Id; note: Id; front: string; back: string; topic_name: string; kind: string; source: string | null;
  intervals: [number, number, number, number]; lapses: number; leech: boolean; left: DueCounts; queue: "new" | "learning" | "review";
  done: number; total: number; can_undo: boolean; can_redo: boolean;
}
export interface Rewrite { note: Id; topic: Id; front: string; agains: number }
export interface ReviewDone { reviewed: number; new: number; again: number; remembered: number | null; target: number; seconds: number; worth_rewriting: Rewrite[]; due_tomorrow: number; busiest: [number, number] | null; still_due: { new: number; learning: number; review: number } }
export type ReviewStep = { Card: ReviewCard } | { Done: ReviewDone };
export type CardRating = "Again" | "Hard" | "Good" | "Easy";
export type CardKind = "new" | "learning" | "review";
export interface Appearance { colours: string; dark: boolean; colour_blind: boolean }
// Memory palaces and mnemonic systems (R230): notes to read, nothing scheduled.
export interface SystemEntry { key: string; person: string; action: string; object: string; why: string }
export interface MnemonicSystem { id: string; name: string; digits: 1 | 2 | 3; mode: "single" | "pao"; rule: string; entries: SystemEntry[] }
export interface Locus { spot: string; scene: string; means: string }
export interface PalaceRoom { id: string; name: string; layout: "free" | "grid54"; loci: Locus[] }
export interface Palace { id: string; name: string; rooms: PalaceRoom[] }
export interface MemoryNotes { systems: MnemonicSystem[]; palaces: Palace[] }
export interface Suggestion { key: string; kind: "Recall" | "Quiz" | "Struggle"; from: string; day: number; note: string; text: string; answer: string | null; topic: Id | null }
export type CardGroup = "learning" | "review" | "new";
/** A session in groups one after another (each shuffled), or all mixed. */
export type SessionOrder = { groups: CardGroup[] } | "mixed";
export interface CardSettings { desired_retention: number; new_per_day: number; max_reviews: number | null; leech_after: number; parameters: number[]; session: SessionOrder; /** null: missed cards come back at the end of the session. */ missed_after: number | null }
export interface ReviewPlan { learning: number; review: number; new: number; order: SessionOrder; missed_after: number | null }

// ---------- Projects, drills, quiz schedules and the calendar (R87 to R100) ----------
export type StruggleKind = "Recall" | "Apply" | "Unsure";
export type DrillRating = "Struggled" | "Shaky" | "Solid";
export interface SessionRecord { id: Id; project: Id; day: number; started: number; ended: number | null }
export interface ProjectRow { id: Id; name: string; kind: string; created: number; last_day: number | null; struggles: number; to_review: number; drills_due: number; session: SessionRecord | null }
export type OutcomeView = "Card" | "Nothing" | { Checklist: { id: Id; name: string } } | { Drill: { id: Id; due: number | null } };
export interface StruggleView { id: Id; project: Id; project_name: string; day: number; minute: number; what: string; why: string; kind: StruggleKind; topic: Id | null; topic_name: string | null; issue: string | null; outcome: OutcomeView | null }
export interface ProjectView { row: ProjectRow; struggles: StruggleView[] }
export interface DrillRun { drill: Id; day: number; rating: DrillRating; seconds: number; note: string }
export interface DrillView { id: Id; task: string; hints: string; issue: string | null; topic: Id | null; topic_name: string | null; created: number; due: number | null; last: DrillRun | null; runs: number; from: { day: number; project_name: string; what: string }[] }
export interface IssueView { id: Id; name: string; seen: number; projects: string[]; last_seen: number | null; drill: DrillView | null }
export interface StruggleInput { what: string; why: string; kind: StruggleKind; topic: Id | null }
export type ReviewChoice =
  | "Card" | "Nothing"
  | { Checklist: { checklist: Id } }
  | { NewDrill: { issue: string; task: string; hints: string; topic: Id | null; day: number } }
  | { DrillAgain: { issue: string; drill: Id; day: number } };
export interface TopicQuizView { topic: Id; step: string; position: number; steps: number; due: number; due_today: boolean; normal_due: number; tightened_for: string | null; waiting: boolean }
export interface QuizQueue { daily: number; today: Id[]; waiting: Id[]; clears_by: number | null; next_four_weeks: number }
// Dates on the calendar (R130 to R137)
export type Covers = "Nothing" | { Module: Id } | { Topics: Id[] };
export interface DateView { id: Id; name: string; day: number; kind: string; covers: Covers; covers_label: string; topics: Id[]; tighten: boolean; days_left: number }
export interface DateSave { name: string; day: number; kind: string; module: Id | null; topics: Id[]; tighten: boolean }
export interface DateMove { topic: Id; name: string; step: string; from: number; to: number }
export interface UnquizzedTopic { topic: Id; name: string; questions: number }
export interface DatePreview { quizzes: DateMove[]; unquizzed: UnquizzedTopic[]; cards: number; drills: number }
export interface DatePanel { date: DateView; quizzes: DateMove[]; unquizzed: UnquizzedTopic[]; cards_before: number; cards_pulled: number }
export type When = "Past" | "Today" | "Future";
export interface CalendarDay { day: number; when: When; cards: number; checklists: number; quizzes: number; drills: number; struggles: number }
export interface DueToday { cards: number; checklists: number; quizzes: number; drills: number; total: number }
export interface DayView {
  day: number; when: When;
  cards: { due: DueCounts; minutes: number; reviewed: number; again: number; seconds: number };
  checklists: { id: Id; name: string; step: string | null; points: number }[];
  checks: { id: Id; name: string; score: number; passed: boolean; to: string }[];
  quizzes: { topic: Id; name: string; step: string; questions: number; tightened_for: string | null }[];
  attempts: { attempt: Id; topics: string[]; right: number; total: number; moves: string[] }[];
  drills: DrillView[];
  drill_runs: { task: string; rating: DrillRating }[];
  struggles: StruggleView[];
  dates: DatePanel[];
  soon: DateView[];
  waiting: DayView["quizzes"];
  clears_by: number | null;
  daily: number;
}

/** Errors from the backend arrive as { message }. */
export function errorMessage(error: unknown): string {
  if (error && typeof error === "object" && "message" in error) return String((error as { message: unknown }).message);
  return String(error);
}


// ---------- Nested modules, related topics, graph and query search (R217 to R220) ----------
// Mirrors crates/study-api/src/tree.rs and study_core::query. Specs: nested-modules.feature,
// search-query.feature. Test IDs: specs/tests/nested-modules-and-search.md.
export type NodeRef = { kind: "Module"; id: Id } | { kind: "Topic"; id: Id };
export interface TreeNode {
  node: NodeRef; name: string; parent: Id | null; path: string[]; breadcrumb: string; is_default: boolean;
  due: number; question_count: number; card_count: number; sources: Id[]; related: Id[];
}
export interface TreeView { nodes: TreeNode[] }
export interface DeletePreview { modules: string[]; topics: string[]; questions: number; cards: number; checklists: number; clashes: string[] }
export type DeleteChoice = "Everything" | "MoveContentsUp";
export type ScopeKind = "Module" | "Topic";
export type PillKind = "Term" | "Phrase" | { Scope: ScopeKind };
export interface Pill { text: string; kind: PillKind; negated: boolean }
export interface PillGroup { outline: "None" | "Solid" | "Dashed"; brackets: "None" | "Typed" | "Faint"; negated: boolean; parts: Part[] }
export type Part = { Pill: Pill } | { Op: "AND" | "OR" | "XOR" | "NOT" } | { Group: PillGroup };
export type ItemKind = "Module" | "Topic" | "Question" | "Flashcard" | "RecallPoint" | "PracticeEntry";
export interface QueryResults { groups: Partial<Record<ItemKind, number[]>>; children: Record<string, number[]> }
export interface QueryProblem { message: string; start: number; end: number }
export interface UnknownScope { kind: ScopeKind; value: string; suggestion: string | null }
export interface ResultItem { kind: ItemKind; id: number; title: string; path: string; topic: Id | null }
export interface QuerySearch {
  parts: Part[]; error: QueryProblem | null; results: QueryResults; paths: [NodeRef, string][];
  unknown: UnknownScope[]; scope_paths: [string, string[]][]; spoken: string; items: ResultItem[];
}

export const api = {
  modules: () => invoke<ModuleRow[]>("modules"),
  createModule: (name: string) => invoke<Id>("create_module", { name }),
  deleteModule: (module: Id) => invoke<void>("delete_module", { module }),
  renameModule: (module: Id, name: string) => invoke<void>("rename_module", { module, name }),
  renameTopic: (topic: Id, name: string) => invoke<void>("rename_topic", { topic, name }),
  topics: () => invoke<TopicRow[]>("topics"),
  createTopic: (name: string, module: Id | null) => invoke<Id>("create_topic", { name, module }),
  moveTopic: (topic: Id, module: Id | null) => invoke<void>("move_topic", { topic, module }),
  setTopicTags: (topic: Id, tags: string[]) => invoke<void>("set_topic_tags", { topic, tags }),
  deleteTopic: (topic: Id) => invoke<void>("delete_topic", { topic }),

  // R217 to R220
  createSubmodule: (name: string, parent: Id | null) => invoke<Id>("create_submodule", { name, parent }),
  moveModule: (module: Id, parent: Id | null) => invoke<void>("move_module", { module, parent }),
  moduleDeletePreview: (module: Id) => invoke<DeletePreview>("module_delete_preview", { module }),
  deleteModuleWith: (module: Id, choice: DeleteChoice) => invoke<void>("delete_module_with", { module, choice }),
  defaultModule: () => invoke<Id | null>("default_module"),
  moduleTree: () => invoke<TreeView>("module_tree"),
  topicsUnder: (module: Id, excluded: Id[]) => invoke<Id[]>("topics_under", { module, excluded }),
  linkRelated: (first: Id, second: Id) => invoke<void>("link_related", { first, second }),
  unlinkRelated: (first: Id, second: Id) => invoke<void>("unlink_related", { first, second }),
  relatedTopics: (topic: Id) => invoke<Id[]>("related_topics", { topic }),
  querySearch: (input: string) => invoke<QuerySearch>("query_search", { input }),

  saveQuestion: (input: QuestionInput) => invoke<Id>("save_question", { input }),
  updateQuestion: (id: Id, input: QuestionInput) => invoke<void>("update_question", { id, input }),
  question: (id: Id) => invoke<QuestionInput>("question", { id }),
  questionsIn: (topic: Id) => invoke<[Id, string][]>("questions_in", { topic }),
  deleteQuestion: (id: Id) => invoke<void>("delete_question", { id }),

  addSource: (fields: SourceFields) => invoke<Id>("add_source", { fields }),
  sources: () => invoke<SourceRow[]>("sources"),
  updateSource: (id: Id, fields: SourceFields) => invoke<void>("update_source", { id, fields }),
  /** Returns how many questions cited the source. */
  deleteSource: (id: Id) => invoke<number>("delete_source", { id }),

  startQuiz: (setup: QuizSetupInput) => invoke<QuizView>("start_quiz", { setup }),
  currentQuestion: () => invoke<QuizView>("current_question"),
  toggleFlag: () => invoke<QuizView>("toggle_flag"),
  answer: (picked: number[]) => invoke<AnswerResult>("answer", { picked }),
  questionTimedOut: () => invoke<AnswerResult>("question_timed_out"),
  answerText: (typed: string) => invoke<AnswerResult>("answer_text", { typed }),
  /** R84. `attempt` is set once the quiz has finished, for its last question. */
  overruleAnswer: (attempt: Id | null, index: number) => invoke<Feedback>("overrule_answer", { attempt, index }),
  /** R229: flag or unflag an answered question as guessed. Returns the new flag. */
  flagAnswer: (attempt: Id | null, index: number) => invoke<boolean>("flag_answer", { attempt, index }),
  overruleResult: (attempt: Id, index: number) => invoke<ResultsView>("overrule_result", { attempt, index }),
  tryShortAnswer: (check: ShortCheck, typed: string) => invoke<Marking>("try_short_answer", { check, typed }),
  totalTimedOut: () => invoke<Id>("total_timed_out"),
  quitQuiz: () => invoke<Id>("quit_quiz"),
  goToQuestion: (index: number) => invoke<QuizView>("go_to_question", { index }),
  finishQuiz: () => invoke<Id>("finish_quiz"),
  /** After editing a question mid-quiz: the new version, with any answer marked again. */
  refreshQuizQuestion: (index: number) => invoke<QuizView>("refresh_quiz_question", { index }),
  retry: (attempt: Id) => invoke<QuizView>("retry", { attempt }),

  results: (attempt: Id) => invoke<ResultsView>("results", { attempt }),
  giveReason: (attempt: Id, index: number, reason: GivenReason) => invoke<ResultsView>("give_reason", { attempt, index, reason }),
  history: () => invoke<HistoryRow[]>("history"),
  overview: () => invoke<Overview>("overview"),
  today: () => invoke<number>("today_day"),
  search: (query: SearchQuery) => invoke<SearchHit[]>("search", { query }),
  /** R7: stores a pasted or picked image and returns the id the Markdown points at. */
  addImage: async (file: Blob) => invoke<Id>("add_image", { data: await toBase64(file) }),
  /** Images on the system clipboard, saved. WebKitGTK doesn't hand pasted images to the page. */
  pasteImage: () => invoke<Id[]>("paste_image"),
  /** Image files dropped on the window, by path (WebKitGTK doesn't give them to the page). */
  addImageFiles: (paths: string[]) => invoke<Id[]>("add_image_files", { paths }),
  image: async (id: Id) => new Uint8Array(await invoke<ArrayBuffer | number[]>("image", { id })),
  /** Sends slides as base64 JSON (works on every IPC path) and gets PDF bytes back. Nothing is stored. */
  recallList: () => invoke<RecallRow[]>("recall_list"),
  recallDueCount: () => invoke<number>("recall_due_count"),
  createChecklist: (subject: Subject) => invoke<ChecklistId>("create_checklist", { subject }),
  deleteChecklist: (id: ChecklistId) => invoke<void>("delete_checklist", { id }),
  checklist: (id: ChecklistId) => invoke<ChecklistView>("checklist", { id }),
  savePoints: (id: ChecklistId, points: RecallPoint[]) => invoke<RecallPoint[]>("save_points", { id, points }),
  recallCandidates: (id: ChecklistId) => invoke<Candidate[]>("recall_candidates", { id }),
  addFromItems: (id: ChecklistId, add: RecallItem[], remove: RecallItem[]) => invoke<RecallPoint[]>("add_from_items", { id, add, remove }),
  previewCheck: (id: ChecklistId, recalled: number) => invoke<Preview>("preview_check", { id, recalled }),
  finishCheck: (id: ChecklistId, dump: string | null, recalled: number[]) => invoke<CheckResult>("finish_check", { id, dump, recalled }),
  recallHistory: (id: ChecklistId) => invoke<RecallHistory>("recall_history", { id }),
  recallSchedule: () => invoke<Schedule>("recall_schedule"),
  setRecallSchedule: (schedule: Schedule) => invoke<void>("set_recall_schedule", { schedule }),
  resetRecallSchedule: () => invoke<Schedule>("reset_recall_schedule"),
  cardsHome: () => invoke<CardsHome>("cards_home"),
  cardsDueCount: () => invoke<number>("cards_due_count"),
  topicCards: (topic: Id) => invoke<TopicCards>("topic_cards", { topic }),
  browseCards: () => invoke<BrowseRow[]>("browse_cards"),
  noteView: (id: Id) => invoke<NoteView>("note_view", { id }),
  saveNote: (id: Id | null, input: NoteInput) => invoke<Id>("save_note", { id, input }),
  deleteNote: (id: Id) => invoke<void>("delete_note", { id }),
  archiveCard: (id: Id, archived: boolean) => invoke<void>("archive_card", { id, archived }),
  /** `only`: just new, learning or review cards (R226). Leave it out for all of them mixed. */
  startReview: (scope: Subject | null, only: CardKind | null = null, order: SessionOrder | null = null) => invoke<ReviewStep>("start_review", { scope, only, order }),
  /** What a session would hold and its order, shown before starting. */
  reviewPlan: (scope: Subject | null) => invoke<ReviewPlan>("review_plan", { scope }),
  currentCard: () => invoke<ReviewStep>("current_card"),
  gradeCard: (rating: CardRating, seconds: number) => invoke<ReviewStep>("grade_card", { rating, seconds }),
  undoCard: () => invoke<ReviewStep>("undo_card"),
  redoCard: () => invoke<ReviewStep>("redo_card"),
  /** Ctrl+Delete in a review: out of the session now, `restoreInReview` puts it back. */
  setAsideInReview: (note: Id) => invoke<ReviewStep>("set_aside_in_review", { note }),
  restoreInReview: (note: Id) => invoke<ReviewStep>("restore_in_review", { note }),
  /** R228: the synced look, or null until it's chosen on any device. */
  appearance: () => invoke<Appearance | null>("appearance"),
  setAppearance: (appearance: Appearance) => invoke<void>("set_appearance", { appearance }),
  memoryNotes: () => invoke<MemoryNotes>("memory_notes"),
  setMemoryNotes: (notes: MemoryNotes) => invoke<void>("set_memory_notes", { notes }),
  leaveReview: () => invoke<void>("leave_review"),
  cardSuggestions: () => invoke<Suggestion[]>("card_suggestions"),
  dismissSuggestion: (key: string) => invoke<void>("dismiss_suggestion", { key }),
  cardSettings: () => invoke<CardSettings>("card_settings"),
  setCardSettings: (settings: CardSettings) => invoke<void>("set_card_settings", { settings }),
  resetCardSettings: () => invoke<CardSettings>("reset_card_settings"),
  fitScheduler: () => invoke<number>("fit_scheduler"),
  projects: () => invoke<ProjectRow[]>("projects"),
  createProject: (name: string, kind: string) => invoke<Id>("create_project", { name, kind }),
  deleteProject: (id: Id) => invoke<void>("delete_project", { id }),
  updateProject: (id: Id, name: string, kind: string) => invoke<void>("update_project", { id, name, kind }),
  project: (id: Id) => invoke<ProjectView>("project", { id }),
  startProjectSession: (project: Id) => invoke<ProjectView>("start_project_session", { project }),
  endProjectSession: (project: Id) => invoke<Id>("end_project_session", { project }),
  logStruggle: (project: Id, input: StruggleInput) => invoke<StruggleView>("log_struggle", { project, input }),
  deleteStruggle: (id: Id) => invoke<void>("delete_struggle", { id }),
  updateStruggle: (id: Id, what: string, why: string) => invoke<void>("update_struggle", { id, what, why }),
  renameIssue: (id: Id, name: string) => invoke<void>("rename_issue", { id, name }),
  deleteIssue: (id: Id) => invoke<void>("delete_issue", { id }),
  updateDrill: (id: Id, task: string, hints: string) => invoke<void>("update_drill", { id, task, hints }),
  deleteDrill: (id: Id) => invoke<void>("delete_drill", { id }),
  strugglesToReview: (project: Id) => invoke<StruggleView[]>("struggles_to_review", { project }),
  reviewStruggle: (id: Id, choice: ReviewChoice) => invoke<StruggleView>("review_struggle", { id, choice }),
  issues: () => invoke<IssueView[]>("issues"),
  knownDrill: (issue: string) => invoke<DrillView | null>("known_drill", { issue }),
  drill: (id: Id) => invoke<DrillView>("drill", { id }),
  drillsDue: () => invoke<DrillView[]>("drills_due"),
  rateDrill: (id: Id, rating: DrillRating, seconds: number, note: string) => invoke<DrillView>("rate_drill", { id, rating, seconds, note }),
  moveDrill: (id: Id, day: number) => invoke<DrillView>("move_drill", { id, day }),
  quizSchedule: () => invoke<Schedule>("quiz_schedule"),
  setQuizSchedule: (schedule: Schedule) => invoke<void>("set_quiz_schedule", { schedule }),
  resetQuizSchedule: () => invoke<Schedule>("reset_quiz_schedule"),
  topicQuizzes: () => invoke<TopicQuizView[]>("topic_quizzes"),
  quizQueue: () => invoke<QuizQueue>("quiz_queue"),
  quizzesADay: () => invoke<number>("quizzes_a_day"),
  appVersion: () => invoke<string>("app_version"),
  updateSetAuto: (on: boolean) => invoke<void>("update_set_auto", { on }),
  updateCheck: () => invoke<UpdateInfo | null>("update_check"),
  updateDownload: () => invoke<UpdateInfo>("update_download"),
  updateInstall: (restart: boolean) => invoke<void>("update_install", { restart }),
  celebrations: () => invoke<string | null>("celebrations"),
  setCelebrations: (json: string) => invoke<void>("set_celebrations", { json }),
  resetCelebrations: () => invoke<void>("reset_celebrations"),
  setQuizzesADay: (count: number) => invoke<void>("set_quizzes_a_day", { count }),
  calendarMonth: (from: number, to: number) => invoke<CalendarDay[]>("calendar_month", { from, to }),
  calendarDay: (day: number) => invoke<DayView>("calendar_day", { day }),
  dates: () => invoke<DateView[]>("dates"),
  addDate: (date: DateSave) => invoke<Id>("add_date", { date }),
  updateDate: (id: Id, date: DateSave) => invoke<void>("update_date", { id, date }),
  deleteDate: (id: Id) => invoke<void>("delete_date", { id }),
  previewDate: (id: Id | null, date: DateSave) => invoke<DatePreview>("preview_date", { id, date }),
  datePanel: (id: Id) => invoke<DatePanel>("date_panel", { id }),
  dueToday: () => invoke<DueToday>("due_today"),
  // Backups (R101 to R108)
  backupStatus: () => invoke<BackupStatus>("backup_status"),
  backups: () => invoke<BackupInfo[]>("backups"),
  backUpNow: () => invoke<BackupInfo>("back_up_now"),
  dailyBackup: () => invoke<BackupInfo | null>("daily_backup"),
  restorePreview: (name: string) => invoke<RestorePreview>("restore_preview", { name }),
  restoreBackup: (name: string) => invoke<BackupInfo>("restore_backup", { name }),
  setBackupSettings: (settings: BackupSettings) => invoke<BackupStatus>("set_backup_settings", { settings }),
  // Export and import (R112 to R118)
  exportSummary: (request: ExportRequest) => invoke<ExportSummary>("export_summary", { request }),
  exportFile: (request: ExportRequest) => invoke<ExportFile>("export_file", { request }),
  importPreview: async (file: Blob, name: string) => invoke<ImportPreview>("import_preview", { name, data: await toBase64(file) }),
  importApply: (choice: ImportChoice) => invoke<ImportResult>("import_apply", { choice }),
  cancelImport: () => invoke<void>("cancel_import"),
  ankiPreview: async (file: Blob, name: string) => invoke<AnkiPreview>("anki_preview", { name, data: await toBase64(file) }),
  ankiApply: (choice: AnkiChoice) => invoke<ImportResult>("anki_apply", { choice }),
  itemsPreview: async (file: Blob, name: string, mapping: CsvMapping | null = null) => invoke<ItemsPreview>("items_preview", { name, data: await toBase64(file), mapping }),
  itemsApply: (choice: ItemsChoice) => invoke<ImportResult>("items_apply", { choice }),
  stopImport: () => invoke<void>("stop_import"),
  lastImport: () => invoke<LastImport | null>("last_import"),
  undoLastImport: () => invoke<BackupInfo>("undo_last_import"),
  showInFolder: (path: string) => invoke<void>("show_in_folder", { path }),
  readFileAt: (path: string) => invoke<PickedFile>("read_file_at", { path }),
  takeOpenedFile: () => invoke<string | null>("take_opened_file"),
  // Sync (R119 to R128)
  syncStatus: () => invoke<SyncStatus>("sync_status"),
  syncNow: (auto: boolean) => invoke<SyncResult>("sync_now", { auto }),
  syncSetup: (setup: SyncSetup) => invoke<SyncResult>("sync_setup", { setup }),
  syncRename: (name: string) => invoke<SyncStatus>("sync_rename", { name }),
  syncOff: () => invoke<SyncStatus>("sync_off"),
  syncResume: () => invoke<SyncResult>("sync_resume"),
  syncToCheck: () => invoke<ToCheck[]>("sync_to_check"),
  syncSettle: (n: number, useOther: boolean) => invoke<ToCheck[]>("sync_settle", { n, other: useOther }),
  cloudStatus: () => invoke<CloudStatus>("cloud_status"),
  cloudRequestCode: (email: string) => invoke<CloudStatus>("cloud_request_code", { email }),
  cloudVerifyCode: (email: string, code: string) => invoke<CloudStatus>("cloud_verify_code", { email, code }),
  cloudVerifyTwoStep: (code: string) => invoke<CloudStatus>("cloud_verify_two_step", { code }),
  cloudTwoStepStart: () => invoke<TwoStepSetup>("cloud_two_step_start"),
  cloudTwoStepConfirm: (factor: string, code: string) => invoke<CloudStatus>("cloud_two_step_confirm", { factor, code }),
  cloudTwoStepOff: () => invoke<CloudStatus>("cloud_two_step_off"),
  cloudSignOut: () => invoke<CloudStatus>("cloud_sign_out"),
  cloudSignOutOthers: () => invoke<CloudStatus>("cloud_sign_out_others"),
  cloudSignedIn: () => invoke<boolean>("cloud_signed_in"),
  cloudKeep: (here: boolean) => invoke<CloudStatus>("cloud_keep", { here }),
  cloudDeleteAccount: () => invoke<CloudStatus>("cloud_delete_account"),
  cloudSetImages: (allowed: boolean) => invoke<CloudStatus>("cloud_set_images", { allowed }),
  imagesAllowed: () => invoke<boolean>("images_allowed"),
  fetchRecord: (kind: "doi" | "isbn", id: string) => invoke<unknown>("fetch_record", { kind, id }),
  fetchPage: (url: string) => invoke<{ url: string; html: string }>("fetch_page", { url }),
  slidesToPdf: async (file: File) => {
    const pdf = await invoke<ArrayBuffer | number[]>("slides_to_pdf", { name: file.name, data: await toBase64(file) });
    return new Uint8Array(pdf);
  },
};

/** Base64 of a file's bytes, without the data: URL prefix. */
function toBase64(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).split(",", 2)[1] ?? "");
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
}

// ---------- Backups (R101 to R108) ----------
export type BackupReason = "Daily" | "ByHand" | "BeforeRestore" | "BeforeUpdate" | "BeforeImport" | "BeforeSync";
export interface BackupInfo { name: string; day: number; minute: number; reason: BackupReason; bytes: number }
export interface BackupSettings { keep_days: number; keep_weeks: number; keep_months: number; copy_to: string | null }
export interface BackupStatus { latest: BackupInfo | null; count: number; bytes: number; folder: string; settings: BackupSettings; copy_problem: string | null; has_data: boolean }
export interface Undone { count: number; one: string; many: string }
export interface RestorePreview { backup: BackupInfo; undone: Undone[]; older: boolean }

// ---------- Export and import (R112 to R118) ----------
export type ExportFormat = "StudyApp" | "Anki" | "QuestionsCsv" | "CardsCsv" | "Json" | "Markdown" | "Gift" | "Aiken";
export interface ExportRequest { topics: Id[] | null; history: boolean; format?: ExportFormat; quizzes_as_cards?: boolean }
export interface Count { what: string; count: number }
export interface ExportSummary { name: string; counts: Count[] }
export interface ExportFile { name: string; path: string | null; data: string | null }
export interface PreviewRow { what: string; new: number; same: number; changed: number }
export interface Clash { uid: string; what: string; label: string; mine_day: number; theirs_day: number; theirs_newer: boolean }
export type ClashRule = "KeepMine" | "TakeTheirs" | "Newer" | "EachOne";
export interface ImportPreview { file_name: string; everything: boolean; history: boolean; exported: number; from_here: boolean; rows: PreviewRow[]; clashes: Clash[]; suggested: ClashRule }
export interface ImportChoice { rule: ClashRule; theirs: string[] }
export interface ImportResult { added: Count[]; replaced: number; backup: BackupInfo | null }

// ---------- Anki, spreadsheets and the rest (R171 to R178) ----------
export type Target = { kind: "NewTopic"; name: string; module: string | null } | { kind: "Topic"; topic: Id } | { kind: "Skip" };
export interface DeckRow { name: string; notes: number; target: Target }
export interface TypeRow { name: string; notes: number; becomes: string; check: boolean }
export interface AnkiPreview { file_name: string; notes: number; decks: DeckRow[]; types: TypeRow[]; images: number; sounds: number; has_progress: boolean; already_here: number; tags: TagRow[]; suspended: number; rows: NoteRow[] }
export interface TagRow { name: string; notes: number }
/** One note, so the window can count what a choice imports (R188). Indexes into decks and tags. */
export interface NoteRow { deck: number; tags: number[]; suspended: boolean; here: boolean }
export interface AnkiChoice { decks: [string, Target][]; keep_progress: boolean; tags: string[]; keep_suspended: boolean }
export type CsvKind = "Mcq" | "Short" | "Card";
export type CsvRole = "Question" | "Option" | "Correct" | "Explanation" | "Type" | "ModelAnswer" | "Keywords" | "Front" | "Back" | "Text" | "Extra" | "CardKind" | "Topic" | "Module" | "Tags" | "Ignore";
export interface CsvMapping { kind: CsvKind; header: boolean; roles: CsvRole[] }
export interface CsvInfo extends CsvMapping { columns: string[]; sample: string[][]; total_rows: number }
export interface Problem { at: string; text: string; why: string }
export interface ItemsTopicRow { key: string; name: string; module: string | null; questions: number; cards: number; checklists: number; target: Target }
export interface ItemsPreview { file_name: string; format: "csv" | "json" | "markdown" | "gift" | "aiken"; csv: CsvInfo | null; topics: ItemsTopicRow[]; problems: Problem[]; ready: number; already_here: number }
export interface ItemsChoice { targets: [string, Target][] }
export interface LastImport { file_name: string; day: number; minute: number; summary: string; backup: string }
export interface ImportProgress { what: string; done: number; total: number }
export interface PickedFile { name: string; data: string }

// ---------- Sync (R119 to R128) ----------
export interface SyncSetup { folder: string; name: string }
export interface SyncDevice { id: string; name: string; this_one: boolean; last_seen: number | null; waiting: number; newer_app: boolean }
export interface SyncStatus { on: boolean; paused: string | null; folder: string | null; device: string; name: string; devices: SyncDevice[]; last_synced: number | null; problem: string | null; waiting: number; held: number; to_check: number }
export interface SyncResult { sent: number; received: number; deferred: boolean; status: SyncStatus }
export interface ToCheck { n: number; record: string; what: string; label: string; context: string | null; field: string; deleted: boolean; kept: string | null; other: string | null; kept_by: string; kept_when: number; other_by: string; other_when: number }

// ---------- Updates (R165 to R168) ----------
export interface UpdateInfo { version: string; current: string; notes: string | null; date: string | null; ready: boolean; /** Linux installs ask for a password, Windows ones don't. */ asks_password: boolean }
