export type Screen = "overview" | "calendar" | "quizzes" | "topics" | "transfer" | "cards" | "recall" | "projects" | "memory" | "bibliography" | "history" | "search" | "setup" | "data" | "settings";

const screens: Screen[] = ["overview", "calendar", "quizzes", "topics", "transfer", "cards", "recall", "projects", "memory", "bibliography", "history", "search", "setup", "data", "settings"];

/** Screen from a location hash like "#topics", falling back to the overview. */
export function screenFromHash(hash: string): Screen {
  const name = hash.replace(/^#/, "") as Screen;
  return screens.includes(name) ? name : "overview";
}
