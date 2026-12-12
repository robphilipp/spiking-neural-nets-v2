import { type ComponentProps, createContext, isValidElement, type ReactNode, useContext, useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import ReactMarkdown, { type Components, type ExtraProps, type Options } from "react-markdown";
import "katex/dist/katex.min.css";
import rehypeHighlight from "rehype-highlight";
import rehypeKatex from "rehype-katex";
import rehypeRaw from "rehype-raw";
import rehypeSlug from "rehype-slug";
import remarkGfm from "remark-gfm";
import remarkMath from "remark-math";
import { type DocLink, resolveDocFile, resolveDocLink } from "../notes";
import { useThemeMode } from "../theme";
import "./markdownDoc.css";

interface DocContext {
  /** The page being shown (a path in the project). */
  page: string;
  /** A link in the page was followed (not an external one: the browser has those). */
  onLink: (link: DocLink) => void;
  /** An image's address (a project file), or null if it can't be read. */
  loadImage: (path: string) => Promise<string | null>;
}

const Ctx = createContext<DocContext | null>(null);

/**
 * A page of a project's notes: Markdown (GitHub's flavour, with HTML, highlighted code, Mermaid diagrams and LaTeX math:
 * `$…$` inline, `$$…$$` displayed, drawn by KaTeX), rendered
 * with react-markdown as the stream-charts examples do. Links to other pages and to headings go to `onLink`; images
 * that are files of the project are read through `loadImage`.
 */
export function MarkdownDoc({ source, page, onLink, loadImage }: { source: string; page: string; onLink: (link: DocLink) => void; loadImage: (path: string) => Promise<string | null> }) {
  // Rendering a page (parsing it, typesetting its math, highlighting its code) is the slow part, so it's done once per
  // page: the handlers are read through a ref, so a new `onLink` (the drawers make one on every navigation) doesn't
  // render the page again.
  const handlers = useRef({ onLink, loadImage });
  useLayoutEffect(() => {
    handlers.current = { onLink, loadImage };
  });
  const ctx = useMemo<DocContext>(
    () => ({ page, onLink: (link) => handlers.current.onLink(link), loadImage: (path) => handlers.current.loadImage(path) }),
    [page],
  );
  const rendered = useMemo(
    () => (
      <ReactMarkdown remarkPlugins={REMARK} rehypePlugins={REHYPE} components={COMPONENTS}>
        {source}
      </ReactMarkdown>
    ),
    [source],
  );
  return (
    <Ctx.Provider value={ctx}>
      <div className="doc-md" data-testid="doc-page">
        {rendered}
      </div>
    </Ctx.Provider>
  );
}

// The components are defined once, here, not inline: a new function on every render would be a different component
// each time, and React would throw away every link and image of the page and make them again.

function DocLinkView(props: ComponentProps<"a"> & ExtraProps) {
  const ctx = useContext(Ctx)!;
  const { href, children, node: _node, ...rest } = props;
  void _node;
  if (!href) return <>{children}</>;
  const link = resolveDocLink(ctx.page, href);
  if (link.kind === "external") {
    return (
      <a {...rest} href={href} target="_blank" rel="noopener noreferrer">
        {children}
      </a>
    );
  }
  if (link.kind === "other") {
    return (
      <span className="doc-dead" title={`${href} isn't a notes page`}>
        {children}
      </span>
    );
  }
  return (
    <a
      {...rest}
      href={href}
      onClick={(e) => {
        e.preventDefault();
        ctx.onLink(link);
      }}
    >
      {children}
    </a>
  );
}

function DocImage(props: ComponentProps<"img"> & ExtraProps) {
  const ctx = useContext(Ctx)!;
  const { src, alt, node: _node, ...rest } = props;
  void _node;
  const path = typeof src === "string" ? resolveDocFile(ctx.page, src) : null;
  const [url, setUrl] = useState<string | null | undefined>(path === null ? (typeof src === "string" ? src : null) : undefined);
  useEffect(() => {
    if (path === null) return setUrl(typeof src === "string" ? src : null);
    let live = true;
    setUrl(undefined);
    void ctx.loadImage(path).then((u) => live && setUrl(u));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [path, src]);
  if (url === undefined) return <span className="doc-dead">{alt}</span>;
  if (url === null) return <span className="doc-dead">[{alt || "image"} isn't available]</span>;
  return <img {...rest} src={url} alt={alt} loading="lazy" />;
}

/** The text of a code block's code. */
const textOf = (node: ReactNode): string => (typeof node === "string" ? node : Array.isArray(node) ? node.map(textOf).join("") : isValidElement<{ children?: ReactNode }>(node) ? textOf(node.props.children) : "");

function DocPre(props: ComponentProps<"pre"> & ExtraProps) {
  const { children, node: _node, ...rest } = props;
  void _node;
  const code = Array.isArray(children) ? children[0] : children;
  if (isValidElement<{ className?: string; children?: ReactNode }>(code) && /\blanguage-mermaid\b/.test(code.props.className ?? "")) {
    return <Mermaid code={textOf(code.props.children).trim()} />;
  }
  return <pre {...rest}>{children}</pre>;
}

let mermaidModule: Promise<typeof import("mermaid")> | null = null;

/** A Mermaid diagram (the library loads when the first one is shown), in the app's light or dark colours. */
function Mermaid({ code }: { code: string }) {
  const mode = useThemeMode();
  const id = useId().replace(/[^a-zA-Z0-9]/g, "");
  const [svg, setSvg] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    mermaidModule ??= import("mermaid");
    void mermaidModule
      .then(async ({ default: mermaid }) => {
        mermaid.initialize({ startOnLoad: false, securityLevel: "strict", theme: mode === "dark" ? "dark" : "default" });
        const out = await mermaid.render(`mermaid-${id}-${mode}`, code);
        if (live) {
          setSvg(out.svg);
          setError(null);
        }
      })
      .catch((e: unknown) => live && setError(e instanceof Error ? e.message : String(e)));
    return () => {
      live = false;
    };
  }, [code, mode, id]);
  if (error !== null) {
    return (
      <pre title={error}>
        <code>{code}</code>
      </pre>
    );
  }
  if (svg === null) return <div className="doc-dead">Drawing the diagram…</div>;
  return <div className="doc-mermaid" data-testid="doc-mermaid" dangerouslySetInnerHTML={{ __html: svg }} />;
}

const COMPONENTS: Components = { a: DocLinkView, img: DocImage, pre: DocPre };
/** A node of the rendered page's syntax tree (HTML), as far as `labelColumns` needs it. */
interface HtmlNode {
  type: string;
  tagName?: string;
  value?: string;
  properties?: Record<string, unknown>;
  children?: HtmlNode[];
}

/** A label is short enough to keep on one line (the longest first-column cell, in characters). */
const LABEL_MAX = 40;

const htmlText = (n: HtmlNode): string => (n.type === "text" ? (n.value ?? "") : (n.children ?? []).map(htmlText).join(""));
const elements = (n: HtmlNode, tag: string): HtmlNode[] =>
  (n.children ?? []).flatMap((c) => (c.type === "element" && c.tagName === tag ? [c] : elements(c, tag)));

/**
 * Marks a table whose first column holds only short labels (`E cells`, `Background`, a key's name) with the class
 * `doc-label-column`, so that column is kept on one line and fits its text (markdownDoc.css). A table whose first
 * column holds phrases is left to wrap them, between words.
 */
const labelColumns = () => (tree: HtmlNode) => {
  for (const table of elements(tree, "table")) {
    const firsts = elements(table, "tr").map((row) => (row.children ?? []).find((c) => c.type === "element"));
    if (firsts.every((cell) => !cell || htmlText(cell).trim().length <= LABEL_MAX)) {
      const props = (table.properties ??= {});
      props.className = [...((props.className as string[] | undefined) ?? []), "doc-label-column"];
    }
  }
};

const REMARK = [remarkGfm, remarkMath];
// (rehype-highlight leaves a mermaid block as it is, for DocPre to draw; KaTeX shows a formula it can't read in red, as written)
const REHYPE: Options["rehypePlugins"] = [rehypeRaw, rehypeSlug, labelColumns, [rehypeKatex, { throwOnError: false }], [rehypeHighlight, { plainText: ["mermaid"], detect: false }]];
