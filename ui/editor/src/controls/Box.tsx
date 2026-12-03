// Every floating box of the editor: menus, the colour menus, the matrix picker, the layout tray, a dragged module.
// One look (Box.module.css, from the --box-* roles): paper, an ink frame with a heavier top rule, square, a hard grey
// offset shadow. A box floats over the window on <body> at fixed coordinates; an inline one sits where its parent puts
// it (position absolute).
import { forwardRef, type HTMLAttributes } from "react";
import { createPortal } from "react-dom";
import styles from "./Box.module.css";

interface Props extends Omit<HTMLAttributes<HTMLDivElement>, "className"> {
  /** placed by its parent instead of floating on <body> */
  inline?: boolean;
}

export const Box = forwardRef<HTMLDivElement, Props>(function Box({ inline = false, ...rest }, ref) {
  const box = <div ref={ref} className={styles.box} data-inline={inline || undefined} {...rest} />;
  return inline ? box : createPortal(box, document.body);
});

/** The box look for an element made by script (a dragged module's copy). */
export const boxClassName = styles.box;
