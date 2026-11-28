import { describe, expect, it } from "vitest";
import { modulePathOf, topicOptions } from "./topicOptions";

const modules = [{ id: 1, name: "Computer Architecture" }, { id: 2, name: "N2T", parent: 1 }, { id: 3, name: "CS:APP", parent: 1 }];
const topic = (id: number, name: string, module: number | null) => ({ id, name, module, tags: [], question_count: 0, short_count: 0 });

describe("topic options", () => {
  it("groups topics under their full module path, in path order", () => {
    expect(modulePathOf(modules, 2)).toBe("Computer Architecture › N2T");
    const options = topicOptions([topic(1, "CPU", 2), topic(2, "CPU", 3), topic(3, "Loose", null)], modules, (row) => row.id);
    expect(options).toEqual([
      { value: 2, label: "CPU", group: "Computer Architecture › CS:APP" },
      { value: 1, label: "CPU", group: "Computer Architecture › N2T" },
      { value: 3, label: "Loose", group: "No module" },
    ]);
  });
});
