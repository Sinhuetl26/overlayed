// Run from apps/desktop with the dependencies listed in FOREGROUND-GAMES.md.
const { JSDOM } = require("jsdom");
const assert = require("node:assert/strict");
const dom = new JSDOM("<body/>", { pretendToBeVisual: true });
for (const key of [
  "window",
  "document",
  "HTMLElement",
  "Node",
  "Event",
  "MutationObserver",
  "getComputedStyle",
  "requestAnimationFrame",
  "cancelAnimationFrame",
])
  global[key] = dom.window[key];
const React = require("react");
const { render, screen, cleanup } = require("@testing-library/react");
const user = require("@testing-library/user-event").default.setup();
const { transformSync } = require("esbuild");
const fs = require("node:fs");
let os = "windows",
  saved = { enabled: false, games: [] },
  fail = false;
async function invoke(command, args) {
  if (command === "running_games") return ["NMS.exe"];
  if (command === "game_filter") return structuredClone(saved);
  assert.equal(command, "save_game_filter");
  if (fail) throw Error("write failed");
  saved = structuredClone(args.filter);
}
const blank = () => null;
const mocks = {
  "@/components/updater": { Updater: blank },
  "./account": { Account: blank },
  "./join-history": { JoinHistory: blank },
  "@/hooks/use-platform-info": { usePlatformInfo: () => ({ os }) },
  "@icons-pack/react-simple-icons": { SiX: blank, SiDiscord: blank, SiTwitch: blank },
  "@/utils/tw": { cn: () => "" },
  "@tauri-apps/api/core": { invoke },
};
function load(path) {
  const { code } = transformSync(fs.readFileSync(path, "utf8"), { loader: "tsx", jsx: "automatic", format: "cjs" });
  const mod = { exports: {} };
  new Function("module", "require", code)(mod, id => mocks[id] || require(id));
  return mod.exports;
}
mocks["@/components/ui/tabs"] = load("src/components/ui/tabs.tsx");
mocks["./games"] = load("src/views/settings/games.tsx");
const { SettingsView } = load("src/views/settings/index.tsx");
async function open() {
  render(React.createElement(SettingsView, { update: null }));
  await user.click(screen.getByRole("tab", { name: "Games" }));
  return screen.findByRole("checkbox");
}
async function main() {
  const toggle = await open();
  assert.equal(toggle.checked, false);
  await user.selectOptions(screen.getByRole("combobox"), "NMS.exe");
  const add = () => user.click(screen.getByText("Add"));
  await add();
  await user.click(toggle);
  assert.deepEqual(saved, { enabled: true, games: ["NMS.exe"] });
  const input = screen.getByLabelText("Executable");
  for (const bad of ["nms.EXE", "path/foo.exe", "game.txt"]) {
    await user.clear(input);
    await user.type(input, bad);
    await add();
    assert.ok(screen.getByRole("alert"));
    assert.equal(saved.games.length, 1);
  }
  await user.clear(input);
  await user.type(input, " VALORANT-Win64-Shipping.exe ");
  await add();
  cleanup();
  assert.equal((await open()).checked, true);
  const remove = screen.getByLabelText("Remove NMS.exe");
  fail = true;
  await user.click(remove);
  assert.ok(screen.getByRole("alert"));
  assert.equal(saved.games.length, 2);
  fail = false;
  await user.click(remove);
  await user.click(screen.getByRole("checkbox"));
  assert.deepEqual(saved, { enabled: false, games: ["VALORANT-Win64-Shipping.exe"] });
  cleanup();
  os = "linux";
  render(React.createElement(SettingsView, { update: null }));
  assert.equal(screen.queryByRole("tab", { name: "Games" }), null);
  cleanup();
  console.log("PASS Settings > Games: picker, toggle, validation, reload, failed save, remove, manual mode, OS gate");
}
main().catch(e => {
  console.error(e);
  process.exitCode = 1;
});
