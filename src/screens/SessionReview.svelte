<script lang="ts">
  // projects.feature (R90 to R92, R95): review a session's struggles one at a time.
  import { loadModules, needsSearch, topicOptions } from "../lib/topicOptions";
  import type { ModuleRow } from "../lib/api";
  import DateField from "../components/DateField.svelte";
  import SuggestInput from "../components/SuggestInput.svelte";
  import Select from "../components/Select.svelte";
  import { CalendarDays, CircleCheck, Clock, Dumbbell, ListChecks, Minus, PencilLine, Plus, Repeat, SquareStack } from "@lucide/svelte";
  import { toast } from "../lib/celebrations.svelte";
  import { api, errorMessage, type DrillView, type Id, type IssueView, type RecallRow, type ReviewChoice, type StruggleView, type TopicRow } from "../lib/api";
  import { dayFromIso, dueLabel, fullLabel, isoOf, onDay, pastOn } from "../lib/dates";

  let { project, onDone = () => {}, onSuggestions = () => {}, onCalendar = () => {} }: { project: Id; onDone?: () => void; onSuggestions?: () => void; onCalendar?: () => void } = $props();

  type Action = "write" | "card" | "checklist" | "drill" | "nothing";
  let queue = $state<StruggleView[] | null>(null);
  let index = $state(0);
  let checklists = $state<RecallRow[]>([]);
  let topics = $state<TopicRow[]>([]);
  let modules = $state<ModuleRow[]>([]);
  let issues = $state<IssueView[]>([]);
  let today = $state(0);
  let projectName = $state("");
  let done = $state<StruggleView[]>([]);

  let action = $state<Action | null>(null);
  let checklist = $state("");
  let issue = $state("");
  let known = $state<DrillView | null>(null);
  let drillMode = $state<"again" | "new">("new");
  let task = $state("");
  let hints = $state("");
  let topic = $state("");
  let asking = $state(false);
  let when = $state<"tomorrow" | "other">("tomorrow");
  let otherDay = $state("");
  let error = $state("");
  // R200: a card written there and then
  let front = $state("");
  let back = $state("");
  let cardTopic = $state("");
  let cardTags = $state("");

  const current = $derived(queue?.[index] ?? null);
  const kindLabel = { Recall: "Couldn't recall it", Apply: "Couldn't apply it", Unsure: "Not sure yet" } as const;
  const time = (minute: number) => `${String(Math.floor(minute / 60)).padStart(2, "0")}:${String(minute % 60).padStart(2, "0")}`;

  async function load() {
    const [rows, recall, topicRows, issueRows, day, view] = await Promise.all([api.strugglesToReview(project), api.recallList(), api.topics(), api.issues(), api.today(), api.project(project)]);
    [checklists, topics, issues, today, projectName] = [recall, topicRows, issueRows, day, view.row.name];
    modules = await loadModules(() => api.modules());
    queue = rows;
    prepare();
  }

  function prepare() {
    error = "";
    asking = false;
    const struggle = queue?.[index];
    if (!struggle) return;
    action = struggle.kind === "Recall" ? "card" : struggle.kind === "Apply" ? "drill" : null;
    checklist = checklists.find((c) => c.subject_name === struggle.topic_name)?.id.toString() ?? checklists[0]?.id.toString() ?? "";
    issue = struggle.issue ?? "";
    known = null;
    drillMode = "new";
    task = "";
    hints = "";
    topic = struggle.topic?.toString() ?? "";
    when = "tomorrow";
    otherDay = isoOf(today + 2);
    front = struggle.what;
    back = "";
    cardTopic = struggle.topic?.toString() ?? topics[0]?.id.toString() ?? "";
    fillTags();
  }
  function fillTags() {
    cardTags = (topics.find((row) => String(row.id) === cardTopic)?.tags ?? []).join(" ");
  }

  let lookup = 0;
  async function findDrill() {
    const asked = ++lookup;
    const found = issue.trim() ? await api.knownDrill(issue) : null;
    if (asked !== lookup) return;
    known = found;
    drillMode = found ? "again" : "new";
  }
  const seenBefore = $derived(issues.find((row) => row.name.toLowerCase().replace(/\s+/g, " ") === issue.trim().toLowerCase().replace(/\s+/g, " ")));

  function choice(day: number): ReviewChoice | null {
    if (action === "card" || action === "write") return "Card";
    if (action === "nothing") return "Nothing";
    if (action === "checklist") return checklist ? { Checklist: { checklist: Number(checklist) } } : null;
    if (action === "drill") {
      if (drillMode === "again" && known) return { DrillAgain: { issue, drill: known.id, day } };
      return { NewDrill: { issue, task, hints, topic: topic ? Number(topic) : null, day } };
    }
    return null;
  }

  async function next(event?: Event) {
    event?.preventDefault();
    if (!current || !action) return;
    if (action === "drill" && !asking) {
      if (!issue.trim()) return (error = "Name the issue, so you'd recognise it next time");
      if (drillMode === "new" && !task.trim()) return (error = "Write the drill: a small task that practises this");
      error = "";
      asking = true;
      return;
    }
    if (action === "write") {
      if (!front.trim()) return (error = "Write the front of the card");
      if (!back.trim()) return (error = "Write the back of the card");
      if (!cardTopic) return (error = "Pick a topic for the card");
    }
    const day = when === "tomorrow" ? today + 1 : dayFromIso(otherDay);
    const picked = choice(day);
    if (!picked) return (error = action === "checklist" ? "Pick a checklist" : "Choose what should happen with it");
    try {
      const id = current.id;
      if (action === "write") {
        const tags = cardTags.split(/[\s,]+/).filter(Boolean);
        done = [...done, await api.reviewStruggle(id, picked)];
        // The suggestion key marks the struggle's card as written, so it doesn't wait in Suggestions too.
        await api.saveNote(null, { note: { topic: Number(cardTopic), kind: "Basic", front: front.trim(), back: back.trim(), cues: [], text: "", extra: "", tags }, suggestion: `struggle:${id}` });
        written += 1;
        toast({ text: "Card saved", sub: `In ${topics.find((row) => String(row.id) === cardTopic)?.name ?? "your cards"}` });
      } else {
        done = [...done, await api.reviewStruggle(id, picked)];
        if (action === "card") toast({ text: "Card suggestion saved", sub: "It's waiting in Cards, Suggestions", action: { label: "Open", run: onSuggestions } });
      }
      issues = await api.issues();
      index += 1;
      prepare();
    } catch (failure) {
      error = errorMessage(failure);
      asking = false;
    }
  }

  const choices = [
    ["write", PencilLine, "Write a card now", "Straight into your cards, in the topic you pick"],
    ["card", SquareStack, "Suggest a card for later", "Waits in Cards, Suggestions"],
    ["checklist", ListChecks, "Add to a recall checklist", "It becomes a point to recall"],
    ["drill", Dumbbell, "Schedule a drill", "For something you couldn't apply"],
    ["nothing", Minus, "Nothing", "Just keep it logged"],
  ] as const;

  function keys(event: KeyboardEvent) {
    if ((event.ctrlKey || event.metaKey) && event.key === "Enter" && current && !asking) {
      event.preventDefault();
      next();
      return;
    }
    // 1 to 5 pick a choice, unless you're typing.
    const typing = (event.target as HTMLElement | null)?.closest("input, textarea, select");
    if (!typing && !asking && current && /^[1-5]$/.test(event.key) && !event.ctrlKey && !event.metaKey && !event.altKey) {
      event.preventDefault();
      action = choices[Number(event.key) - 1][0];
      error = "";
    }
  }

  const drills = $derived(done.filter((s) => s.outcome !== null && typeof s.outcome === "object" && "Drill" in s.outcome));
  let written = $state(0);
  const cards = $derived(done.filter((s) => s.outcome === "Card").length - written);
  const points = $derived(done.filter((s) => s.outcome !== null && typeof s.outcome === "object" && "Checklist" in s.outcome).length);

  load();
