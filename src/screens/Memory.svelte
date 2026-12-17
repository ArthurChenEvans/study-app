<script lang="ts">
  // memory.feature (R230): your mnemonic systems and memory palaces, kept as notes to read.
  // Nothing here is scheduled. Palaces hold rooms, rooms hold loci in walking order.
  import { Castle, Check, Pencil, Plus, Trash2 } from "@lucide/svelte";
  import { api, errorMessage, type Locus, type MemoryNotes, type MnemonicSystem, type Palace, type PalaceRoom, type SystemEntry } from "../lib/api";
  import { toast } from "../lib/celebrations.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import Seg from "../components/Seg.svelte";

  let notes = $state<MemoryNotes>({ systems: [], palaces: [] });
  let loaded = $state(false);
  let tab = $state<"systems" | "palaces">("systems");
  let editing = $state(false);
  let systemId = $state<string | null>(null);
  let palaceId = $state<string | null>(null);
  let roomId = $state<string | null>(null);

  const newId = () => (typeof crypto !== "undefined" && "randomUUID" in crypto ? crypto.randomUUID() : `${Date.now()}-${Math.random().toString(36).slice(2)}`);

  async function load() {
    try {
      notes = await api.memoryNotes();
    } catch (failure) {
      toast({ text: "Couldn't open your palaces", sub: errorMessage(failure), error: true });
    }
    systemId = notes.systems[0]?.id ?? null;
    palaceId = notes.palaces[0]?.id ?? null;
    roomId = notes.palaces[0]?.rooms[0]?.id ?? null;
    loaded = true;
  }
  load();

  // Saves a moment after the last change, so typing doesn't save on every key.
  let timer: ReturnType<typeof setTimeout> | undefined;
  let saveError = $state("");
  function changed() {
    clearTimeout(timer);
    timer = setTimeout(save, 500);
  }
  async function save() {
    try {
      await api.setMemoryNotes($state.snapshot(notes) as MemoryNotes);
      saveError = "";
    } catch (failure) {
      saveError = errorMessage(failure);
    }
  }

  // ---------- Systems ----------
  const system = $derived(notes.systems.find((s) => s.id === systemId) ?? null);
  const pad = (n: number, digits: number) => String(n).padStart(digits, "0");
  const range = (digits: number) => (digits === 1 ? "0–9" : digits === 2 ? "00–99" : "000–999");
  // A 000–999 system shows a hundred keys at a time.
  let hundred = $state(0);
  const keys = $derived.by(() => {
    if (!system) return [];
    const total = 10 ** system.digits;
    const start = system.digits === 3 ? hundred * 100 : 0;
    const end = system.digits === 3 ? start + 100 : total;
    const out: string[] = [];
    for (let n = start; n < end; n++) out.push(pad(n, system.digits));
    return out;
  });
  const entryFor = (key: string): SystemEntry | undefined => system?.entries.find((entry) => entry.key === key);

  function setField(key: string, field: keyof Omit<SystemEntry, "key">, value: string) {
    if (!system) return;
    let entry = system.entries.find((e) => e.key === key);
    if (!entry) {
      entry = { key, person: "", action: "", object: "", why: "" };
      system.entries.push(entry);
      entry = system.entries[system.entries.length - 1];
    }
    entry[field] = value;
    // An entry left empty isn't kept.
    system.entries = system.entries.filter((e) => e.person || e.action || e.object || e.why);
    system.entries.sort((a, b) => a.key.localeCompare(b.key));
    changed();
  }

  let adding = $state<null | "system" | "palace" | "room">(null);
  let draftName = $state("");
  let draftDigits = $state<1 | 2 | 3>(1);
  let draftMode = $state<"single" | "pao">("pao");
  let draftLayout = $state<"free" | "grid54">("free");
  let formError = $state("");

  function openAdd(kind: "system" | "palace" | "room") {
    adding = kind;
    draftName = "";
    formError = "";
  }

  // The 54 squares of a grid room: floor, the four walls clockwise from the left, then the ceiling,
  // each read left to right, top to bottom.
  const FACES = ["Floor", "Left wall", "Far wall", "Right wall", "Near wall", "Ceiling"];
  const gridLoci = (): Locus[] => FACES.flatMap((face) => Array.from({ length: 9 }, (_, i) => ({ spot: `${face} ${i + 1}`, scene: "", means: "" })));

  function confirmAdd(event: SubmitEvent) {
    event.preventDefault();
    const name = draftName.trim();
    if (!name) {
      formError = "Give it a name.";
      return;
    }
    if (adding === "system") {
      const created: MnemonicSystem = { id: newId(), name, digits: draftDigits, mode: draftMode, rule: "", entries: [] };
      notes.systems.push(created);
      systemId = created.id;
      hundred = 0;
    } else if (adding === "palace") {
      const created: Palace = { id: newId(), name, rooms: [] };
      notes.palaces.push(created);
      palaceId = created.id;
      roomId = null;
    } else if (adding === "room" && palace) {
      const created: PalaceRoom = { id: newId(), name, layout: draftLayout, loci: draftLayout === "grid54" ? gridLoci() : [] };
      palace.rooms.push(created);
      roomId = created.id;
    }
    adding = null;
    editing = true;
    changed();
  }

  let deleting = $state<null | { kind: "system" | "palace" | "room"; name: string }>(null);
  function confirmDelete() {
    if (!deleting) return;
    if (deleting.kind === "system") {
      notes.systems = notes.systems.filter((s) => s.id !== systemId);
      systemId = notes.systems[0]?.id ?? null;
    } else if (deleting.kind === "palace") {
      notes.palaces = notes.palaces.filter((p) => p.id !== palaceId);
      palaceId = notes.palaces[0]?.id ?? null;
      roomId = notes.palaces.find((p) => p.id === palaceId)?.rooms[0]?.id ?? null;
    } else if (palace) {
      palace.rooms = palace.rooms.filter((r) => r.id !== roomId);
      roomId = palace.rooms[0]?.id ?? null;
    }
    deleting = null;
    changed();
  }

  // Try a number: split into keys of the system's size. In a PAO system each run of three keys
  // is one image, the first key's person doing the second's action with the third's object.
  let trial = $state("");
  const decoded = $derived.by(() => {
    if (!system) return [];
    const digits = trial.replace(/\D/g, "");
    if (!digits) return [];
    const chunks: string[] = [];
    for (let i = 0; i < digits.length; i += system.digits) chunks.push(digits.slice(i, i + system.digits).padEnd(system.digits, "0"));
    const say = (key: string, field: "person" | "action" | "object") => {
      const entry = entryFor(key);
      return (field === "person" ? entry?.person : entry?.[field]) || `[${key}]`;
    };
    if (system.mode === "single") return chunks.map((key) => say(key, "person"));
    const out: string[] = [];
    for (let i = 0; i < chunks.length; i += 3) {
      const [p, a, o] = chunks.slice(i, i + 3);
      out.push([say(p, "person"), a !== undefined ? say(a, "action") : "", o !== undefined ? say(o, "object") : ""].filter(Boolean).join(", "));
    }
    return out;
  });

  // ---------- Palaces ----------
  const palace = $derived(notes.palaces.find((p) => p.id === palaceId) ?? null);
  const room = $derived(palace?.rooms.find((r) => r.id === roomId) ?? null);
  let revealed = $state(0);
  $effect(() => {
    roomId;
    revealed = 0;
  });

  function pickPalace(id: string) {
    palaceId = id;
    roomId = notes.palaces.find((p) => p.id === id)?.rooms[0]?.id ?? null;
  }
  function addLocus() {
    room?.loci.push({ spot: "", scene: "", means: "" });
    changed();
  }
  function removeLocus(index: number) {
    room?.loci.splice(index, 1);
    changed();
  }
