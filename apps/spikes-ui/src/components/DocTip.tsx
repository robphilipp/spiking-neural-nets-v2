import { type ReactNode, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { placeTip, type TipPlacement } from "../tipPlacement";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { Markdown } from "./Markdown";

/** Hovering `children` shows the Markdown `doc` in a tooltip. With no doc, `children` is shown as it is. */
export function DocTip({ doc, children, testId }: { doc: string | null | undefined; children: ReactNode; testId?: string }) {
  if (!doc) return <>{children}</>;
  return (
    <Tooltip>
      <TooltipTrigger asChild>{children}</TooltipTrigger>
      {/* Themed like the app (not the inverted tooltip), and its content scrolls. */}
      <TooltipContent
        side="right"
        align="start"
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

const POINTER_TIP_WIDTH = 448;

/**
 * Hovering `children` shows the Markdown `doc` in a tooltip whose top-left corner is just right of and below where the
 * pointer entered, moved and sized to stay inside the window. It stays while the pointer is over it, and scrolls.
 */
export function PointerDocTip({ doc, children, testId }: { doc: string | null | undefined; children: ReactNode; testId?: string }) {
  const [at, setAt] = useState<{ x: number; y: number } | null>(null);
  const [placed, setPlaced] = useState<TipPlacement | null>(null);
  const tip = useRef<HTMLDivElement>(null);
  const closing = useRef<ReturnType<typeof setTimeout>>(undefined);
  const cancel = () => clearTimeout(closing.current);
  const close = useCallback(() => {
    cancel();
    closing.current = setTimeout(() => setAt(null), 120);
  }, []);
  useEffect(() => cancel, []);
  // Measured once it's drawn (its content decides its height), before it's painted.
  useLayoutEffect(() => {
    if (!at || !tip.current) return setPlaced(null);
    setPlaced(
      placeTip({ ...at, width: POINTER_TIP_WIDTH, height: tip.current.scrollHeight + 2, vw: window.innerWidth, vh: window.innerHeight }),
    );
  }, [at, doc]);
  if (!doc) return <>{children}</>;
  return (
    <div
      className="flex flex-1"
      onMouseEnter={(e) => {
        cancel();
        setAt((old) => old ?? { x: e.clientX, y: e.clientY });
      }}
      onMouseLeave={close}
    >
      {children}
      {at &&
        createPortal(
          <div
            ref={tip}
            role="tooltip"
            data-testid={testId}
            onMouseEnter={cancel}
            onMouseLeave={close}
            style={{
              position: "fixed",
              left: placed?.left ?? at.x,
              top: placed?.top ?? at.y,
              width: placed?.width ?? POINTER_TIP_WIDTH,
              maxHeight: placed?.maxHeight,
              visibility: placed ? "visible" : "hidden",
            }}
            className="z-50 overflow-y-auto overscroll-contain rounded-md border bg-background px-3 py-2 text-xs text-foreground shadow-md"
          >
            <Markdown>{doc}</Markdown>
          </div>,
          document.body,
        )}
    </div>
  );
}