</script>

<svelte:window onkeydown={keys} />

{#if queue}
  <div class="mx-auto flex w-full max-w-5xl items-center gap-4 px-12 pt-7">
    <div class="h-[18px] flex-1 overflow-hidden rounded-full bg-base-300" role="progressbar" aria-label="Struggles reviewed" aria-valuenow={Math.min(index, queue.length)} aria-valuemin={0} aria-valuemax={queue.length}><div class="lesson-fill h-full rounded-full" style="width: max(18px, {queue.length ? (Math.min(index, queue.length) / queue.length) * 100 : 0}%)"></div></div>
    <span class="chip">{projectName}<span class="sr-only">, session review</span></span>
    {#if current}<p class="text-sm font-extrabold tabular-nums" aria-live="polite">Struggle {index + 1} of {queue.length}</p>{/if}
  </div>

  {#if current}
    <form class="flex min-h-[calc(100vh-52px)] flex-col" onsubmit={next}>
      <div class="mx-auto w-full max-w-[40rem] flex-1 space-y-6 px-6 pb-12 pt-8">
        <section class="panel p-6" aria-label="The struggle">
          <div class="flex flex-wrap items-center gap-2"><span class="chip">{kindLabel[current.kind]}</span>{#if current.topic_name}<span class="chip chip-primary">{current.topic_name}</span>{/if}<span class="ml-auto text-sm font-extrabold text-muted">Logged {current.day === today ? "" : `${pastOn(current.day, today).replace(/^on /, "")} `}at {time(current.minute)}</span></div>
          <p class="mt-3 text-[22px] font-black leading-tight">{current.what}</p>
          {#if current.why}<p class="mt-1 text-muted">Why it wasn't obvious: {current.why}</p>{/if}
        </section>

        <fieldset>
          <legend class="mb-3 font-extrabold">What should happen with it?</legend>
          <div class="space-y-2.5">
            {#each choices as [key, Icon, title, sub], position (key)}
              <label class="option cursor-pointer {action === key ? 'option-picked' : ''}">
                <input type="radio" name="action" class="sr-only" checked={action === key} onchange={() => { action = key; error = ""; }} />
                <span class="option-key" aria-hidden="true">{position + 1}</span>
                <span class="flex-1"><span class="flex items-center gap-2 text-[17px] font-extrabold"><Icon class="size-4" />{title}</span><span class="mt-0.5 block text-sm font-bold text-muted">{sub}</span></span>
              </label>
            {/each}
          </div>
        </fieldset>

        {#if action === "write"}
          <div class="grid gap-4 sm:grid-cols-2">
            <label class="block"><span class="block text-sm font-semibold">Front</span><textarea class="textarea mt-1 w-full" rows="2" bind:value={front}></textarea></label>
            <label class="block"><span class="block text-sm font-semibold">Back</span><textarea class="textarea mt-1 w-full" rows="2" placeholder="The answer…" bind:value={back}></textarea></label>
            <label class="block"><span class="block text-sm font-semibold">Card topic</span>
              <Select class="mt-1 w-full" bind:value={cardTopic} onchange={fillTags} searchable={needsSearch(topics.length)} options={topicOptions(topics, modules, (row) => String(row.id))} /></label>
            <label class="block"><span class="block text-sm font-semibold">Tags</span><input class="input mt-1 w-full" placeholder="e.g. coding::python" bind:value={cardTags} /></label>
          </div>
        {/if}

        {#if action === "checklist"}
          <label class="block"><span class="block text-sm font-semibold">Checklist</span>
            {#if checklists.length}<Select class="mt-1 w-full" bind:value={checklist} options={checklists.map((row) => ({ value: String(row.id), label: row.subject_name }))} />
            {:else}<span class="mt-1 block text-sm text-muted">You don't have any checklists yet. Make one in Recall first.</span>{/if}</label>
        {/if}

        {#if action === "drill"}
          <div>
            <label class="block text-sm font-semibold" for="review-issue">Issue</label>
            <div class="mt-1"><SuggestInput id="review-issue" placeholder="Name the issue, or pick one you've had before…" bind:value={issue} suggestions={issues.map((row) => row.name)} onpick={findDrill} onblur={findDrill} /></div>
            <p class="mt-1 text-sm text-muted">{seenBefore ? `Seen ${seenBefore.seen} ${seenBefore.seen === 1 ? "time" : "times"} before, in ${seenBefore.projects.join(" and ")}.` : "Issues are shared by every log, so name it the way you'd recognise it again."}</p>
          </div>
          {#if known}
            <div class="panel flex items-start gap-4 p-5" role="note"><Dumbbell class="mt-0.5 size-5 shrink-0" />
              <div class="flex-1"><p class="font-semibold">You have a drill for this issue</p>
                <p class="mt-1 text-sm text-muted">"{known.task}". {known.last ? `Last done ${pastOn(known.last.day, today)}, rated ${known.last.rating}.` : known.due !== null ? `Already due ${dueLabel(known.due, today)}.` : "Not done yet."}</p>
                <div class="mt-4 flex flex-wrap gap-2">
                  <button type="button" class="btn btn-sm {drillMode === 'again' ? 'btn-outline border-primary-ink' : 'btn-ghost'}" aria-pressed={drillMode === "again"} onclick={() => (drillMode = "again")}><Repeat class="size-4" />Schedule this drill again</button>
                  <button type="button" class="btn btn-sm {drillMode === 'new' ? 'btn-outline border-primary-ink' : 'btn-ghost'}" aria-pressed={drillMode === "new"} onclick={() => (drillMode = "new")}><Plus class="size-4" />Do a different drill</button>
                </div></div></div>
          {/if}
          {#if drillMode === "new"}
            <div class="space-y-4">
              <div><label class="block text-sm font-semibold" for="review-task">The drill</label>
                <textarea id="review-task" class="textarea mt-1 w-full text-[15px]" rows="2" placeholder="A small task that practises exactly this…" bind:value={task}></textarea>
                <p class="mt-1 text-sm text-muted">Small enough for one sitting. Solid ticks it off, Struggled or Shaky brings it back tomorrow.</p></div>
              <div class="grid grid-cols-2 gap-6">
                <div><label class="block text-sm font-semibold" for="review-topic">Topic <span class="font-normal text-muted">(optional)</span></label>
                  <Select id="review-topic" class="mt-1 w-full" bind:value={topic} searchable={needsSearch(topics.length)} options={[{ value: "", label: "No topic" }, ...topicOptions(topics, modules, (row) => String(row.id))]} /></div>
                <div><label class="block text-sm font-semibold" for="review-hints">Hints <span class="font-normal text-muted">(optional)</span></label>
                  <input id="review-hints" class="input mt-1 w-full" placeholder="Shown only if you ask while drilling…" bind:value={hints} /></div>
              </div>
            </div>
          {/if}
        {/if}
        {#if error}<p role="alert" class="text-sm text-error">{error}</p>{/if}
      </div>
      <div class="sheet-foot"><div class="mx-auto flex max-w-5xl items-center justify-between gap-3">
        <p class="text-sm text-muted">Each one is saved as you go.</p>
        <span class="flex-1"></span>
        <button type="button" class="btn btn-ghost" onclick={onDone}><Clock class="size-4" />Finish later</button>
        <button type="submit" class="btn btn-primary" disabled={!action}>{action === "drill" ? "Schedule the drill" : action === "write" ? (index + 1 === queue.length ? "Save card and finish" : "Save card and next") : index + 1 === queue.length ? "Finish review" : "Next struggle"} <kbd class="kbd kbd-xs">Ctrl</kbd><kbd class="kbd kbd-xs">Enter</kbd></button>
      </div></div>
    </form>

    {#if asking}
      <dialog open class="modal modal-open" aria-labelledby="when-h">
        <form class="modal-box max-w-md" onsubmit={next}>
          <h3 id="when-h" class="text-lg font-semibold">When do you want to do it?</h3>
          <p class="mt-2 text-sm text-muted">{drillMode === "again" && known ? known.task : task}</p>
          <div class="mt-5 space-y-3">
            <label class="flex min-h-11 cursor-pointer items-center gap-3 rounded-lg border px-4 py-2 {when === 'tomorrow' ? 'border-primary-ink' : 'border-field-border'}"><input type="radio" name="when" class="radio radio-sm" checked={when === "tomorrow"} onchange={() => (when = "tomorrow")} /><span class="flex-1">Tomorrow, {fullLabel(today + 1, today)}</span></label>
            <label class="flex min-h-11 cursor-pointer items-center gap-3 rounded-lg border px-4 py-2 {when === 'other' ? 'border-primary-ink' : 'border-field-border'}"><input type="radio" name="when" class="radio radio-sm" checked={when === "other"} onchange={() => (when = "other")} /><span>Another day</span>
              <DateField small class="ml-auto w-40" aria-label="Pick a day" min={isoOf(today)} bind:value={otherDay} onfocus={() => (when = "other")} /></label>
          </div>
          <div class="modal-action">
            <button type="button" class="btn btn-ghost" onclick={() => (asking = false)}>Back</button>
            <button type="submit" class="btn btn-primary">Schedule for {when === "tomorrow" ? "tomorrow" : otherDay ? fullLabel(dayFromIso(otherDay), today) : "that day"}</button>
          </div>
        </form>
      </dialog>
    {/if}
  {:else}
    <div class="mx-auto max-w-3xl px-12 pb-24 pt-12">
      <h1 class="flex items-center gap-3 text-3xl font-semibold"><CircleCheck class="size-7" />{done.length ? "Session reviewed" : "Nothing to review"}</h1>
      {#if done.length}
        <ul class="panel mt-8 divide-y" aria-label="What happens next">
          {#if cards}<li class="flex items-center gap-4 px-6 py-4"><SquareStack class="size-4" /><span class="flex-1">{cards} card {cards === 1 ? "suggestion" : "suggestions"}, waiting in Suggestions</span><button class="btn btn-ghost btn-sm" onclick={onSuggestions}>Open Suggestions</button></li>{/if}
          {#each drills as struggle (struggle.id)}
            {@const outcome = struggle.outcome as { Drill: { id: Id; due: number | null } }}
            <li class="flex items-center gap-4 px-6 py-4"><Dumbbell class="size-4" /><span class="flex-1">Drill for "{struggle.issue}" {outcome.Drill.due === null ? "" : onDay(outcome.Drill.due, today)}</span><button class="btn btn-ghost btn-sm" onclick={onCalendar}><CalendarDays class="size-4" />See in calendar</button></li>
          {/each}
          {#if points}<li class="flex items-center gap-4 px-6 py-4"><ListChecks class="size-4" /><span class="flex-1">{points} {points === 1 ? "point" : "points"} added to recall checklists</span></li>{/if}
          {#if done.length - cards - drills.length - points > 0}<li class="flex items-center gap-4 px-6 py-4"><Minus class="size-4" /><span class="flex-1">{done.length - cards - drills.length - points} kept as notes</span></li>{/if}
        </ul>
      {/if}
      <div class="mt-8 flex justify-end"><button class="btn btn-primary" onclick={onDone}>Back to {projectName}</button></div>
    </div>
  {/if}
{/if}
