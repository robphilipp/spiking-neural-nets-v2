import { useEffect, useState } from "react";
import { Field, Notice } from "@/components/kit";
import { Button } from "@/components/ui/button";
import { errorText, git, usesToken } from "../git";

export interface RemoteForm {
  url: string;
  setUrl: (url: string) => void;
  token: string;
  setToken: (token: string) => void;
  /** Whether a token is kept for the address (it's never shown). */
  kept: boolean;
  removeToken: () => Promise<void>;
  /** The remote the repository has now. */
  current: string | null;
  /** The token as given to git: null when none was typed. */
  typed: string | null;
}

/** A remote's address and token. `topic`: whose remote it is now, if it has one. */
export function useRemoteForm(topic: string | null): RemoteForm {
  const [url, setUrl] = useState("");
  const [token, setToken] = useState("");
  const [current, setCurrent] = useState<string | null>(null);
  /** The address that a token is kept for. */
  const [keptFor, setKeptFor] = useState<string | null>(null);
  useEffect(() => {
    if (topic === null) return;
    let live = true;
    void (async () => {
      const remote = await git.remote(topic).catch(() => null); // (not in a repository yet)
      if (!live || remote === null) return;
      setCurrent(remote.url);
      setUrl((typed) => typed || remote.url);
      if (await git.hasToken(remote.url).catch(() => false)) if (live) setKeptFor(remote.url);
    })();
    return () => {
      live = false;
    };
  }, [topic]);
  return {
    url: url.trim(),
    setUrl,
    token,
    setToken,
    current,
    kept: keptFor !== null && keptFor === url.trim(),
    removeToken: async () => {
      if (keptFor !== null) await git.removeToken(keptFor);
      setKeptFor(null);
    },
    typed: usesToken(url.trim()) && token.trim() ? token.trim() : null,
  };
}

/** The remote's fields, and trying whether it can be read. `folder`: one the app has open, to run git in. */
export function RemoteFields({ form, folder }: { form: RemoteForm; folder: string | null }) {
  const [tried, setTried] = useState<{ of: string; ok: boolean; text: string } | null>(null);
  const [trying, setTrying] = useState(false);
  const now = `${form.url}\n${form.token}\n${form.kept}`;
  const attempt = async (what: () => Promise<string>) => {
    setTrying(true);
    try {
      setTried({ of: now, ok: true, text: await what() });
    } catch (e) {
      setTried({ of: now, ok: false, text: errorText(e) });
    }
    setTrying(false);
  };
  return (
    <div className="grid gap-2 border-l-2 pl-3" data-testid="remote-fields">
      <Field label="Address" value={form.url} placeholder="https://github.com/name/repository.git" autoComplete="off" spellCheck={false} onChange={(e) => form.setUrl(e.target.value)} data-testid="remote-url" />
      {form.url !== "" && !usesToken(form.url) ? (
        <p className="text-xs text-muted-foreground">{form.url.startsWith("/") ? "A folder needs no token." : form.url.includes("@") || form.url.startsWith("ssh:") ? "SSH uses the keys you have already." : "An address starts with https://, or is like git@github.com:name/repository.git."}</p>
      ) : (
        <Field
          label="Access token"
          type="password"
          value={form.token}
          autoComplete="off"
          placeholder={form.kept ? "One is kept: paste another to replace it" : "Paste one that may read and write this repository"}
          help="Kept in the system's keychain, and not shown again. On GitHub: Settings, Developer settings, Personal access tokens."
          onChange={(e) => form.setToken(e.target.value)}
          data-testid="remote-token"
        />
      )}
      <div className="flex flex-wrap gap-2">
        <Button
          type="button"
          variant="outline"
          size="sm"
          disabled={trying || !form.url || folder === null}
          onClick={() =>
            void attempt(async () => {
              await git.tryRemote(folder!, form.url, form.typed);
              return "It can be read. (Whether it can be written to shows when you push.)";
            })
          }
          data-testid="remote-test"
        >
          {trying ? "Connecting…" : "Test connection"}
        </Button>
        {form.kept && (
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={trying}
            onClick={() => void form.removeToken().then(() => setTried(null), (e: unknown) => setTried({ of: now, ok: false, text: errorText(e) }))}
            data-testid="remote-remove-token"
          >
            Remove token
          </Button>
        )}
      </div>
      {tried?.of === now && (
        <Notice tone={tried.ok ? "success" : "error"} data-testid="remote-tried">
          <span className="break-words whitespace-pre-wrap">{tried.text}</span>
        </Notice>
      )}
    </div>
  );
}
