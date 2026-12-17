import { render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../lib/api", async (original) => {
  const actual = await original<typeof import("../lib/api")>();
  return { ...actual, api: { memoryNotes: vi.fn(), setMemoryNotes: vi.fn() } };
});

import { api, type MemoryNotes } from "../lib/api";
import Memory from "./Memory.svelte";

const mocked = vi.mocked(api);
const notes: MemoryNotes = {
  systems: [{
    id: "s1", name: "Anime digits", digits: 1, mode: "pao", rule: "Japanese reading of the digit",
    entries: [
      { key: "1", person: "Ichigo", action: "cutting a strawberry", object: "a sword", why: "ichi" },
      { key: "2", person: "Nika", action: "bouncing on clouds", object: "a straw hat", why: "ni" },
      { key: "6", person: "Avatar Roku", action: "bending lava", object: "fire", why: "roku" },
    ],
  }],
  palaces: [{ id: "p1", name: "Home", rooms: [{ id: "r1", name: "Bedroom", layout: "free", loci: [{ spot: "Door", scene: "Ichigo bouncing on clouds, covered in fire", means: "126" }, { spot: "Bed", scene: "Zoro asleep", means: "0" }] }] }],
};

beforeEach(() => {
  vi.resetAllMocks();
  mocked.memoryNotes.mockResolvedValue(structuredClone(notes));
  mocked.setMemoryNotes.mockResolvedValue(undefined);
});

describe("Memory palaces (memory.feature, R230)", () => {
  it("shows a system's keys and decodes a number with person, action and object", async () => {
    render(Memory);
    expect(await screen.findByRole("heading", { name: "Anime digits" })).toBeInTheDocument();
    expect(screen.getByRole("cell", { name: "Ichigo" })).toBeInTheDocument();
    expect(screen.getAllByRole("row")).toHaveLength(11);
    await userEvent.type(screen.getByLabelText("Try a number"), "126");
    expect(screen.getByText("Ichigo, bouncing on clouds, fire")).toBeInTheDocument();
  });

  it("walks a room's loci one at a time", async () => {
    render(Memory);
    await screen.findByRole("heading", { name: "Anime digits" });
    await userEvent.click(screen.getByRole("radio", { name: "Palaces" }));
    expect(screen.getByRole("heading", { name: "Bedroom" })).toBeInTheDocument();
    expect(screen.queryByText("Ichigo bouncing on clouds, covered in fire")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Reveal next" }));
    expect(screen.getByText("Ichigo bouncing on clouds, covered in fire")).toBeInTheDocument();
    expect(screen.queryByText("Zoro asleep")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Reveal all" }));
    expect(screen.getByText("Zoro asleep")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Hide all" }));
    expect(screen.queryByText("Zoro asleep")).not.toBeInTheDocument();
  });

  it("adds a grid room with 54 squares and saves it", async () => {
    render(Memory);
    await screen.findByRole("heading", { name: "Anime digits" });
    await userEvent.click(screen.getByRole("radio", { name: "Palaces" }));
    await userEvent.click(screen.getByRole("button", { name: "Room" }));
    await userEvent.type(screen.getByLabelText("Name"), "Kitchen");
    await userEvent.selectOptions(screen.getByLabelText("Layout"), "grid54");
    await userEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(screen.getAllByRole("textbox", { name: /^Spot / })).toHaveLength(54);
    expect(screen.getByLabelText("Spot 1")).toHaveValue("Floor 1");
    expect(screen.getByLabelText("Spot 54")).toHaveValue("Ceiling 9");
    await vi.waitFor(() => expect(mocked.setMemoryNotes).toHaveBeenCalled(), { timeout: 2000 });
    const saved = mocked.setMemoryNotes.mock.calls.at(-1)![0];
    expect(saved.palaces[0].rooms.map((room) => room.name)).toEqual(["Bedroom", "Kitchen"]);
  });
});
