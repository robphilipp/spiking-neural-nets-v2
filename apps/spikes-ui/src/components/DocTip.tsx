import type { ReactNode } from "react";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { Markdown } from "./Markdown";

/** Hovering `children` shows the Markdown `doc` in a tooltip. With no doc, `children` is shown as it is. */
export function DocTip({
  doc,
  children,
  testId,
  side = "right",
}: {
  doc: string | null | undefined;
  children: ReactNode;
  testId?: string;
  /** Where the tooltip opens relative to what's hovered. */
  side?: "right" | "bottom";
}) {
  if (!doc) return <>{children}</>;
  return (
    <Tooltip>
      <TooltipTrigger asChild>{children}</TooltipTrigger>
      {/* Themed like the app (not the inverted tooltip), and its content scrolls. */}
      <TooltipContent
        side={side}
        align="start"
        alignOffset={side === "bottom" ? 16 : 0}
        sideOffset={4}
        arrow={false}
        className="block w-[28rem] max-w-[90vw] border bg-background p-0 text-foreground shadow-md"
        data-testid={testId}
      >
        <div className="max-h-[70vh] overflow-y-auto overscroll-contain px-3 py-2" data-testid={testId && `${testId}-scroll`}>
          <Markdown>{doc}</Markdown>
        </div>
      </TooltipContent>
    </Tooltip>
  );
}
