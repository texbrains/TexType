// The formula's right-click menu (a box): "Insert matrix", whose picker (MatrixBuilder, a box beside the menu) opens
// on hover, click or the right arrow; a matrix goes in at the caret. A press outside, Escape or leaving the window
// closes the menu.
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import { Box } from "../controls/Box";
import { MenuItem } from "../controls/MenuItem";
import { CaretRightIcon, MatrixIcon } from "../controls/icons";
import type { Command } from "../types/command";
import { MatrixBuilder } from "./MatrixBuilder";
import styles from "./FormulaContextMenu.module.css";

interface Props {
  /** where the right-click was, in window coordinates */
  at: { x: number; y: number };
  isEn: boolean;
  onInsert: (command: Command) => void;
  onClose: () => void;
}

export function FormulaContextMenu({ at, isEn, onInsert, onClose }: Props) {
  const [matrixOpen, setMatrixOpen] = useState(false);
  const [place, setPlace] = useState<{ menu: CSSProperties; sub: CSSProperties }>({
    menu: { left: at.x, top: at.y },
    sub: {},
  });
  const menuRef = useRef<HTMLDivElement>(null);
  const subRef = useRef<HTMLDivElement>(null);
  const itemRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    const outside = (event: PointerEvent) => {
      if (event.target instanceof Node && (menuRef.current?.contains(event.target) || subRef.current?.contains(event.target))) {
        return;
      }
      onClose();
    };
    const key = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        if (matrixOpen) setMatrixOpen(false);
        else onClose();
      } else if (event.key === "ArrowRight") {
        event.preventDefault();
        setMatrixOpen(true);
      } else if (event.key === "ArrowLeft" && matrixOpen) {
        event.preventDefault();
        setMatrixOpen(false);
        itemRef.current?.focus();
      }
    };
    document.addEventListener("pointerdown", outside, true);
    document.addEventListener("keydown", key, true);
    window.addEventListener("blur", onClose);
    return () => {
      document.removeEventListener("pointerdown", outside, true);
      document.removeEventListener("keydown", key, true);
      window.removeEventListener("blur", onClose);
    };
  }, [matrixOpen, onClose]);

  useEffect(() => itemRef.current?.focus({ preventScroll: true }), []);

  // the menu stays inside the window; the picker opens to its right, else to its left, its top on the item's
  useLayoutEffect(() => {
    const menu = menuRef.current?.getBoundingClientRect();
    if (!menu) return;
    const left = Math.max(6, Math.min(at.x, window.innerWidth - menu.width - 6));
    const top = Math.max(6, Math.min(at.y, window.innerHeight - menu.height - 6));
    const sub = subRef.current?.getBoundingClientRect();
    let subPlace: CSSProperties = {};
    if (sub) {
      const right = left + menu.width - 1;
      const subLeft = right + sub.width <= window.innerWidth - 6 ? right : Math.max(6, left - sub.width + 1);
      const subTop = Math.max(6, Math.min(top, window.innerHeight - sub.height - 6));
      subPlace = { left: subLeft, top: subTop };
    }
    const next = { menu: { left, top }, sub: subPlace };
    setPlace((current) => (JSON.stringify(current) === JSON.stringify(next) ? current : next));
  }, [at, matrixOpen]);

  const keep = (event: { preventDefault(): void }) => event.preventDefault();
  return (
    <>
      <Box
        ref={menuRef}
        style={place.menu}
        role="menu"
        aria-label={isEn ? "Formula" : "公式"}
        data-formula-context-menu
        onContextMenu={keep}
      >
        <div className={styles.menu}>
          <MenuItem
            ref={itemRef}
            role="menuitem"
            aria-haspopup="true"
            aria-expanded={matrixOpen}
            data-menu-matrix
            icon={<MatrixIcon />}
            label={isEn ? "Insert matrix" : "插入矩阵"}
            trailing={<CaretRightIcon small />}
            onMouseDown={keep}
            onPointerEnter={() => setMatrixOpen(true)}
            onClick={() => setMatrixOpen(true)}
          />
        </div>
      </Box>
      {matrixOpen && (
        <Box
          ref={subRef}
          style={place.sub}
          role="dialog"
          aria-label={isEn ? "Matrix" : "矩阵"}
          data-formula-submenu
          onMouseDown={keep}
          onContextMenu={keep}
        >
          <MatrixBuilder
            isEn={isEn}
            onInsert={(command) => {
              onInsert(command);
              onClose();
            }}
          />
        </Box>
      )}
    </>
  );
}
