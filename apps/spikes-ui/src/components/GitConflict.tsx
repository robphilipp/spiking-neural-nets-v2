import Editor from "@monaco-editor/react";
import { useEffect, useState } from "react";
import { Notice } from "@/components/kit";
import { Button } from "@/components/ui/button";
import { filesChanged } from "../diskChange";
import { type Conflict, errorText, git, hasMarks, languageOf, type Resolution } from "../git";
import { refreshGit } from "../gitStore";
import "../monaco";
import { useThemeMode } from "../theme";
import { VersionsView } from "./FileDiff";

/** A file that both branches changed in the same places: keep one's version, or edit the two into one. */
export function GitConflict({ topic, path, branch }: { topic: string; path: string; branch: string | null }) {
  const [read, setRead] = useState<{ conflict: Conflict | null; error: string | null }>({ conflict: null, error: null });
  /** The text being edited; null: the versions are shown. */
  const [text, setText] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const mode = useThemeMode();
  useEffect(() => {
    let live = true;
    git.conflict(topic, path).then(
      (conflict) => live && setRead({ conflict, error: null }),
      (e: unknown) => live && setRead({ conflict: null, error: errorText(e) }),
    );
    return () => {
      live = false;
    };
  }, [topic, path]);
  const { conflict, error } = read;
  const resolve = async (how: Resolution) => {
    setBusy(true);
    try {
      await git.resolve(topic, path, how);
      await filesChanged(topic, [path]);
    } catch (e) {
      setRead((r) => ({ ...r, error: errorText(e) }));
      setBusy(false);
    }
    await refreshGit();
  };
  const mine = branch ?? "what's checked out";
  const both = conflict?.now.kind === "text" ? conflict.now.text : null;
  return (
    <div className="grid gap-3" data-testid="conflict">
      {error && <Notice tone="error">{error}</Notice>}
      {conflict && (
        <>
          <div className="flex flex-wrap items-center gap-2">
            <Button variant="outline" size="sm" disabled={busy} onClick={() => void resolve({ kind: "mine" })} data-testid="conflict-mine">
              {conflict.mine.kind === "missing" ? "Keep mine (deleted)" : "Keep mine"}
            </Button>
            <Button variant="outline" size="sm" disabled={busy} onClick={() => void resolve({ kind: "theirs" })} data-testid="conflict-theirs">
              {conflict.theirs.kind === "missing" ? "Keep theirs (deleted)" : "Keep theirs"}
            </Button>
            {both !== null && text === null && (
              <Button variant="outline" size="sm" disabled={busy} onClick={() => setText(both)} data-testid="conflict-edit">
                Edit the text…
              </Button>
            )}
            {text !== null && (
              <>
                <Button size="sm" disabled={busy || hasMarks(text)} title={hasMarks(text) ? "Marks (<<<<<<< or >>>>>>>) are left in the text" : undefined} onClick={() => void resolve({ kind: "text", text })} data-testid="conflict-use">
                  Use this text
                </Button>
                <Button variant="ghost" size="sm" onClick={() => setText(null)}>
                  Back to the versions
                </Button>
              </>
            )}
          </div>
          {text === null ? (
            <>
              <p className="text-xs text-muted-foreground">Mine ({mine}) on the left, theirs (the branch being merged) on the right.</p>
              <VersionsView path={path} versions={{ old: conflict.mine, new: conflict.theirs }} labels={["Mine", "Theirs"]} />
            </>
          ) : (
            <>
              <p className="text-xs text-muted-foreground">
                Each place in conflict has mine, then theirs, between marks (&lt;&lt;&lt;&lt;&lt;&lt;&lt;, =======, &gt;&gt;&gt;&gt;&gt;&gt;&gt;). Edit it as it should be, and take out the marks.
              </p>
              <div className="h-[60vh] overflow-hidden rounded-md border" data-testid="conflict-text">
                <Editor value={text} onChange={(t) => setText(t ?? "")} language={languageOf(path)} theme={mode === "dark" ? "vs-dark" : "vs"} options={{ minimap: { enabled: false }, scrollBeyondLastLine: false, automaticLayout: true }} />
              </div>
            </>
          )}
        </>
      )}
    </div>
  );
}
