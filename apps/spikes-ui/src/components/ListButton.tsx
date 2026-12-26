import type { ComponentProps, KeyboardEvent } from "react";
import { cn } from "@/lib/utils";

/** For a list of `ListButton`s (its `onKeyDown`): the up and down arrows, Home and End choose another item. */
export function listKeys(e: KeyboardEvent<HTMLElement>) {
  const items = [...e.currentTarget.querySelectorAll<HTMLButtonElement>("button[data-list-item]:not(:disabled)")];
  const at = items.indexOf(document.activeElement as HTMLButtonElement);
  if (at < 0 || e.metaKey || e.ctrlKey || e.altKey) return;
  const to = { ArrowUp: at - 1, ArrowDown: at + 1, Home: 0, End: items.length - 1 }[e.key];
  if (to === undefined) return;
  e.preventDefault(); // (the list would scroll)
  const item = items[to];
  item?.focus();
  item?.click();
}

/** An item of a list that shows the one chosen. */
export function ListButton({ chosen, className, onClick, ...props }: { chosen: boolean } & ComponentProps<"button">) {
  return (
    <button
      type="button"
      data-list-item
      aria-current={chosen || undefined}
      // One stop for Tab in each list; the arrows go on from there.
      tabIndex={chosen ? 0 : -1}
      className={cn("rounded-md text-left outline-none focus:ring-2 focus:ring-ring/60 focus:ring-inset", className)}
      onClick={(e) => {
        e.currentTarget.focus(); // (Safari's engine, which the Mac app runs on, doesn't focus a button that's clicked)
        onClick?.(e);
      }}
      {...props}
    />
  );
}
