import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";

const REMARK = [remarkGfm];

/** Markdown, rendered (links open outside the app; images aren't loaded). */
export function Markdown({ children }: { children: string }) {
  return (
    <div className="flex flex-col gap-2 text-sm [&_a]:underline [&_code]:rounded [&_code]:bg-muted [&_code]:px-1 [&_h1]:text-base [&_h1]:font-semibold [&_h2]:font-semibold [&_h3]:font-semibold [&_li]:ml-4 [&_ol]:list-decimal [&_table]:text-xs [&_td]:border [&_td]:px-2 [&_th]:border [&_th]:px-2 [&_ul]:list-disc">
      <ReactMarkdown remarkPlugins={REMARK} components={{ a: (p) => <a {...p} target="_blank" rel="noreferrer" />, img: () => null }}>
        {children}
      </ReactMarkdown>
    </div>
  );
}
