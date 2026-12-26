import { DiffEditor, type DiffOnMount } from "@monaco-editor/react";
import { useEffect, useRef, useState } from "react";
import { Notice } from "@/components/kit";
import "../monaco";
import { type Content, errorText, git, sizeText, type Versions } from "../git";
import { LANGUAGE_ID } from "../language/register";
import { useThemeMode } from "../theme";

function Side({ label, content }: { label: string; content: Content }) {
  return (
    <figure className="grid min-w-0 content-start gap-2">
      <figcaption className="text-xs text-muted-foreground">{label}</figcaption>
      {content.kind === "image" ? (
        <img src={`data:${content.mime};base64,${content.base64}`} alt={label} className="max-h-[60vh] max-w-full justify-self-start border object-contain" />
      ) : (
        <p className="text-sm">
          {content.kind === "missing"
            ? "Not there"
            : content.kind === "text"
              ? "Text"
              : `${content.kind === "large" ? "Too large to show" : "Not text"}: ${sizeText(content.size)}`}
        </p>
      )}
    </figure>
  );
}

const textOf = (c: Content): string | null => (c.kind === "text" ? c.text : c.kind === "missing" ? "" : null);

/** A changed file: the last commit's version on the left, and the one on disk on the right. `version` changes when the
 *  file may have. */
export function FileDiff({ topic, path, version }: { topic: string; path: string; version: unknown }) {
  const [read, setRead] = useState<{ path: string; versions: Versions | null; error: string | null } | null>(null);
  const mode = useThemeMode();
  // The editor's texts are let go of here, before the editor itself: the other way round, Monaco reports an error.
  const editor = useRef<Parameters<DiffOnMount>[0] | null>(null);
  useEffect(
    () => () => {
      const texts = editor.current?.getModel();
      editor.current?.setModel(null);
      texts?.original.dispose();
      texts?.modified.dispose();
    },
    [],
  );
  useEffect(() => {
    let live = true;
    git.versions(topic, path).then(
      (versions) => live && setRead({ path, versions, error: null }),
      (e: unknown) => live && setRead({ path, versions: null, error: errorText(e) }),
    );
    return () => {
      live = false;
    };
  }, [topic, path, version]);
  if (read?.path !== path) return null;
  if (read.error !== null || !read.versions) return <Notice tone="error">{read.error}</Notice>;
  const { old, new: now } = read.versions;
  const [before, after] = [textOf(old), textOf(now)];
  if (before === null || after === null) {
    return (
      <div className="grid gap-4 md:grid-cols-2" data-testid="diff-sides">
        <Side label="Last commit" content={old} />
        <Side label="Now" content={now} />
      </div>
    );
  }
  return (
    <div className="h-[70vh] overflow-hidden rounded-md border" data-testid="diff-text">
      <DiffEditor
        original={before}
        modified={after}
        language={path.endsWith(".boo") ? LANGUAGE_ID : "plaintext"}
        theme={mode === "dark" ? "vs-dark" : "vs"}
        keepCurrentOriginalModel
        keepCurrentModifiedModel
        onMount={(e) => (editor.current = e)}
        options={{ readOnly: true, renderSideBySide: true, useInlineViewWhenSpaceIsLimited: false, minimap: { enabled: false }, scrollBeyondLastLine: false, automaticLayout: true, hideUnchangedRegions: { enabled: true } }}
      />
    </div>
  );
}
