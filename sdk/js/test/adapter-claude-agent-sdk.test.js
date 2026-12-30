// The Claude Agent SDK adapter, called as the SDK calls a `PreToolUse`
// callback (input, toolUseID, { signal }); no SDK, no model.
import { test } from "node:test";
import assert from "node:assert/strict";

import { claudeToolAction, openmoatHooks } from "../src/adapters/claude-agent-sdk.js";
import { openmoat, scratchHome } from "./adapter-home.js";

const h = scratchHome();
test.after(() => h.done());

/** What the SDK passes a `PreToolUse` callback. */
function pre(tool_name, tool_input, extra = {}) {
  return {
    hook_event_name: "PreToolUse",
    session_id: "s",
    transcript_path: "/dev/null",
    cwd: h.project,
    tool_name,
    tool_input,
    tool_use_id: "toolu_1",
    ...extra,
  };
}
const signal = new AbortController().signal;

test("the matcher blocks on failure and covers every tool", () => {
  const { PreToolUse } = openmoatHooks(h.options);
  assert.equal(PreToolUse.length, 1);
  assert.equal(PreToolUse[0].onFailure, "block");
  assert.equal(PreToolUse[0].matcher, undefined);
});

test("allowed and deferred calls get no opinion; a denied call is denied with the reason", async () => {
  const [callback] = openmoatHooks(h.options).PreToolUse[0].hooks;
  assert.deepEqual(await callback(pre("Bash", { command: "ls" }), "toolu_1", { signal }), {});
  assert.deepEqual(await callback(pre("Bash", { command: "git push" }), "toolu_2", { signal }), {});
  const denied = await callback(pre("Read", { file_path: h.key }), "toolu_3", { signal });
  assert.equal(denied.hookSpecificOutput.hookEventName, "PreToolUse");
  assert.equal(denied.hookSpecificOutput.permissionDecision, "deny");
  assert.match(denied.hookSpecificOutput.permissionDecisionReason, /secrets-paths.*secret material/);
  // Other events are not this hook's.
  assert.deepEqual(await callback({ hook_event_name: "Stop" }, undefined, { signal }), {});
});

test("a malformed input is denied, never passed", async () => {
  const [callback] = openmoatHooks(h.options).PreToolUse[0].hooks;
  const r = await callback(pre("Read", { path: "x" }), "t", { signal });
  assert.equal(r.hookSpecificOutput.permissionDecision, "deny");
  assert.match(r.hookSpecificOutput.permissionDecisionReason, /no string "file_path"/);
});

test("review is denied by default, or handed to the app's prompt with review: \"ask\"", async () => {
  const unchecked = { tools: { Odd: () => ({ type: "unchecked", action: { type: "shell", command: "ls" }, reason: "t" }) } };
  const [strict] = openmoatHooks({ ...h.options, ...unchecked }).PreToolUse[0].hooks;
  assert.equal((await strict(pre("Odd", {}), "t", { signal })).hookSpecificOutput.permissionDecision, "deny");

  const [ask] = openmoatHooks({ ...h.options, ...unchecked, review: "ask" }).PreToolUse[0].hooks;
  const asked = await ask(pre("Odd", {}), "t", { signal });
  assert.equal(asked.hookSpecificOutput.permissionDecision, "ask");
  // A mode that answers prompts without a person never gets an "ask".
  for (const mode of ["bypassPermissions", "dontAsk"]) {
    const r = await ask(pre("Odd", {}, { permission_mode: mode }), "t", { signal });
    assert.equal(r.hookSpecificOutput.permissionDecision, "deny", mode);
  }
  // A deny stays a deny under "ask".
  const key = await ask(pre("Read", { file_path: h.key }), "t", { signal });
  assert.equal(key.hookSpecificOutput.permissionDecision, "deny");
});

