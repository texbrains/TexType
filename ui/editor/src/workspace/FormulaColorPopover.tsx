import { forwardRef, type CSSProperties } from "react";
import { Box } from "../controls/Box";
import { MenuItem } from "../controls/MenuItem";
import { PlusIcon, SampleIcon } from "../controls/icons";
import styles from "./FormulaColorPopover.module.css";

/** Which colour the menu sets: the glyphs' own, or the background behind them. */
export type ColorKind = "color" | "background";

// The colours a formula can be given (written into it, so they are data, not the window's look): nine text colours
// and the matching backgrounds, each shown as an "A" sample.
const PALETTE = [
  { zh: "灰色", en: "Gray", color: "#787774", background: "#f1f1ef" },
  { zh: "棕色", en: "Brown", color: "#9f6b53", background: "#f4eeee" },
  { zh: "橙色", en: "Orange", color: "#d9730d", background: "#fbecdd" },
  { zh: "黄色", en: "Yellow", color: "#cb912f", background: "#fbf3db" },
  { zh: "绿色", en: "Green", color: "#448361", background: "#edf3ec" },
  { zh: "蓝色", en: "Blue", color: "#337ea9", background: "#e7f3f8" },
  { zh: "紫色", en: "Purple", color: "#9065b0", background: "#f6f3f9" },
  { zh: "粉色", en: "Pink", color: "#c14c8a", background: "#faf1f5" },
  { zh: "红色", en: "Red", color: "#d44c47", background: "#fdebec" },
] as const;

interface Props {
  kind: ColorKind;
  /** fixed coordinates next to the split button that opened it */
  style: CSSProperties | undefined;
  isEn: boolean;
  /** the colour in use (marked), or null */
  current: string | null;
  /** a colour, or "none" (Automatic: no colour of its own) */
  onApply: (value: string) => void;
}

/** The colours (a box): Automatic, the palette as "A" samples five a row, and any other colour at the end. */
export const FormulaColorPopover = forwardRef<HTMLDivElement, Props>(function FormulaColorPopover(
  { kind, style, isEn, current, onApply },
  ref,
) {
  const keep = (event: { preventDefault(): void }) => event.preventDefault();
  return (
    <Box
      ref={ref}
      style={style}
      role="dialog"
      data-color-menu={kind}
      aria-label={kind === "color" ? (isEn ? "Font color" : "字体颜色") : isEn ? "Background color" : "背景颜色"}
    >
      <div className={styles.menu}>
        <MenuItem
          data-formula-color-automatic
          aria-pressed={current === null}
          icon={
            <span className={styles.automatic} data-kind={kind}>
              <SampleIcon />
            </span>
          }
          label={isEn ? "Automatic" : "自动"}
          onMouseDown={keep}
          onClick={() => onApply("none")}
        />
        <div className={styles.grid} role="group">
          {PALETTE.map((entry) => {
            const value = kind === "color" ? entry.color : entry.background;
            const name = isEn ? entry.en : entry.zh;
            return (
              <button
                key={value}
                type="button"
                className={styles.swatch}
                data-kind={kind}
                style={{ "--local-swatch": value } as CSSProperties}
                aria-label={name}
                aria-pressed={current?.toLowerCase() === value}
                title={name}
                data-formula-color={value}
                onMouseDown={keep}
                onClick={() => onApply(value)}
              >
                <SampleIcon />
              </button>
            );
          })}
          <label className={styles.custom} title={isEn ? "Other color" : "其他颜色"}>
            <span className={styles.ring} aria-hidden="true" />
            <PlusIcon small />
            <input
              type="color"
              value={current ?? (kind === "color" ? "#000000" : "#ffffff")}
              aria-label={isEn ? "Other color" : "其他颜色"}
              onChange={(event) => onApply(event.currentTarget.value)}
            />
          </label>
        </div>
      </div>
    </Box>
  );
});
