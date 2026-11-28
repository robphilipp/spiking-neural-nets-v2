import type { ReactNode } from "react";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { Markdown } from "./Markdown";

/** Hovering `children` shows the Markdown `doc` in a tooltip. With no doc, `children` is shown as it is. */
export function DocTip({ doc, children, testId }: { doc: string | null | undefined; children: ReactNode; testId?: string }) {
  if (!doc) return <>{children}</>;
  return (
    <Tooltip>
      <TooltipTrigger asChild>{children}</TooltipTrigger>
      <TooltipContent side="right" align="start" className="max-h-96 max-w-md overflow-y-auto" data-testid={testId}>
        <Markdown>{doc}</Markdown>
      </TooltipContent>
    </Tooltip>
  );
}