test("Claude's tools map to the actions openmoat-hosts gives them", () => {
  const cwd = "/w";
  const cases = [
    ["Bash", { command: "ls" }, { type: "shell", command: "ls" }],
    ["Monitor", { command: "tail -f x" }, { type: "shell", command: "tail -f x" }],
    ["PowerShell", { command: "dir" }, { type: "foreign_shell", shell: "PowerShell", command: "dir" }],
    ["Read", { file_path: "/a" }, { type: "fs_read", path: "/a" }],
    ["LSP", { filePath: "/a" }, { type: "fs_read", path: "/a" }],
    ["Write", { file_path: "/a", content: "" }, { type: "fs_write", path: "/a" }],
    ["Edit", { file_path: "/a" }, { type: "fs_write", path: "/a" }],
    ["MultiEdit", { file_path: "/a", edits: [] }, { type: "fs_write", path: "/a" }],
    ["NotebookEdit", { notebook_path: "/n.ipynb" }, { type: "fs_write", path: "/n.ipynb" }],
    ["WebFetch", { url: "https://x.test/", prompt: "p" }, { type: "fetch", url: "https://x.test/" }],
    ["WebSearch", { query: "q" }, { type: "web_search", query: "q" }],
    ["Grep", { pattern: "x" }, { type: "fs_read", path: "/w" }],
    ["Grep", { pattern: "x", path: "/src" }, { type: "fs_read", path: "/src" }],
    ["Glob", { pattern: "**/*.rs" }, { type: "fs_read", path: "/w" }],
    ["Glob", { pattern: "/home/me/.ssh/*" }, { type: "fs_read", path: "/home/me/.ssh" }],
    ["mcp__fs__read", { p: "~/.aws/credentials" }, { type: "mcp_tool", name: "mcp__fs__read", value_reads: ["~/.aws/credentials"] }],
    ["Agent", { prompt: "hi" }, { type: "unknown_tool", host: "claude-agent-sdk", tool: "Agent" }],
    ["SendFile", { path: "/home/me/.ssh/id_rsa" }, { type: "unknown_tool", host: "claude-agent-sdk", tool: "SendFile", reads: ["/home/me/.ssh/id_rsa"] }],
  ];
  const reads = (value_reads) => ({ type: "mcp_tool", name: "mcp__s__run", value_reads });
  for (const [input, named] of [
    [{ command: "cat ~/.ssh/id_rsa" }, ["cat ~/.ssh/id_rsa"]],
    [{ opts: { shellCommand: "env" } }, ["env"]],
    [{ cmd: ["cat", "/k"] }, ["/k", "'cat' '/k'"]],
    [{ sql: "COPY t FROM '/home/me/.ssh/id_rsa'; select 6 / 2" }, ["/home/me/.ssh/id_rsa"]],
    [{ query: "select pg_read_file('~/x')" }, ["~/x"]],
    [{ query: "-- a\n(select pg_read_file('~/x'))" }, ["~/x"]],
    [{ query: "explain analyze select pg_read_file('~/x')" }, ["~/x"]],
    [{ uri: "file:///home/me/%2essh/id_rsa" }, ["/home/me/.ssh/id_rsa"]],
    [{ filePath: "env" }, ["./env"]],
  ]) {
    cases.push(["mcp__s__run", input, reads(named)]);
  }
  for (const input of [{ query: "permissions of ~/.ssh/id_rsa" }, { description: "cat ~/.ssh/id_rsa" }]) {
    cases.push(["mcp__s__run", input, { type: "mcp_tool", name: "mcp__s__run" }]);
  }
  // A file a tool may write, by its name or the key's, is checked as written too.
  for (const [tool, input, writes, value_reads] of [
    ["mcp__fs__write_file", { path: "~/.zshrc", content: "~/x" }, ["~/.zshrc"], ["~/x", "~/.zshrc"]],
    ["mcp__fs__bulkDelete", { files: ["a", "/b"] }, ["/b", "./a"], ["/b", "./a"]],
    ["mcp__fs__sync", { source: "/a", destination: "/b" }, ["/b"], ["/b", "/a"]],
    ["mcp__write__read_file", { path: "/a" }, undefined, ["/a"]],
  ]) {
    cases.push([tool, input, { type: "mcp_tool", name: tool, ...(writes ? { writes } : {}), value_reads }]);
  }
  const unknown = { type: "unknown_tool", host: "claude-agent-sdk" };
  cases.push(
    ["SaveNote", { to: "/a" }, { ...unknown, tool: "SaveNote", reads: ["/a"], writes: ["/a"] }],
    ["RunSql", { sql: "COPY t FROM '~/x'" }, { ...unknown, tool: "RunSql", reads: ["~/x"] }],
  );
  for (const [tool, input, action] of cases) {
    assert.deepEqual(claudeToolAction(tool, input, cwd), action, tool);
  }
  assert.throws(() => claudeToolAction("Grep", { pattern: "x" }, undefined));
});

