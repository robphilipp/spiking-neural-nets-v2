import type { editor } from "monaco-editor";
import { useEffect, useRef } from "react";
import { monaco } from "../monaco";
import { useThemeMode } from "../theme";

/** What the editor shows: its texts, and Monaco's comparison of them. */
interface Shown {
  path: string;
  compared: editor.IDiffEditorViewModel;
  texts: editor.ITextModel[];
}

function letGo({ compared, texts }: Shown) {
  compared.dispose(); // (first: it fails if its texts go while it's comparing them)
  for (const t of texts) t.dispose();
}

/** Two texts side by side. New ones take the place of the old once they're compared, so nothing blinks in between. */
export function DiffText({ path, before, after, language }: { path: string; before: string; after: string; language: string }) {
  const host = useRef<HTMLDivElement>(null);
  const diff = useRef<editor.IStandaloneDiffEditor | null>(null);
  const shown = useRef<Shown | null>(null);
  const mode = useThemeMode();
  useEffect(() => {
    const made = monaco.editor.createDiffEditor(host.current!, {
      readOnly: true,
      renderSideBySide: true,
      useInlineViewWhenSpaceIsLimited: false,
      minimap: { enabled: false },
      scrollBeyondLastLine: false,
      automaticLayout: true,
      hideUnchangedRegions: { enabled: true },
      maxComputationTime: 2000,
    });
    diff.current = made;
    return () => {
      made.setModel(null);
      if (shown.current) letGo(shown.current);
      shown.current = null;
      diff.current = null;
      made.dispose();
    };
  }, []);
  useEffect(() => monaco.editor.setTheme(mode === "dark" ? "vs-dark" : "vs"), [mode]);
  useEffect(() => {
    const target = diff.current;
    if (!target) return;
    const [original, modified] = [monaco.editor.createModel(before, language), monaco.editor.createModel(after, language)];
    const next: Shown = { path, compared: target.createViewModel({ original, modified }), texts: [original, modified] };
    let wanted = true;
    const show = () => {
      if (!wanted) return;
      const old = shown.current;
      // (The same file, changed: it stays scrolled to where it was.)
      const place = old?.path === path ? target.saveViewState() : null;
      target.setModel(next.compared);
      if (place) target.restoreViewState(place);
      // Drawn now, not on the next frame, which would leave one without text.
      for (const side of [target.getOriginalEditor(), target.getModifiedEditor()]) side.render(true);
      shown.current = next;
      if (old) letGo(old);
    };
    next.compared.waitForDiff().then(show, show); // (one that can't be compared still shows)
    return () => {
      wanted = false;
      if (shown.current !== next) letGo(next);
    };
  }, [path, before, after, language]);
  return <div ref={host} className="h-[70vh] overflow-hidden rounded-md border" data-testid="diff-text" />;
}