</script>

<div class="mx-auto max-w-6xl px-4 pb-16 sm:px-8">
  <PageHeader title="Memory Palaces" subtitle="Your number systems and palaces, kept as notes to read.">
    <Seg label="Show" options={[{ value: "systems", label: "Systems" }, { value: "palaces", label: "Palaces" }]} bind:value={tab} />
    <button class="btn {editing ? 'btn-success' : 'btn-ghost'}" aria-pressed={editing} onclick={() => (editing = !editing)}>
      {#if editing}<Check class="size-4" />Done{:else}<Pencil class="size-4" />Edit{/if}
    </button>
  </PageHeader>
  {#if saveError}<p role="alert" class="mb-4 text-sm text-error">Couldn't save: {saveError}</p>{/if}

  {#if !loaded}
    <p class="text-muted">Opening…</p>
  {:else if tab === "systems"}
    <div class="flex flex-wrap items-center gap-2" role="group" aria-label="Your systems">
      {#each notes.systems as s (s.id)}
        <button class="btn btn-sm {s.id === systemId ? 'btn-neutral' : 'btn-ghost'}" aria-pressed={s.id === systemId} onclick={() => { systemId = s.id; hundred = 0; }}>{s.name} · {range(s.digits)}</button>
      {/each}
      <button class="btn btn-sm btn-ghost" onclick={() => openAdd("system")}><Plus class="size-4" />New system</button>
    </div>

    {#if !system}
      <div class="panel mt-6 max-w-lg p-10">
        <span class="well" aria-hidden="true"><Castle class="size-5" /></span>
        <h2 class="mt-6 text-xl font-semibold">No systems yet</h2>
        <p class="mt-2 text-muted">Add a 0–9, 00–99 or 000–999 system, with one image a key or a person, action and object.</p>
        <button class="btn btn-primary mt-6" onclick={() => openAdd("system")}><Plus class="size-4" />Add your first system</button>
      </div>
    {:else}
      <section class="mt-6" aria-label={system.name}>
        {#if editing}
          <div class="grid gap-4 sm:grid-cols-2">
            <label class="block"><span class="text-sm font-semibold">Name</span><input class="input mt-1 w-full" bind:value={system.name} oninput={changed} /></label>
            <label class="block"><span class="text-sm font-semibold">Rule</span><input class="input mt-1 w-full" placeholder="How a key becomes its image…" bind:value={system.rule} oninput={changed} /></label>
          </div>
        {:else}
          <h2 class="text-2xl font-extrabold">{system.name}</h2>
          <p class="mt-1 text-muted">{system.rule || "No rule written yet"} · {system.mode === "pao" ? "Person, action, object" : "One image a key"} · keys {range(system.digits)}</p>
        {/if}

        <form class="mt-4 flex flex-wrap items-center gap-3" onsubmit={(e) => e.preventDefault()}>
          <label for="memory-trial" class="font-semibold">Try a number</label>
          <input id="memory-trial" class="input input-sm w-40 tabular-nums" inputmode="numeric" bind:value={trial} />
          {#if decoded.length}<p class="text-[15px]" aria-live="polite">{decoded.join(" → ")}</p>{/if}
        </form>

        {#if system.digits === 3}
          <label class="mt-4 inline-flex items-center gap-2"><span class="text-sm font-semibold">Keys</span>
            <select class="select select-sm" bind:value={hundred}>
              {#each Array.from({ length: 10 }, (_, i) => i) as h (h)}<option value={h}>{pad(h * 100, 3)}–{pad(h * 100 + 99, 3)}</option>{/each}
            </select>
          </label>
        {/if}

        <div class="panel pane mt-4 overflow-x-auto">
          <table class="rows" aria-label="Keys in {system.name}">
            <thead><tr>
              <th><span>Key</span></th>
              <th><span>{system.mode === "pao" ? "Person" : "Image"}</span></th>
              {#if system.mode === "pao"}<th><span>Action</span></th><th><span>Object</span></th>{/if}
              <th><span>Why</span></th>
            </tr></thead>
            <tbody>
              {#each keys as key (key)}
                {@const entry = entryFor(key)}
                <tr>
                  <td class="font-extrabold tabular-nums">{key}</td>
                  {#if editing}
                    <td><input class="input input-sm w-full" aria-label="{system.mode === 'pao' ? 'Person' : 'Image'} for {key}" value={entry?.person ?? ""} oninput={(e) => setField(key, "person", e.currentTarget.value)} /></td>
                    {#if system.mode === "pao"}
                      <td><input class="input input-sm w-full" aria-label="Action for {key}" value={entry?.action ?? ""} oninput={(e) => setField(key, "action", e.currentTarget.value)} /></td>
                      <td><input class="input input-sm w-full" aria-label="Object for {key}" value={entry?.object ?? ""} oninput={(e) => setField(key, "object", e.currentTarget.value)} /></td>
                    {/if}
                    <td><input class="input input-sm w-full" aria-label="Why for {key}" value={entry?.why ?? ""} oninput={(e) => setField(key, "why", e.currentTarget.value)} /></td>
                  {:else}
                    <td data-label={system.mode === "pao" ? "Person" : "Image"} class="font-bold">{entry?.person || "Not set"}</td>
                    {#if system.mode === "pao"}<td data-label="Action">{entry?.action || "Not set"}</td><td data-label="Object">{entry?.object || "Not set"}</td>{/if}
                    <td data-label="Why" class="text-muted">{entry?.why ?? ""}</td>
                  {/if}
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if editing}<button class="btn btn-ghost btn-sm mt-4 text-error" onclick={() => (deleting = { kind: "system", name: system.name })}><Trash2 class="size-4" />Delete system…</button>{/if}
      </section>
    {/if}
  {:else}
    <div class="flex flex-wrap items-center gap-2" role="group" aria-label="Your palaces">
      {#each notes.palaces as p (p.id)}
        <button class="btn btn-sm {p.id === palaceId ? 'btn-neutral' : 'btn-ghost'}" aria-pressed={p.id === palaceId} onclick={() => pickPalace(p.id)}>{p.name}</button>
      {/each}
      <button class="btn btn-sm btn-ghost" onclick={() => openAdd("palace")}><Plus class="size-4" />New palace</button>
    </div>

    {#if !palace}
      <div class="panel mt-6 max-w-lg p-10">
        <span class="well" aria-hidden="true"><Castle class="size-5" /></span>
        <h2 class="mt-6 text-xl font-semibold">No palaces yet</h2>
        <p class="mt-2 text-muted">A palace holds rooms, and each room holds its loci in the order you walk them.</p>
        <button class="btn btn-primary mt-6" onclick={() => openAdd("palace")}><Plus class="size-4" />Add your first palace</button>
      </div>
    {:else}
      {#if editing}
        <label class="mt-6 block max-w-md"><span class="text-sm font-semibold">Palace name</span><input class="input mt-1 w-full" bind:value={palace.name} oninput={changed} /></label>
      {/if}
      <div class="mt-6 flex flex-wrap items-center gap-2" role="group" aria-label="Rooms in {palace.name}">
        {#each palace.rooms as r, i (r.id)}
          <button class="btn btn-sm {r.id === roomId ? 'btn-neutral' : 'btn-ghost'}" aria-pressed={r.id === roomId} onclick={() => (roomId = r.id)}>{i + 1} · {r.name}{r.layout === "grid54" ? " · grid" : ""}</button>
        {/each}
        <button class="btn btn-sm btn-ghost" onclick={() => { openAdd("room"); draftLayout = "free"; }}><Plus class="size-4" />Room</button>
      </div>

      {#if room}
        <section class="mt-6" aria-label={room.name}>
          <div class="flex flex-wrap items-end justify-between gap-3">
            {#if editing}
              <label class="block"><span class="text-sm font-semibold">Room name</span><input class="input mt-1" bind:value={room.name} oninput={changed} /></label>
            {:else}
              <h2 class="text-2xl font-extrabold">{room.name}</h2>
              <div class="flex flex-wrap gap-2">
                <button class="btn btn-primary btn-sm" disabled={revealed >= room.loci.length} onclick={() => (revealed = Math.min(revealed + 1, room.loci.length))}>Reveal next</button>
                <button class="btn btn-ghost btn-sm" onclick={() => (revealed = room.loci.length)}>Reveal all</button>
                <button class="btn btn-ghost btn-sm" onclick={() => (revealed = 0)}>Hide all</button>
              </div>
            {/if}
          </div>

          <ol class="mt-4 flex flex-col gap-2" aria-label="Loci in {room.name}">
            {#each room.loci as locus, i (i)}
              <li class="panel flex items-start gap-4 p-4">
                <span class="well shrink-0 tabular-nums font-extrabold" aria-hidden="true">{i + 1}</span>
                <div class="min-w-0 flex-1">
                  {#if editing}
                    <div class="grid gap-2 sm:grid-cols-3">
                      <input class="input input-sm w-full" aria-label="Spot {i + 1}" placeholder="Spot…" bind:value={locus.spot} oninput={changed} />
                      <input class="input input-sm w-full sm:col-span-2" aria-label="Scene {i + 1}" placeholder="Scene…" bind:value={locus.scene} oninput={changed} />
                      <input class="input input-sm w-full sm:col-span-3" aria-label="What locus {i + 1} holds" placeholder="What it holds…" bind:value={locus.means} oninput={changed} />
                    </div>
                  {:else}
                    <p class="font-extrabold">{locus.spot || `Locus ${i + 1}`}{#if (i + 1) % 5 === 0}<span class="chip chip-primary ml-2">Landmark</span>{/if}</p>
                    {#if i < revealed}
                      <p class="mt-1 text-[15px]">{locus.scene || "No scene yet"}</p>
                      {#if locus.means}<p class="mt-0.5 text-sm text-muted">{locus.means}</p>{/if}
                    {:else}
                      <p class="mt-1 text-sm italic text-muted">Hidden, walk it in your head first</p>
                    {/if}
                  {/if}
                </div>
                {#if editing}<button class="btn btn-quiet btn-sm btn-square" aria-label="Remove locus {i + 1}" onclick={() => removeLocus(i)}><Trash2 class="size-4" /></button>{/if}
              </li>
            {:else}
              <li class="text-muted">No loci yet. {#if !editing}Press Edit to add some.{/if}</li>
            {/each}
          </ol>
          {#if editing}
            <div class="mt-4 flex flex-wrap gap-2">
              <button class="btn btn-ghost btn-sm" onclick={addLocus}><Plus class="size-4" />Add locus</button>
              <button class="btn btn-ghost btn-sm text-error" onclick={() => (deleting = { kind: "room", name: room.name })}><Trash2 class="size-4" />Delete room…</button>
            </div>
          {/if}
        </section>
      {:else}
        <p class="mt-6 text-muted">No rooms yet. Add one to start placing loci.</p>
      {/if}
      {#if editing}<button class="btn btn-ghost btn-sm mt-6 text-error" onclick={() => (deleting = { kind: "palace", name: palace.name })}><Trash2 class="size-4" />Delete palace…</button>{/if}
    {/if}
  {/if}
</div>

{#if adding}
  <dialog open class="modal modal-open" aria-labelledby="memory-add-title">
    <form class="modal-box max-w-md" onsubmit={confirmAdd}>
      <h3 id="memory-add-title" class="text-lg font-semibold">{adding === "system" ? "New system" : adding === "palace" ? "New palace" : "New room"}</h3>
      <label class="mt-6 block"><span class="text-sm font-semibold">Name</span><input class="input mt-1 w-full" bind:value={draftName} /></label>
      {#if adding === "system"}
        <label class="mt-4 block"><span class="text-sm font-semibold">Keys</span>
          <select class="select mt-1 w-full" bind:value={draftDigits}><option value={1}>0–9</option><option value={2}>00–99</option><option value={3}>000–999</option></select>
        </label>
        <label class="mt-4 block"><span class="text-sm font-semibold">Each key is</span>
          <select class="select mt-1 w-full" bind:value={draftMode}><option value="pao">A person, action and object</option><option value="single">One image</option></select>
        </label>
      {:else if adding === "room"}
        <label class="mt-4 block"><span class="text-sm font-semibold">Layout</span>
          <select class="select mt-1 w-full" bind:value={draftLayout}><option value="free">Spots I pick</option><option value="grid54">Grid: 9 squares on each wall, floor and ceiling</option></select>
        </label>
      {/if}
      {#if formError}<p role="alert" class="mt-4 text-sm text-error">{formError}</p>{/if}
      <div class="modal-action">
        <button type="button" class="btn btn-ghost" onclick={() => (adding = null)}>Cancel</button>
        <button type="submit" class="btn btn-primary">Add</button>
      </div>
    </form>
  </dialog>
{/if}

{#if deleting}
  <dialog open class="modal modal-open" aria-labelledby="memory-delete-title">
    <div class="modal-box max-w-md">
      <h3 id="memory-delete-title" class="text-lg font-semibold">Delete {deleting.name}?</h3>
      <p class="mt-2 text-muted">{deleting.kind === "palace" ? "Its rooms and loci go too." : deleting.kind === "room" ? "Its loci go too." : "Every key in it goes too."} This can't be undone.</p>
      <div class="modal-action">
        <button class="btn btn-ghost" onclick={() => (deleting = null)}>Cancel</button>
        <button class="btn btn-error" onclick={confirmDelete}>Delete</button>
      </div>
    </div>
  </dialog>
{/if}
