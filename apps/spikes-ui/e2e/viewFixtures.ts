import { expect, type Locator, type Page } from "@playwright/test";
import { parse } from "smol-toml";

// Fixtures for the chart layout tests (chart-views.spec.ts, layout-editor.spec.ts): a small project folder with
// view files, the mocked desktop app that serves it (its writes recorded in `window.__written`), and helpers to
// open it, build its network and read the Run page's chart sections.

export const NETWORK = `(
neuron_types=[
    (name=pyramidal, threshold=10 mV, decay_time=20 ms, refractory_period=4 ms),
    (name=basket, extends=pyramidal, inhibitory=true, threshold=8 mV, decay_time=10 ms, refractory_period=2 ms),
],
synapse_types=[
    (name=excitatory, weight=uniform(0.2, 0.6), release=()),
    (name=inhibitory, weight=uniform(1, 2), release=()),
],
populations=[
    (name=exc, type=pyramidal, count=16, random=(box=(corner=[0, 0, 0], size=[100, 100, 100]))),
    (name=inh, type=basket, count=4, random=(box=(corner=[0, 0, 0], size=[100, 100, 100])), seed=2),
],
connections=[
    (from=exc, to=exc, pattern=fan_in, count=4, type=excitatory),
    (from=inh, to=exc, pattern=random, probability=0.3, type=inhibitory),
    (from=exc, to=inh, pattern=fan_in, count=4, type=excitatory),
],
)
`;

/** Two sources, one per assembly, as in engram-ei's three-assemblies. */
export const ASSEMBLIES_INPUTS = `
[[source]]
name = "cue A"
kind = "poisson"
neurons = { regex = "^exc-[0-7]$" }
hz = 30
mv = 12

[[source]]
name = "cue B"
kind = "poisson"
neurons = { regex = "^exc-([89]|1[0-5])$" }
hz = 30
mv = 12
`;

/** The same two sources, each on for a while (start and duration): the bands' periods. */
export const FULL_INPUTS = `
[[source]]
name = "cue A"
kind = "poisson"
neurons = { regex = "^exc-[0-7]$" }
hz = 30
mv = 12
start = "1 s"
duration = "2 s"

[[source]]
name = "cue B"
kind = "poisson"
neurons = { regex = "^exc-([89]|1[0-5])$" }
hz = 30
mv = 12
start = "4 s"
duration = "1 s"
`;

export const OTHER_INPUTS = `
[[source]]
name = "background"
kind = "poisson"
neurons = { prefix = "exc-" }
hz = 20
mv = 12
`;

/** Two assemblies and the inhibitory cells, in their colors; a 20 s window and its own stream settings. */
export const ASSEMBLIES_VIEW = `
name = "Three assemblies"
window_s = 20
legend = true

[stream]
buffer_ms = 40
update_ms = 32
keep_s = 60
cadence = false

[[style]]
names = ["A"]
color = "#1f77b4"

[[style]]
names = ["B"]
color = "#2ca02c"

[[style]]
regex = "^inh"
color = "#d62728"

[[chart]]
type = "raster"
title = "Excitatory cells"
neurons = { prefix = "exc-" }
max_rows = 300

[[chart]]
type = "rate"
title = "Assembly rates (Hz per neuron)"
group_by = "regex"
groups = [
  { name = "A", regex = "^exc-[0-7]$" },
  { name = "B", regex = "^exc-([89]|1[0-5])$" },
  { name = "inh", prefix = "inh-" },
]
aggregate = "mean"
bin_ms = 50
`;

/** A second layout: the rate first, one series per population as a sum, then a raster of the inhibitory cells,
 *  without legends. */
export const POPULATIONS_VIEW = `
name = "By population"
window_s = 1
legend = false

[stream]
buffer_ms = 100
update_ms = 64
keep_s = 30
cadence = true

[[chart]]
type = "rate"
title = "Spikes per second"
group_by = "population"
aggregate = "sum"

[[chart]]
type = "raster"
title = "Inhibitory cells"
neurons = { prefix = "inh-" }
`;

