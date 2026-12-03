import {
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type PointerEvent as ReactPointerEvent,
  type RefObject,
} from "react";
import type { MathEditorHandle, MathEditorSelectionTarget } from "../editor/MathEditor";
import type { MathLivePersistentTypingStyle } from "../editor/mathLiveKernelCommands";
import type { FormulaAlignment } from "../types/formula";
import { Button } from "../controls/Button";
import {
  AlignCenterIcon,
  AlignLeftIcon,
  AlignRightIcon,
  BackgroundColorIcon,
  BoldIcon,
  CaretDownIcon,
  CaretRightIcon,
  FontColorIcon,
  ItalicIcon,
} from "../controls/icons";
import styles from "./FormulaFormattingControls.module.css";
import { FormulaColorPopover, type ColorKind } from "./FormulaColorPopover";

/**
 * The style of what is typed next: bold and italic modes, and the text and background colours (each while its typing
 * colour is on). The colours are the ones the colour buttons apply with one click.
 */
export function useTypingStyle() {
  const [bold, setBold] = useState(false);
  const [italic, setItalic] = useState(false);
  const [textColor, setTextColor] = useState("#d44c47");
  const [textColorOn, setTextColorOn] = useState(false);
  const [backgroundColor, setBackgroundColor] = useState("#fbf3db");
  const [backgroundOn, setBackgroundOn] = useState(false);
  const style = useMemo<MathLivePersistentTypingStyle>(
    () => ({
      bold,
      italic: italic ? true : null,
      color: textColorOn ? textColor : null,
      backgroundColor: backgroundOn ? backgroundColor : null,
    }),
    [bold, italic, textColor, textColorOn, backgroundColor, backgroundOn],
  );
  return {
    style,
    bold,
    setBold,
    italic,
    setItalic,
    color: { value: textColor, set: setTextColor, on: textColorOn, setOn: setTextColorOn },
    background: { value: backgroundColor, set: setBackgroundColor, on: backgroundOn, setOn: setBackgroundOn },
  };
}

type TypingStyleState = ReturnType<typeof useTypingStyle>;

interface Props {
  editorRef: RefObject<MathEditorHandle | null>;
  isEn: boolean;
  typing: TypingStyleState;
  /** On the left or right edge of the window: a column. */
  vertical?: boolean;
}

/** The app's shortcut modifier alone: Ctrl on Windows, Command on macOS. */
const primaryModifierOnly = (event: { ctrlKey: boolean; metaKey: boolean }) => event.ctrlKey !== event.metaKey;
const modifierName = () => (/Mac|iPhone|iPad/.test(navigator.platform) ? "⌘" : "Ctrl");

/** A formatting button's tooltip: its name, then what Ctrl+click (Command+click on macOS) turns on. */
function modeTitle(isEn: boolean, name: string, mode: string) {
  return isEn ? `${name}\n${modifierName()}+click: ${mode}` : `${name}\n${modifierName()}+左键：${mode}`;
}

/** The rows' alignment: three buttons, the chosen one pressed. */
export function AlignmentControls({
  isEn,
  formulaAlignment,
  onAlignment,
}: {
  isEn: boolean;
  formulaAlignment: FormulaAlignment;
  onAlignment: (alignment: FormulaAlignment) => void;
}) {
  return (
    <>
      {(
        [
          ["left", AlignLeftIcon, isEn ? "Align left" : "左对齐"],
          ["center", AlignCenterIcon, isEn ? "Centre" : "居中"],
          ["right", AlignRightIcon, isEn ? "Align right" : "右对齐"],
        ] as const
      ).map(([alignment, Icon, label]) => (
        <Button
          key={alignment}
          kind="icon"
          chosen={formulaAlignment === alignment}
          aria-label={label}
          title={label}
          aria-pressed={formulaAlignment === alignment}
          data-formula-alignment={alignment}
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => onAlignment(alignment)}
        >
          <Icon />
        </Button>
      ))}
    </>
  );
}

/**
 * The formatting buttons: bold and italic (a click on the selection; Ctrl+click turns the mode on or off for what is
 * typed next), then the background and the text colour. Each colour is a split button: its icon applies the colour it
 * shows at once (on the selection, else on or off for what is typed next), the arrow beside it opens the colours.
 */
