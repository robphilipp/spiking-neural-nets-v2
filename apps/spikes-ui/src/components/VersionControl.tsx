import { type FormEvent, useCallback, useEffect, useId, useState } from "react";
import { Notice } from "@/components/kit";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import { pickFolder } from "../files";
import { errorText, git, type GitCheck, type GitPlan } from "../git";
import { refreshGit, type VersionControl, versionControlChosen } from "../gitStore";
import { RemoteFields, type RemoteForm, useRemoteForm } from "./RemoteFields";

export interface VersionControlForm {
  choice: VersionControl;
  setChoice: (choice: VersionControl) => void;
  check: GitCheck | null;
  recheck: () => void;
  location: string | null;
  setLocation: (location: string) => void;
  plan: GitPlan | null;
  error: string | null;
  remote: RemoteForm;
  /** The remote would change for a repository that holds more than the topic: from which, and whether that's agreed to. */
  takesOver: { from: string; root: string; agreed: boolean; agree: (yes: boolean) => void } | null;
  /** Whether it can be applied as it is. */
  ready: boolean;
  /** Creates the repository if need be, and remembers the choice. */
  apply: (topic: string) => Promise<void>;
}

/** The choice of version control for a topic whose folder is, or will be, `topic` (null: not known yet). */
export function useVersionControlForm(topic: string | null, first: VersionControl = "local"): VersionControlForm {
  const [wanted, setChoice] = useState<VersionControl>(first);
  const [check, setCheck] = useState<GitCheck | null>(null);
  const [picked, setLocation] = useState<string | null>(null);
  const [read, setRead] = useState<{ topic: string; location: string; plan: GitPlan | null; error: string | null } | null>(null);
  const recheck = useCallback(() => {
    git.check().then(setCheck, () => setCheck({ kind: "missing" }));
  }, []);
  useEffect(recheck, [recheck]);
  const location = picked ?? topic;
  const usable = check?.kind === "ready";
  // Without git, there's no choice.
  const choice = check !== null && !usable ? "none" : wanted;
  useEffect(() => {
    if (topic === null || location === null || !usable) return;
    let live = true;
    git.plan(topic, location).then(
      (plan) => live && setRead({ topic, location, plan, error: null }),
      (e: unknown) => live && setRead({ topic, location, plan: null, error: errorText(e) }),
    );
    return () => {
      live = false;
    };
  }, [topic, location, usable]);
  const now = read && read.topic === topic && read.location === location ? read : null;
  const plan = now?.plan ?? null;
  // (Read once the repository is there.)
  const remote = useRemoteForm(plan?.kind === "uses" ? topic : null);
  const [agreedTo, setAgreedTo] = useState<string | null>(null); // (an address: another one asks again)
  const holdsMore = plan?.kind === "uses" && topic !== null && topic.replace(/[\\/]+$/, "") !== plan.root;
  const takesOver =
    choice === "remote" && holdsMore && remote.current !== null && remote.url !== "" && remote.url !== remote.current
      ? { from: remote.current, root: plan.root, agreed: agreedTo === remote.url, agree: (yes: boolean) => setAgreedTo(yes ? remote.url : null) }
      : null;
  return {
    choice,
    setChoice,
    check,
    recheck,
    location,
    setLocation,
    plan,
    error: now?.error ?? null,
    remote,
    takesOver,
    ready: check !== null && (choice === "none" || ((plan?.kind === "uses" || plan?.kind === "creates") && (choice === "local" || (remote.url !== "" && takesOver?.agreed !== false)))),
    apply: async (folder) => {
      if (choice !== "none") await git.setUp(folder, picked ?? folder);
      if (choice === "remote") await git.setRemote(folder, remote.url, remote.typed, takesOver?.agreed === true);
      versionControlChosen(folder, choice);
      await refreshGit();
    },
  };
}

function Option({ value, label, about, disabled }: { value: string; label: string; about: string; disabled?: boolean }) {
  const id = useId();
  return (
    <div className="flex items-start gap-2">
      <RadioGroupItem value={value} id={id} disabled={disabled} className="mt-0.5" data-testid={`vc-${value}`} />
      <Label htmlFor={id} className={`grid gap-0.5 font-normal ${disabled ? "opacity-60" : ""}`}>
        <span>{label}</span>
        <span className="text-xs text-muted-foreground">{about}</span>
      </Label>
    </div>
  );
}

