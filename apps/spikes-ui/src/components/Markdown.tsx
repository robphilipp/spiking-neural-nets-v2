import "katex/dist/katex.min.css";
import ReactMarkdown, { type Options } from "react-markdown";
import rehypeKatex from "rehype-katex";
import rehypeSlug from "rehype-slug";
import remarkGfm from "remark-gfm";
import remarkMath from "remark-math";

const REMARK = [remarkGfm, remarkMath];
// Headings get GitHub's anchors, for the description drawer's contents.
const REHYPE: Options["rehypePlugins"] = [rehypeSlug, [rehypeKatex, { throwOnError: false }]];

/** Markdown, rendered (links open outside the app; images aren't loaded), with LaTeX math (`$…$`, `$$…$$`). */
export function Markdown({ children }: { children: string }) {
  return (
    <div className="flex flex-col gap-2 text-sm [&_a]:underline [&_code]:rounded [&_code]:bg-muted [&_code]:px-1 [&_h1]:text-base [&_h1]:font-semibold [&_h2]:font-semibold [&_h3]:font-semibold [&_li]:ml-4 [&_ol]:list-decimal [&_table]:text-xs [&_td]:border [&_td]:px-2 [&_th]:border [&_th]:px-2 [&_ul]:list-disc">
      <ReactMarkdown remarkPlugins={REMARK} rehypePlugins={REHYPE} components={{ a: (p) => <a {...p} target="_blank" rel="noreferrer" />, img: () => null }}>
        {children}
      </ReactMarkdown>
    </div>
  );
}
