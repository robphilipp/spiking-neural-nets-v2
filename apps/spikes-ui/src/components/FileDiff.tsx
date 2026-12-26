import { useEffect, useState } from "react";
import { Notice } from "@/components/kit";
import { type Content, errorText, git, sizeText, type Versions } from "../git";
import { LANGUAGE_ID } from "../language/register";
import { DiffText } from "./DiffText";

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

/** A changed file, old on the left and new on the right: the last commit's version and the one on disk, or before and after
 *  `commit`. `version` changes when the file may have. (Not to be given
 *  a `key` for each file: it goes from one to the next without a blank in between.) */
export function FileDiff({ topic, path, commit, version }: { topic: string; path: string; commit?: string; version: unknown }) {
  const [read, setRead] = useState<{ path: string; versions: Versions | null; error: string | null } | null>(null);
  useEffect(() => {
    let live = true;
    (commit === undefined ? git.versions(topic, path) : git.commitVersions(topic, commit, path)).then(
      (versions) => live && setRead({ path, versions, error: null }),
      (e: unknown) => live && setRead({ path, versions: null, error: errorText(e) }),
    );
    return () => {
      live = false;
    };
  }, [topic, path, commit, version]);
  if (read === null) return null; // (after that, the file before stays until the next one is read)
  if (read.error !== null || !read.versions) return <Notice tone="error">{read.error}</Notice>;
  const { old, new: now } = read.versions;
  const [before, after] = [textOf(old), textOf(now)];
  if (before === null || after === null) {
    return (
      <div className="grid gap-4 md:grid-cols-2" data-testid="diff-sides">
        <Side label={commit === undefined ? "Last commit" : "Before"} content={old} />
        <Side label={commit === undefined ? "Now" : "After"} content={now} />
      </div>
    );
  }
  return (
    <DiffText path={read.path} before={before} after={after} language={read.path.endsWith(".boo") ? LANGUAGE_ID : "plaintext"} />
  );
}