/** The choice's controls: local git (the default), with a remote or not, or none; where the repository is, and the
 *  remote. */
export function VersionControlFields({ form }: { form: VersionControlForm }) {
  const { choice, check, plan, location } = form;
  const unusable = check !== null && check.kind !== "ready";
  return (
    <fieldset className="grid gap-2" data-testid="version-control">
      <legend className="mb-1 text-xs text-muted-foreground">Version control</legend>
      {unusable && (
        <Notice
          tone="warning"
          data-testid="git-missing"
          action={
            <Button type="button" variant="outline" size="sm" onClick={form.recheck} data-testid="git-recheck">
              Check again
            </Button>
          }
        >
          {check.kind === "old" ? `The installed git (${check.version}) is too old: 2.28 or later is needed. ` : "Git isn't installed, so versions can't be kept. "}
          On a Mac, run <code>xcode-select --install</code> in Terminal; elsewhere, get it from git-scm.com.
        </Notice>
      )}
      <RadioGroup value={choice} onValueChange={(v) => form.setChoice(v as VersionControl)}>
        <Option value="local" label="Local git" about="Versions and history, on this computer only." disabled={unusable} />
        <Option value="remote" label="Local git and a remote" about="The same, and shared: fetch, pull and push commits, to GitHub for example." disabled={unusable} />
        <Option value="none" label="None" about="Files only." />
      </RadioGroup>
      {choice !== "none" && location !== null && (
        <div className="grid gap-1.5 border-l-2 pl-3" data-testid="vc-location">
          <p className="text-xs break-all" data-testid="vc-plan">
            {plan?.kind === "uses" && `Uses the repository that's there: ${plan.root}`}
            {plan?.kind === "creates" && `Creates a repository in ${plan.root}`}
            {plan?.kind === "outside" && <span className="text-destructive">The topic isn&apos;t in {location}. Choose its folder, or one that it&apos;s in.</span>}
            {plan?.kind === "ignored" && <span className="text-destructive">The repository at {plan.root} ignores this folder (see its .gitignore).</span>}
            {form.error && <span className="text-destructive">{form.error}</span>}
          </p>
          {plan?.kind !== "uses" && (
            <Button type="button" variant="outline" size="sm" className="justify-self-start" onClick={() => void pickFolder("Choose the repository's folder").then((p) => p && form.setLocation(p))} data-testid="vc-choose">
              Another location…
            </Button>
          )}
        </div>
      )}
      {choice === "remote" && <RemoteFields form={form.remote} folder={location} />}
      {form.takesOver && (
        <Notice tone="warning" data-testid="remote-takes-over">
          <span className="grid gap-2 break-words">
            <span>
              This repository holds more than the topic ({form.takesOver.root}), and all of it uses the remote {form.takesOver.from}. A new address replaces that for everything in it. To give the topic a remote of
              its own, move its folder out of this repository first.
            </span>
            <Label className="font-normal">
              <Checkbox checked={form.takesOver.agreed} onCheckedChange={(v) => form.takesOver?.agree(v === true)} data-testid="remote-take-over" />
              Change it for the whole repository
            </Label>
          </span>
        </Notice>
      )}
    </fieldset>
  );
}

/** Changes a topic's version control. */
export function VersionControlDialog({ topic, name, current, onClose }: { topic: string; name: string; current: VersionControl | undefined; onClose: () => void }) {
  const form = useVersionControlForm(topic, current);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    try {
      await form.apply(topic);
      onClose();
    } catch (err) {
      setError(errorText(err));
      setBusy(false);
    }
  };
  return (
    <Dialog open onOpenChange={(o) => !o && !busy && onClose()}>
      <DialogContent data-testid="vc-dialog">
        <form onSubmit={(e) => void submit(e)} className="grid gap-4">
          <DialogHeader>
            <DialogTitle>Version control for {name}</DialogTitle>
            <DialogDescription>Choosing less only hides it in the app: a repository, its history and its remote stay as they are.</DialogDescription>
          </DialogHeader>
          <VersionControlFields form={form} />
          {error && <Notice tone="error">{error}</Notice>}
          <DialogFooter>
            <Button type="button" variant="outline" disabled={busy} onClick={onClose}>
              Cancel
            </Button>
            <Button type="submit" disabled={busy || !form.ready} data-testid="vc-ok">
              {form.choice !== "none" && form.plan?.kind === "creates" ? "Create repository" : "OK"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