export function FormulaFormattingControls({ editorRef, isEn, typing, vertical = false }: Props) {
  const [menu, setMenu] = useState<ColorKind | null>(null);
  const [popoverStyle, setPopoverStyle] = useState<CSSProperties>();
  const groupRef = useRef<HTMLDivElement>(null);
  const popoverRef = useRef<HTMLDivElement>(null);
  const selectionTargetRef = useRef<MathEditorSelectionTarget | null>(null);

  const closeMenu = () => {
    setMenu(null);
    selectionTargetRef.current = null;
  };

  useEffect(() => {
    if (!menu) return;
    const close = (event: PointerEvent) => {
      const control = groupRef.current?.querySelector(`[data-color-control="${menu}"]`);
      if (event.target instanceof Node && (control?.contains(event.target) || popoverRef.current?.contains(event.target))) {
        return;
      }
      closeMenu();
    };
    const closeFromKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      closeMenu();
    };
    document.addEventListener("pointerdown", close, true);
    document.addEventListener("keydown", closeFromKey, true);
    return () => {
      document.removeEventListener("pointerdown", close, true);
      document.removeEventListener("keydown", closeFromKey, true);
    };
  }, [menu]);

  // The colours are on <body> with fixed coordinates taken from their split button: in a row below or above it
  // (wherever there is more room), in a column beside it (towards the window's middle).
  useLayoutEffect(() => {
    if (!menu) {
      setPopoverStyle(undefined);
      return;
    }
    const place = () => {
      const trigger = groupRef.current?.querySelector<HTMLElement>(`[data-color-control="${menu}"]`);
      if (!trigger) return;
      const rect = trigger.getBoundingClientRect();
      const width = popoverRef.current?.offsetWidth ?? 190;
      const height = popoverRef.current?.offsetHeight ?? 0;
      let next: CSSProperties;
      if (vertical) {
        const toRight = rect.left + rect.width / 2 < window.innerWidth / 2;
        const left = Math.round(toRight ? rect.right + 6 : rect.left - width - 6);
        const top = Math.round(Math.max(8, Math.min(rect.top, window.innerHeight - height - 8)));
        next = { left, top };
      } else {
        const left = Math.round(Math.max(8, Math.min(rect.left, window.innerWidth - width - 8)));
        const below = window.innerHeight - rect.bottom;
        const opensUpward = below < height + 14 && rect.top > below;
        next = opensUpward ? { left, top: Math.round(rect.top - height - 6) } : { left, top: Math.round(rect.bottom + 6) };
      }
      setPopoverStyle((current) => (current?.left === next.left && current?.top === next.top ? current : next));
    };
    place();
    // its size is known once it is drawn
    const frame = window.requestAnimationFrame(place);
    window.addEventListener("resize", place);
    window.addEventListener("scroll", place, true);
    return () => {
      window.cancelAnimationFrame(frame);
      window.removeEventListener("resize", place);
      window.removeEventListener("scroll", place, true);
    };
  }, [menu, vertical]);

  const preserveFormulaFocus = (event: ReactPointerEvent<HTMLElement>) => {
    event.preventDefault();
    event.stopPropagation();
  };

  const rememberFormulaSelection = () => {
    selectionTargetRef.current = editorRef.current?.captureSelectionTarget() ?? null;
  };

  const preserveFormulaSelection = (event: ReactPointerEvent<HTMLElement>) => {
    preserveFormulaFocus(event);
    const liveTarget = editorRef.current?.captureSelectionTarget() ?? null;
    if (liveTarget) selectionTargetRef.current = liveTarget;
  };

  /** Bold or italic on the selection; false when nothing is selected. */
  const applySelectedStyle = (kind: "bold" | "italic") => {
    const target = selectionTargetRef.current ?? editorRef.current?.captureSelectionTarget() ?? null;
    if (target) editorRef.current?.applySelectionStyle({ kind }, target);
    selectionTargetRef.current = null;
    return Boolean(target);
  };

  /** Bold / italic: a click on the selection; Ctrl+click turns the mode on or off; a click with no selection ends it. */
  const pressStyle = (event: ReactPointerEvent<HTMLButtonElement> | null, kind: "bold" | "italic") => {
    if (event) preserveFormulaSelection(event);
    const setMode = kind === "bold" ? typing.setBold : typing.setItalic;
    if (event && primaryModifierOnly(event)) {
      selectionTargetRef.current = null;
      setMode((enabled) => !enabled);
      return;
    }
    if (!applySelectedStyle(kind)) setMode(false);
  };

  const colorState = (kind: ColorKind) => (kind === "color" ? typing.color : typing.background);
  const styleKind = (kind: ColorKind) => (kind === "color" ? ("color" as const) : ("backgroundColor" as const));

  /** A colour ("none": Automatic) on the selection when there is one, else for what is typed next. */
  const applyColor = (kind: ColorKind, value: string) => {
    const state = colorState(kind);
    const target = selectionTargetRef.current ?? editorRef.current?.captureSelectionTarget() ?? null;
    if (target) editorRef.current?.applySelectionStyle({ kind: styleKind(kind), value }, target);
    else state.setOn(value !== "none");
    if (value !== "none") state.set(value);
    closeMenu();
  };

  /** The icon: the colour it shows, on the selection; with no selection the typing colour on or off. */
  const applyShownColor = (kind: ColorKind) => {
    const state = colorState(kind);
    const target = selectionTargetRef.current ?? editorRef.current?.captureSelectionTarget() ?? null;
    if (target) editorRef.current?.applySelectionStyle({ kind: styleKind(kind), value: state.value }, target);
    else state.setOn(!state.on);
    closeMenu();
  };

  const toggleMenu = (kind: ColorKind) => {
    // opening the colours without a selection must not create or move one
    selectionTargetRef.current = selectionTargetRef.current ?? editorRef.current?.captureSelectionTarget() ?? null;
    if (menu === kind) closeMenu();
    else setMenu(kind);
  };

  const colorControl = (kind: ColorKind) => {
    const state = colorState(kind);
    const name =
      kind === "color" ? (isEn ? "Font color" : "字体颜色") : isEn ? "Background color" : "背景颜色";
    const More = vertical ? CaretRightIcon : CaretDownIcon;
    return (
      <div className={styles.split} data-color-control={kind} data-orientation={vertical ? "vertical" : "horizontal"}>
        <Button
          kind="icon"
          active={state.on}
          style={{ [kind === "color" ? "--local-format-color" : "--local-background-color"]: state.value } as CSSProperties}
          aria-label={name}
          title={name}
          aria-pressed={state.on}
          {...(kind === "color"
            ? { "data-formula-font-color": state.on ? "typing" : "" }
            : { "data-formula-background": state.on ? "typing" : "" })}
          onPointerEnter={rememberFormulaSelection}
          onPointerDown={preserveFormulaSelection}
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => applyShownColor(kind)}
        >
          {kind === "color" ? <FontColorIcon /> : <BackgroundColorIcon />}
        </Button>
        <Button
          kind="pointer"
          active={menu === kind}
          data-orientation={vertical ? "vertical" : "horizontal"}
          aria-label={isEn ? `${name}: colors` : `${name}：选择颜色`}
          title={isEn ? `${name}: colors` : `${name}：选择颜色`}
          aria-haspopup="dialog"
          aria-expanded={menu === kind}
          data-color-more={kind}
          onPointerEnter={rememberFormulaSelection}
          onPointerDown={preserveFormulaSelection}
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => toggleMenu(kind)}
        >
          <More small />
        </Button>
      </div>
    );
  };

  return (
    <div
      ref={groupRef}
      className={styles.group}
      data-orientation={vertical ? "vertical" : "horizontal"}
      role="toolbar"
      aria-orientation={vertical ? "vertical" : "horizontal"}
      aria-label={isEn ? "Formula formatting" : "公式格式"}
    >
      <Button
        kind="icon"
        active={typing.bold}
        aria-label={isEn ? "Bold" : "粗体"}
        title={modeTitle(isEn, isEn ? "Bold" : "粗体", isEn ? "bold mode" : "粗体模式")}
        aria-pressed={typing.bold}
        data-formula-bold
        onPointerEnter={rememberFormulaSelection}
        onPointerDown={(event) => pressStyle(event, "bold")}
        onClick={(event) => {
          if (event.detail === 0) pressStyle(null, "bold");
        }}
      >
        <BoldIcon />
      </Button>
      <Button
        kind="icon"
        active={typing.italic}
        aria-label={isEn ? "Italic" : "斜体"}
        title={modeTitle(isEn, isEn ? "Italic" : "斜体", isEn ? "italic mode" : "斜体模式")}
        aria-pressed={typing.italic}
        data-formula-italic
        onPointerEnter={rememberFormulaSelection}
        onPointerDown={(event) => pressStyle(event, "italic")}
        onClick={(event) => {
          if (event.detail === 0) pressStyle(null, "italic");
        }}
      >
        <ItalicIcon />
      </Button>
      {colorControl("background")}
      {colorControl("color")}
      {menu && (
        <FormulaColorPopover
          ref={popoverRef}
          kind={menu}
          style={popoverStyle}
          isEn={isEn}
          current={colorState(menu).on ? colorState(menu).value : null}
          onApply={(value) => applyColor(menu, value)}
        />
      )}
    </div>
  );
}
