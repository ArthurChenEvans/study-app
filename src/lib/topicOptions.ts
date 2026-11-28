import type { SelectOption, SelectValue } from "../components/Select.svelte";
import type { Id, ModuleRow, TopicRow } from "./api";

/** A module's full path, like "Computer Architecture › N2T", following its parents. */
export function modulePathOf(modules: ModuleRow[], id: Id | null): string {
  const byId = new Map(modules.map((module) => [module.id, module]));
  const names: string[] = [];
  const seen = new Set<Id>();
  for (let at = id === null ? undefined : byId.get(id); at && !seen.has(at.id); at = at.parent ? byId.get(at.parent) : undefined) {
    seen.add(at.id);
    names.unshift(at.name);
  }
  return names.join(" › ");
}

/** Topics for a dropdown: grouped under their module's full path (sub-modules too), in
 *  path order, so a long list stays easy to scan and same-named topics are told apart.
 *  Search matches the path as well as the name. */
export function topicOptions<V extends SelectValue>(topics: TopicRow[], modules: ModuleRow[], value: (topic: TopicRow) => V, noModule = "No module"): SelectOption[] {
  return topics
    .map((topic) => ({ topic, path: modulePathOf(modules, topic.module) || noModule }))
    .sort((a, b) => a.path.localeCompare(b.path) || a.topic.name.localeCompare(b.topic.name))
    .map(({ topic, path }) => ({ value: value(topic), label: topic.name, group: path }));
}

/** Search turns on once a list is long enough to need it. */
export const needsSearch = (count: number) => count > 8;

/** Modules for grouping topics. A list that can't load just shows topics ungrouped. */
export async function loadModules(load: () => Promise<ModuleRow[]> | ModuleRow[] | undefined): Promise<ModuleRow[]> {
  try {
    return (await load()) ?? [];
  } catch {
    return [];
  }
}
