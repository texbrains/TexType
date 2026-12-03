// Every button of the editor. A parent picks a kind and a state; how each looks is this component's alone
// (Button.module.css): square, no frame; hover shows the dot screen, on the hatch, the chosen one of a group stands
// between brackets (or solid, where brackets would read as the content).
import type { ButtonHTMLAttributes } from "react";
import styles from "./Button.module.css";

/**
 * icon: an icon; pointer: the narrow arrow beside an icon that opens its choices (under it with data-orientation
 * "vertical"); text: a word (a tab); secondary: an action in words; primary: the window's main action, solid.
 */
export type ButtonKind = "icon" | "pointer" | "text" | "secondary" | "primary";

interface Props extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, "className" | "type"> {
  kind: ButtonKind;
  /** a toggle that is on (hatched) */
  active?: boolean;
  /**
   * the chosen one of a group, as a tab or an alignment: between brackets; "solid" for a group whose own content
   * is brackets or bars (the matrix borders), in solid ink instead
   */
  chosen?: boolean | "solid";
  /** a primary action at work (its bar fills) */
  busy?: boolean;
  /** a text kind holding an icon instead (a narrow column): square, icon-sized */
  compact?: boolean;
}

export function Button({ kind, active = false, chosen = false, busy = false, compact = false, ...rest }: Props) {
  return (
    <button
      type="button"
      className={styles[kind]}
      data-active={active || undefined}
      data-chosen={chosen === "solid" ? "solid" : chosen || undefined}
      data-busy={busy || undefined}
      data-compact={compact || undefined}
      {...rest}
    />
  );
}
