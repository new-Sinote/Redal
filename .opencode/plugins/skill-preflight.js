// Deterministic skill preflight.
//
// Models do not reliably load skills on their own (opencode#7418, #28648), so this
// plugin reads the current turn's user message and injects a short reminder naming
// the skill IDs that AGENTS.md section 3 requires. It only adds one system part;
// it never blocks a request and never calls a model.
//
// Hook: ctx.session.hook("context") — the event exposes { system, messages, agent, ... }.
// Keyword matching is deliberate: cheap, offline, and predictable.

const RULES = [
  [/\b(wgc|dxgi|d3d11|d3d|nv12|winrt|com|mft|nvenc|amf|qsv|capture|encoder|encode|wasapi|loopback|audio)\b/i,
    ["windows-native-media", "rust-unsafe-ffi"]],
  [/\b(ring ?buffer|gop|keyframe|idr|mux|mp4|aac|timestamp|qpc|decod(e|er))\b/i,
    ["realtime-media-pipeline", "rust-concurrency"]],
  [/\b(unsafe|ffi|raw pointer|win32)\b/i, ["rust-unsafe-ffi"]],
  [/\b(thread|threads|channel|queue|lock|mutex|deadlock|async|tokio|concurren\w*)\b/i,
    ["rust-concurrency"]],
  [/\b(perf|performance|fps|latency|profil\w*|benchmark|allocation|memory growth|frame time)\b/i,
    ["rust-performance"]],
  [/\b(test|tests|testing|nextest|fuzz|coverage|flaky)\b/i, ["rust-testing"]],
  [/\b(review|audit)\b/i, ["rust-code-review"]],
  [/\b(cargo\.toml|dependency|dependencies|crate|license|deny)\b/i,
    ["rust-dependencies", "rust-crate-discovery"]],
  [/\b(architecture|how does|where is|refactor|call graph|impact)\b/i, ["graphify"]],
  [/\b(adr|decision record|journal|vault|obsidian)\b/i, ["obsidian-markdown"]],
];

const MAX_SKILLS = 4;

function textOf(content) {
  if (typeof content === "string") return content;
  if (!Array.isArray(content)) return "";
  return content
    .map((p) => (p && typeof p === "object" && typeof p.text === "string" ? p.text : ""))
    .join(" ");
}

function lastUserText(messages) {
  if (!Array.isArray(messages)) return "";
  for (let i = messages.length - 1; i >= 0; i--) {
    const m = messages[i];
    if (m && m.role === "user") return textOf(m.content);
  }
  return "";
}

function skillsFor(text) {
  const ids = [];
  for (const [re, skills] of RULES) {
    if (re.test(text)) {
      for (const id of skills) if (!ids.includes(id)) ids.push(id);
      if (ids.length >= MAX_SKILLS) break;
    }
  }
  return ids.slice(0, MAX_SKILLS);
}

export default {
  id: "skill-preflight",
  async setup(ctx) {
    await ctx.session.hook("context", (event) => {
      try {
        const ids = skillsFor(lastUserText(event.messages));
        if (ids.length === 0) return;
        event.system.push({
          type: "text",
          text:
            "Skill preflight (AGENTS.md section 3): before answering or editing, load " +
            ids.map((id) => "`" + id + "`").join(", ") +
            " with the skill tool, and follow the reference files they point to.",
        });
      } catch {
        // A failed reminder must never break the turn.
      }
    });
  },
};