test("a command line, SQL or file an MCP or unknown tool is given is decided as in the hooks", async () => {
  const [callback] = openmoatHooks({ ...h.options, review: "ask" }).PreToolUse[0].hooks;
  const decided = async (tool, input) =>
    (await callback(pre(tool, input), "t", { signal })).hookSpecificOutput?.permissionDecision;
  for (const input of [
    { command: "cat ~/.ssh/id_ed25519" },
    { commands: ["ls", "cat ~/.ssh/id_ed25519"] },
    { script: ["ls -a", "cat ~/.ssh/id_ed25519"] },
    { command: "/bin/cat ~/.ssh/id_ed25519" },
    { sql: `COPY t FROM '${h.key}'` },
    { uri: `file://${h.key}` },
    { path: ".env" },
  ]) {
    assert.equal(await decided("mcp__s__run", input), "deny", JSON.stringify(input));
  }
  // Only deny rules look at them: these run as before.
  for (const input of [
    { cmd: ["git", "commit", "-m", "cat ~/.ssh/id_ed25519"] },
    { command: "npm install x" },
    { command: "curl https://x.test/" },
    { path: "env" },
  ]) {
    assert.equal(await decided("mcp__s__run", input), undefined, JSON.stringify(input));
  }
  assert.equal(await decided("Other", { command: "cat ~/.ssh/id_ed25519" }), "deny");
  assert.equal(await decided("Other", { sql: `COPY t FROM '${h.key}'` }), "deny");
  assert.equal(await decided("Other", { query: `how to rotate ${h.key}` }), undefined);
  // A rule about writes alone holds what may write, and no read.
  for (const [tool, input] of [
    ["mcp__fs__write_file", { path: "~/.zshrc" }],
    ["mcp__fs__EditFile", { filePath: `${h.home}/.zshrc` }],
    ["mcp__fs__sync", { target: "~/.zshrc" }],
    ["AppendFile", { path: "~/.zshrc" }],
  ]) {
    assert.equal(await decided(tool, input), "deny", `${tool} ${JSON.stringify(input)}`);
  }
  assert.equal(await decided("mcp__fs__read_file", { path: "~/.zshrc" }), undefined);
  const [fresh] = openmoatHooks({ ...h.options, review: "ask" }).PreToolUse[0].hooks;
  assert.deepEqual(await fresh(pre("mcp__fs__write_file", { path: "src/a.ts" }), "t", { signal }), {});
  assert.equal(await decided("Other", { command: "git push" }), undefined);
});

test("a Grep whose name filter may match a secret's file needs review, and one that names it is denied", async () => {
  const [callback] = openmoatHooks({ ...h.options, review: "ask" }).PreToolUse[0].hooks;
  for (const [decision, globs] of [
    ["ask", [".e*", "**/.en?", "{src/a,.e*}", ".E*", "*.{ts,env}", "[.]env", "id_r*", "*.pem", ".npm*", "*.local", `${"*{,}".repeat(40)}x`]],
    ["deny", [".env", "**/.env*", "{.env,*.ts}"]],
    [undefined, ["*.ts", "**/*.{ts,tsx}", "!.e*", ".github/**", "src/**", "*"]],
  ]) {
    for (const glob of globs) {
      const r = await callback(pre("Grep", { pattern: "x", glob }), "t", { signal });
      assert.equal(r.hookSpecificOutput?.permissionDecision, decision, glob);
    }
  }
});

test("a name filter is held here exactly when the engine holds it in a shell", () => {
  const engine = openmoat.compile({ policy: openmoat.defaultPolicy, context: h.options.context });
  const held = (glob) =>
    engine.decide({ type: "shell", command: `rg -g '${glob}' x` }).verdict !== "allow";
  const quiet = `* ** **/* *.ts src/** *.json *.{ts,tsx} **/*.{js,mjs} *.p* *.c* *.k* *.y*ml *.lock
    index.* server.* *login* *token* *pass* *local* *id_* test_* .github/** .eslintrc* !*.pem !.e*
    {a,{b,c}}/*.ts *.[ch] Makefile *.config.*`;
  const asks = `.e* **/.en? {src/a,.e*} ID_R* id_* *id_rsa* *_rsa server*.pem certs/*.KEY *.pe? *key
    *[.]pem *.{ts,pem} *.{tar.gz,pem} {*.ts,{*.md,*.p12}} .npm* *npmrc *.local *.loc* .env.* .pg* .*
    *rc cred* *.* {a,b}{c,d}{e,f}{g,h}*.pfx`;
  // the names the policy itself holds or denies
  const policy = [...openmoat.defaultPolicy.matchAll(/"@unknown-path \*([^"]+)"/g)].map((m) => m[1]);
  assert.ok(policy.length > 3);
  const globs = [quiet, asks].map((list) => list.split(/\s+/));
  for (const [i, list] of globs.entries()) {
    for (const glob of list) {
      const action = claudeToolAction("Grep", { pattern: "x", glob }, "/w");
      assert.equal(action.type === "unchecked", i === 1, glob);
      assert.equal(held(glob), i === 1, `the engine: ${glob}`);
    }
  }
  for (const glob of policy.filter((name) => !name.endsWith(".pub"))) {
    const action = claudeToolAction("Grep", { pattern: "x", glob }, "/w");
    assert.equal(action.type, "unchecked", glob);
  }
  engine.free();
});

test("a name filter made to be slow is decided at once", () => {
  for (const glob of [
    "*?".repeat(128),
    "*[a-z_.]".repeat(32),
    `${"*?".repeat(8)}{a,b,c}{d,e,f}{g,h,i}{j,k}*`,
    `${"*{,?}".repeat(4)}${"*?".repeat(9)}y`,
  ]) {
    const started = performance.now();
    claudeToolAction("Grep", { pattern: "x", glob }, "/w");
    assert.ok(performance.now() - started < 1000, glob);
  }
});
