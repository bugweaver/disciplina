import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const tracks = [
  ["src-tauri/resources/default-rain.mp3", "resources/default-rain.mp3", "defaults/default-rain.mp3"],
  ["src-tauri/resources/default-phase.wav", "resources/default-phase.wav", "defaults/default-phase.wav"],
];

const resources = {};
for (const [disk, key, target] of tracks) {
  if (existsSync(join(root, disk))) resources[key] = target;
}

const args = process.argv.slice(2);
if (Object.keys(resources).length > 0) {
  const dir = mkdtempSync(join(tmpdir(), "disciplina-audio-"));
  const config = join(dir, "audio.json");
  writeFileSync(config, JSON.stringify({ bundle: { resources } }));
  args.push("--config", config);
}

const bin = join(
  root,
  "node_modules",
  ".bin",
  process.platform === "win32" ? "tauri.cmd" : "tauri",
);
const child = spawn(bin, args, {
  cwd: root,
  stdio: "inherit",
  shell: process.platform === "win32",
});
child.on("exit", (code, signal) => {
  if (signal) {
    process.kill(process.pid, signal);
    return;
  }
  process.exit(code ?? 1);
});