/** The other chart types, in a different order from today's page. */
export const FULL_VIEW = `
name = "Everything"
window_s = 5

[[style]]
prefix = "exc-"
color = "#1f77b4"

[[style]]
prefix = "inh-"
color = "#d62728"

[[chart]]
type = "membrane"
title = "Membranes"
neurons = { names = ["exc-0", "exc-9", "inh-0"] }
bands = true

[[chart]]
type = "network3d"
title = "Tissue"
color_by = "style"

[[chart]]
type = "weights"
title = "Weights"

[[chart]]
type = "modulators"
`;

export const PROJECT = `name = "layouts"
network = "network.boo"
inputs = ["assemblies.inputs.toml", "populations.inputs.toml", "full.inputs.toml", "other.inputs.toml"]
selected_inputs = "assemblies.inputs.toml"

[[views]]
network = "*"
inputs = "assemblies.inputs.toml"
file = "views/assemblies.view.toml"

[[views]]
network = "network.boo"
inputs = "populations.*"
file = "views/populations.view.toml"

[[views]]
network = "*"
inputs = "full.inputs.toml"
file = "views/full.view.toml"
`;

export const FILES: Record<string, string> = {
  "/p/layouts/project.toml": PROJECT,
  "/p/layouts/network.boo": NETWORK,
  "/p/layouts/assemblies.inputs.toml": ASSEMBLIES_INPUTS,
  "/p/layouts/populations.inputs.toml": ASSEMBLIES_INPUTS,
  "/p/layouts/full.inputs.toml": FULL_INPUTS,
  "/p/layouts/other.inputs.toml": OTHER_INPUTS,
  "/p/layouts/views/assemblies.view.toml": ASSEMBLIES_VIEW,
  "/p/layouts/views/populations.view.toml": POPULATIONS_VIEW,
  "/p/layouts/views/full.view.toml": FULL_VIEW,
};
export const FOLDER = "/p/layouts";

/** Today's layout, in order (chartView.ts's DEFAULT_VIEW). */
// (The modulators are controls: they sit with the run controls, above the charts, wherever the layout lists them.)
export const DEFAULT_TYPES = ["modulators", "network3d", "overview", "raster", "rate", "weights"];

/** The desktop app with the project folder in memory, and a real server as its engine. Writes land in `files` and
 *  are recorded in `window.__written`. Its git is a stand-in: `window.__git` holds its repositories (by top folder, with
 *  the last commit's files, and each commit), whether it's `installed`, why it refuses the next commit (`refuse`), and how
 *  many ms it takes for each answer (`delay`). Its `tokens` are the keychain; a remote takes only the token "good", and
 *  `incoming` is what the next fetch finds there (files by path, one commit each). */
