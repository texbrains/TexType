// A row in a box: an icon, its name, and at the end what it opens. Rows are separated by hairlines; hover shows the
// dot screen, an open or chosen row the hatch (MenuItem.module.css).
import { forwardRef, type ButtonHTMLAttributes, type ReactNode } from "react";
import styles from "./MenuItem.module.css";

interface Props extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, "className" | "type"> {
  icon?: ReactNode;
  label: ReactNode;
  /** at the row's end: the pointer of a row that opens more */
  trailing?: ReactNode;
}

export const MenuItem = forwardRef<HTMLButtonElement, Props>(function MenuItem({ icon, label, trailing, ...rest }, ref) {
  return (
    <button ref={ref} type="button" className={styles.item} {...rest}>
      {icon && <span className={styles.icon}>{icon}</span>}
      <span className={styles.label}>{label}</span>
      {trailing && <span className={styles.trailing}>{trailing}</span>}
    </button>
  );
});