export async function mockDesktop(page: Page, overrides: Record<string, string> = {}) {
  await page.addInitScript(
    ({ files, folder }) => {
      localStorage.setItem("spikes.recentProjects", JSON.stringify([folder]));
      localStorage.setItem("spikes.settings", JSON.stringify({ server: location.origin, theme: "light" }));
      const written: Record<string, string> = {};
      (window as any).__files = files;
      const dirs = new Set<string>();
      for (const path of Object.keys(files)) for (let d = path.replace(/\/[^/]*$/, ""); d.length > 1; d = d.replace(/\/[^/]*$/, "")) dirs.add(d);
      (window as any).__written = written;
      type FakeCommit = { id: string; paths: string[]; message: string; before: Record<string, string>; after: Record<string, string> };
      /** Another branch: `base` is what it and the one checked out had when they parted. */
      type FakeBranch = { head: Record<string, string>; base: Record<string, string>; log: FakeCommit[] };
      type Repo = { head: Record<string, string> | null; identity: { name: string; email: string } | null; log: FakeCommit[]; busy: string | null; branch: string; others: Record<string, FakeBranch>; conflicts: Record<string, { mine?: string; theirs?: string }>; merging: string | null; remote: string | null; upstream: { name: string; ahead: number; behind: number } | null };
      const fake = { installed: true, repos: {} as Record<string, Repo>, refuse: null as string | null, delay: 0, tokens: {} as Record<string, string>, incoming: {} as Record<string, string>, opened: 0 };
      (window as any).__git = fake;
      const inside = (path: string, dir: string) => path === dir || path.startsWith(`${dir}/`);
      const repoOf = (path: string) => Object.keys(fake.repos).find((root) => inside(path, root));
      const content = (path: string, text: string | undefined) =>
        text === undefined ? { kind: "missing" } : path.endsWith(".png") ? { kind: "image", mime: "image/png", base64: text } : path.endsWith(".arrow") ? { kind: "binary", size: text.length } : { kind: "text", text };
      const changes = (topic: string, repo: Repo) => {
        const at = (path: string) => path.slice(topic.length + 1);
        const paths = new Set([...Object.keys(files), ...Object.keys(repo.head ?? {})].filter((p) => inside(p, topic) && !p.includes("/.git/")));
        return [...paths]
          .filter((p) => files[p] !== repo.head?.[p] || p in repo.conflicts)
          .sort()
          .map((p) => ({ path: at(p), kind: p in repo.conflicts ? "conflicted" : repo.head?.[p] === undefined ? "added" : files[p] === undefined ? "deleted" : "modified" }));
      };
      const committed = (repo: Repo, paths: string[], message: string, before: Record<string, string>) => {
        const id = (0xabc0001 + repo.log.length).toString(16).padEnd(40, "0");
        repo.log.push({ id, paths, message, before, after: { ...repo.head } });
        if (repo.upstream) repo.upstream.ahead++;
        return id.slice(0, 7);
      };
      const put = (path: string, text: string | undefined) => {
        if (text === undefined) return void delete files[path];
        files[path] = text;
        for (let d = path.replace(/\/[^/]*$/, ""); d.length > 1; d = d.replace(/\/[^/]*$/, "")) dirs.add(d);
      };
      const gitCommand = (cmd: string, args: any) => {
        if (cmd === "git_check") return fake.installed ? { kind: "ready", version: "2.50.1" } : { kind: "missing" };
        const allowed = (url: string, token?: string | null) => {
          if (url.startsWith("https://") && (token ?? fake.tokens[url]) !== "good") throw "The remote refused. It needs an access token that may read this repository (and write to it, to push).";
        };
        if (cmd === "git_has_token") return args.url in fake.tokens;
        if (cmd === "git_remove_token") return void delete fake.tokens[args.url];
        if (cmd === "git_try_remote") return allowed(args.url, args.token);
        if (cmd === "git_clone") {
          allowed(args.url, args.token);
          if (args.token) fake.tokens[args.url] = args.token;
          for (const [path, text] of Object.entries(fake.incoming)) put(`${args.folder}/${path}`, text);
          const head = Object.fromEntries(Object.entries(files).filter(([p]) => inside(p, args.folder)));
          fake.repos[args.folder] = { head, identity: { name: "Test", email: "t@example.com" }, log: [], busy: null, branch: "main", others: {}, conflicts: {}, merging: null, remote: args.url, upstream: { name: "origin/main", ahead: 0, behind: 0 } };
          return null;
        }
        const { topic } = args;
        const root = repoOf(topic);
        if (cmd === "git_plan") return root ? { kind: "uses", root } : inside(topic, args.location) ? { kind: "creates", root: args.location } : { kind: "outside" };
        if (cmd === "git_set_up") {
          if (!root) fake.repos[args.location] = { head: null, identity: null, log: [], busy: null, branch: "main", others: {}, conflicts: {}, merging: null, remote: null, upstream: null };
          return root ?? args.location;
        }
        if (!root) throw "not a git repository (or any of the parent directories): .git";
        const repo = fake.repos[root]!;
        if (cmd === "git_status") return { root, branch: repo.branch, hasCommits: repo.head !== null, busy: repo.busy, identity: repo.identity, upstream: repo.upstream, remote: repo.remote === null ? null : { name: "origin", url: repo.remote }, changes: changes(topic, repo) };
        if (cmd === "git_remote") return repo.remote === null ? null : { name: "origin", url: repo.remote };
        if (cmd === "git_set_remote") {
          if (!args.whole && root !== topic && repo.remote !== null && repo.remote !== args.url) throw "The repository holds more than this topic";
          repo.remote = args.url;
          if (args.token) fake.tokens[args.url] = args.token;
        }
        if (cmd === "git_open_remote") fake.opened++;
        const fetched = () => {
          allowed(repo.remote!);
          if (repo.upstream) repo.upstream.behind = Object.keys(fake.incoming).length;
        };
        if (cmd === "git_fetch") fetched();
        if (cmd === "git_pull") {
          fetched();
          if (Object.keys(fake.incoming).length === 0) return { kind: "upToDate" };
          for (const [path, text] of Object.entries(fake.incoming)) {
            put(`${topic}/${path}`, text);
            repo.head![`${topic}/${path}`] = text;
          }
          fake.incoming = {};
          repo.upstream!.behind = 0;
          return { kind: "done", id: "abc9999" };
        }
        if (cmd === "git_push") {
          allowed(repo.remote!);
          if (Object.keys(fake.incoming).length > 0) throw "The remote has commits that aren't here: pull first.";
          repo.upstream = { name: `origin/${repo.branch}`, ahead: 0, behind: 0 };
        }
        if (cmd === "git_versions") return { old: content(args.path, repo.head?.[`${topic}/${args.path}`]), new: content(args.path, files[`${topic}/${args.path}`]) };
        if (cmd === "git_set_identity") repo.identity = { name: args.name, email: args.email };
        if (cmd === "git_commit") {
          if (fake.refuse) throw fake.refuse;
          const before = { ...repo.head };
          repo.head ??= {};
          for (const path of args.paths.map((p: string) => `${topic}/${p}`)) {
            if (files[path] === undefined) delete repo.head[path];
            else repo.head[path] = files[path];
          }
          return committed(repo, args.paths, args.message, before);
        }
        const commit = repo.log.find((c) => c.id === args.id);
        const kindIn = (c: FakeCommit, path: string) => (c.before[path] === undefined ? "added" : c.after[path] === undefined ? "deleted" : "modified");
        const ahead = (b: FakeBranch) => b.log.filter((c) => !repo.log.includes(c)).length;
        const about = (log: FakeCommit[]) => ({ time: 1_790_000_000, subject: log.at(-1)?.message.split("\n")[0] ?? "" });
        if (cmd === "git_branches") {
          if (!repo.head) return [];
          const others = Object.entries(repo.others).map(([name, b]) => ({ name, current: false, remote: false, ahead: ahead(b), ...about(b.log) }));
          return [{ name: repo.branch, current: true, remote: false, ahead: 0, ...about(repo.log) }, ...others].sort((a, b) => a.name.localeCompare(b.name));
        }
        if (cmd === "git_create_branch") {
          if (args.name in repo.others || args.name === repo.branch) throw `There's a branch ${args.name} already`;
          repo.others[repo.branch] = { head: { ...repo.head }, base: { ...repo.head }, log: [...repo.log] };
          repo.branch = args.name;
        }
        if (cmd === "git_switch") {
          if (fake.refuse) throw fake.refuse;
          const to = repo.others[args.branch]!;
          for (const p of new Set([...Object.keys(repo.head!), ...Object.keys(to.head)])) if (repo.head![p] !== to.head[p]) put(p, to.head[p]);
          repo.others[repo.branch] = { head: repo.head!, base: to.base, log: repo.log };
          delete repo.others[args.branch];
          Object.assign(repo, { branch: args.branch, head: to.head, log: to.log });
        }
        if (cmd === "git_delete_branch") {
          if (!args.force && ahead(repo.others[args.branch]!) > 0) throw `${args.branch} has commits that aren't in the current branch`;
          delete repo.others[args.branch];
        }
        const finish = () => {
          const other = repo.others[repo.merging!]!;
          const before = { ...repo.head };
          const changed = Object.keys({ ...other.head, ...repo.head }).filter((p) => files[p] !== before[p]);
          for (const p of changed) if (files[p] === undefined) delete repo.head![p]; else repo.head![p] = files[p]!;
          repo.log.push(...other.log.filter((c) => !repo.log.includes(c)));
          const id = committed(repo, changed.map((p) => p.slice(topic.length + 1)), `Merge branch '${repo.merging}'`, before);
          Object.assign(repo, { busy: null, merging: null });
          return id;
        };
        if (cmd === "git_merge") {
          const other = repo.others[args.branch]!;
          repo.merging = args.branch;
          for (const p of new Set([...Object.keys(other.base), ...Object.keys(other.head)])) {
            const [b, m, t] = [other.base[p], repo.head![p], other.head[p]];
            if (t === b || t === m) continue;
            if (m === b) put(p, t);
            else {
              repo.conflicts[p] = { mine: m, theirs: t };
              put(p, `<<<<<<< HEAD\n${m ?? ""}\n=======\n${t ?? ""}\n>>>>>>> ${args.branch}\n`);
            }
          }
          if (Object.keys(repo.conflicts).length === 0) return { kind: "done", id: finish() };
          repo.busy = "merge";
          return { kind: "conflicts", paths: Object.keys(repo.conflicts).map((p) => p.slice(topic.length + 1)) };
        }
        const file = `${topic}/${args.path}`;
        if (cmd === "git_conflict") {
          const c = repo.conflicts[file]!;
          return { base: { kind: "missing" }, mine: content(args.path, c.mine), theirs: content(args.path, c.theirs), now: content(args.path, files[file]) };
        }
        if (cmd === "git_resolve") {
          put(file, args.how.kind === "text" ? args.how.text : repo.conflicts[file]![args.how.kind as "mine" | "theirs"]);
          delete repo.conflicts[file];
        }
        if (cmd === "git_finish_merge") return finish();
        if (cmd === "git_cancel_merge") {
          for (const p of new Set([...Object.keys(files), ...Object.keys(repo.head!)])) if (inside(p, topic)) put(p, repo.head![p]);
          Object.assign(repo, { busy: null, merging: null, conflicts: {} });
        }
        if (cmd === "git_log") {
          const list = [...(args.branch === null || args.branch === repo.branch ? repo.log : repo.others[args.branch]!.log)].reverse().filter((c) => args.path === null || c.paths.some((p) => p === args.path || p.startsWith(`${args.path}/`)));
          return {
            commits: list.slice(args.skip, args.skip + args.limit).map((c) => ({ id: c.id, short: c.id.slice(0, 7), author: repo.identity!.name, time: 1_790_000_000, merge: false, message: c.message })),
            more: list.length > args.skip + args.limit,
          };
        }
        if (cmd === "git_commit_changes") return commit!.paths.map((p) => ({ path: p, kind: kindIn(commit!, `${topic}/${p}`) }));
        if (cmd === "git_commit_versions") return { old: content(args.path, commit!.before[`${topic}/${args.path}`]), new: content(args.path, commit!.after[`${topic}/${args.path}`]) };
        if (cmd === "git_discard") for (const p of args.paths) put(`${topic}/${p}`, repo.head?.[`${topic}/${p}`]);
        if (cmd === "git_restore") {
          const full = `${topic}/${args.path}`;
          if (!args.overwrite && changes(topic, repo).some((c) => inside(`${topic}/${c.path}`, full))) throw `${args.path} has changes that aren't committed`;
          const version = args.before ? commit!.before : commit!.after;
          for (const p of new Set([...Object.keys(repo.head!), ...Object.keys(version)])) if (inside(p, full)) put(p, version[p]);
        }
        if (cmd === "git_revert") {
          if (fake.refuse) throw fake.refuse;
          const before = { ...repo.head };
          for (const p of commit!.paths.map((x) => `${topic}/${x}`)) {
            put(p, commit!.before[p]);
            if (commit!.before[p] === undefined) delete repo.head![p];
            else repo.head![p] = commit!.before[p]!;
          }
          return committed(repo, commit!.paths, `Revert "${commit!.message}"`, before);
        }
        return null;
      };
      (window as any).__TAURI_INTERNALS__ = {
        transformCallback: () => 1,
        invoke: async (cmd: string, args: any, options?: any) => {
          if (cmd.startsWith("git_")) {
            if (fake.delay) await new Promise((r) => setTimeout(r, fake.delay));
            return gitCommand(cmd, args);
          }
          if (cmd === "plugin:path|join") return args.paths.join("/").replace(/\/+/g, "/");
          if (cmd === "plugin:fs|exists") return args.path in files || dirs.has(args.path);
          if (cmd === "plugin:fs|read_text_file") return Array.from(new TextEncoder().encode(files[args.path] ?? ""));
          if (cmd === "plugin:fs|mkdir") {
            dirs.add(args.path);
            return null;
          }
          if (cmd === "plugin:fs|copy_file") {
            files[args.toPath] = files[args.fromPath]!;
            written[args.toPath] = files[args.toPath]!;
            return null;
          }
          if (cmd === "plugin:fs|rename" || cmd === "trash_project") {
            const [from, to] = cmd === "trash_project" ? [args.folder, `/trash/${args.folder.split("/").pop()}`] : [args.oldPath, args.newPath];
            for (const path of Object.keys(files).filter((p) => inside(p, from))) {
              files[to + path.slice(from.length)] = files[path]!;
              delete files[path];
            }
            for (const d of [...dirs].filter((d) => inside(d, from))) {
              dirs.delete(d);
              dirs.add(to + d.slice(from.length));
            }
            return null;
          }
          // The folder the next dialog picks: `window.__pick`.
          if (cmd === "plugin:dialog|open") return (window as any).__pick ?? null;
          if (cmd === "plugin:fs|write_text_file") {
            // invoke(cmd, bytes, { headers: { path: encodeURIComponent(path), options } })
            const path = decodeURIComponent(options.headers.path);
            const text = new TextDecoder().decode(args as Uint8Array);
            files[path] = text;
            written[path] = text;
            return null;
          }
          if (cmd === "plugin:fs|read_dir") {
            const prefix = args.path.replace(/\/$/, "") + "/";
            const names = new Set<string>();
            for (const path of Object.keys(files)) if (path.startsWith(prefix)) names.add(path.slice(prefix.length).split("/")[0]!);
            return [...names].map((name) => ({ name, isDirectory: dirs.has(prefix + name), isFile: prefix + name in files, isSymlink: false }));
          }
          return null;
        },
      };
    },
    { files: { ...FILES, ...overrides }, folder: FOLDER },
  );
}

/** Opens the project from the recent list, picks the input file, and runs (builds) it: on the Run page, ready. */
export async function openAndBuild(page: Page, inputs: string, overrides: Record<string, string> = {}) {
  await mockDesktop(page, overrides);
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-projects").click();
  await page.getByTestId("recent-project").nth(0).click();
  const dialog = page.getByTestId("open-project-dialog");
  await expect(dialog).toBeVisible();
  await dialog.getByTestId(`open-project-input-${inputs}`).click();
  await dialog.getByTestId("open-project-run").click();
  await expect(page.getByTestId("state")).toHaveText("ready", { timeout: 20_000 });
  await expect(page.getByText("20 neurons")).toBeVisible();
}

/** Picks another input file on the Run page. */
export async function pickInputs(page: Page, name: string) {
  await page.getByTestId("input-file").click();
  await page.getByRole("option", { name, exact: true }).click();
  await expect(page.getByTestId("input-file")).toHaveText(name);
}

export const sections = (page: Page) => page.getByTestId("view-chart");

export const chartTypes = (page: Page) => sections(page).evaluateAll((els) => els.map((e) => e.getAttribute("data-chart-type")));
export const chartTitles = (page: Page) =>
  sections(page).evaluateAll((els) => els.map((e) => e.querySelector('[data-testid="view-chart-title"]')?.textContent?.trim() ?? null));
export const rateOf = (page: Page) => sections(page).and(page.locator('[data-chart-type="rate"]')).first();

/** What the page's chart-controls show: buffering, update rate, keep and cadence. */
export async function streamSettings(page: Page) {
  return {
    buffer: await page.getByTestId("buffering").inputValue(),
    update: await page.getByTestId("update-rate").inputValue(),
    keep: (await page.getByTestId("keep").textContent())?.trim(),
    cadence: await page.getByTestId("cadence").isChecked(),
  };
}


/** Written text, as TOML. */
export async function written(page: Page, path: string): Promise<Record<string, any>> {
  await expect.poll(() => page.evaluate((p) => (window as any).__written[p] ?? null, path), { message: `${path} written` }).not.toBeNull();
  return parse(await page.evaluate((p) => (window as any).__written[p] as string, path)) as Record<string, any>;
}
