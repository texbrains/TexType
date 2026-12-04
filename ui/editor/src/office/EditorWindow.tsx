// The editor window an add-in opens for one formula: the editor inside Office's frame (size, undo and redo, cancel,
// insert). It talks to the app only through its bridge: it reads the formula when the app opens one and answers
// with the inserted LaTeX or a cancel.
import { useEffect, useMemo, useRef, useState } from "react";
import { EditorWorkspace } from "../workspace/EditorWorkspace";
import type { LayoutModule, LayoutStore, Orientation } from "../layout/ModuleLayout";
import type { ModuleSpec } from "../layout/layoutRules";
import type { MathEditorHandle } from "../editor/MathEditor";
import { useDocumentSession, useHistoryManager, useHistorySnapshot } from "../history/EditorSession";
import { useEditorStore } from "../stores/editorStore";
import type { FormulaLine } from "../types/formula";
import { CHINESE_FONT_SIZES, pointSizes, wordFontSize } from "./fontSizes";
import { onApplyShortcut } from "./applyShortcut";
import { isSingleCompleteLatexEnvironment } from "@app/kernel/latex/environment.ts";
import { insertFailure } from "./messages";
import type { EditorBridge, EditorInput } from "./bridge";
import { Button } from "../controls/Button";
import { Box } from "../controls/Box";
import { CaretDownIcon, CheckIcon, CloseIcon, RedoIcon, UndoIcon } from "../controls/icons";
import styles from "./EditorWindow.module.css";

const TOAST_MS = 4000;

// The window's own modules and their default places: the size first on the bottom edge (after the layout button), undo
// / redo then Cancel and Insert at its end. Insert cannot be removed.
const SPECS = {
  size: { id: "size", kind: "tool", removable: true, place: { edge: "bottom", half: "start", order: 10 } },
  history: { id: "history", kind: "tool", removable: true, place: { edge: "bottom", half: "end", order: 10 } },
  actions: { id: "actions", kind: "tool", removable: false, place: { edge: "bottom", half: "end", order: 20 } },
} satisfies Record<string, ModuleSpec>;

/** The rows as the one formula the app converts: several rows anchored on their left edge, as the editor stacks
 * them (one environment written over several rows stays as written). */
function latexOf(lines: readonly FormulaLine[]): string {
  const rows = lines.map((line) => line.latex.trim()).filter(Boolean);
  const joined = rows.join("\n");
  if (rows.length <= 1 || isSingleCompleteLatexEnvironment(joined)) return joined;
  return `\\begin{aligned}${rows.map((row) => `&${row}`).join("\\\\")}\\end{aligned}`;
}

export function EditorWindow({ bridge }: { bridge: EditorBridge }) {
  const editorRef = useRef<MathEditorHandle>(null);
  const history = useHistoryManager();
  const historyState = useHistorySnapshot();
  const { replaceDocumentWithHistory } = useDocumentSession(editorRef);
  const isEn = useEditorStore((state) => state.language) === "en";
  const [input, setInput] = useState<EditorInput | null>(null);
  const [formulaNumber, setFormulaNumber] = useState(0);
  const [fontSizePt, setFontSizePt] = useState(12);
  const [toast, setToast] = useState("");
  // an insert the app is converting (the insert button's bar fills meanwhile)
  const [inserting, setInserting] = useState(false);
  // what the formula was when opened, to tell whether the user changed it
  const opened = useRef("");
  const finishing = useRef(false);

  const open = async () => {
    const next = await bridge.input();
    if (!next) return;
    const lines = [{ id: crypto.randomUUID(), latex: next.latex ?? "" }];
    const store = useEditorStore.getState();
    store.replaceDocumentState({
      title: "",
      lines,
      activeLineId: lines[0].id,
      formulaAlignment: store.formulaAlignment,
      selectionByLineId: {},
    });
    history.clear();
    const size = wordFontSize(next.fontSizePt);
    opened.current = `${size}\n${latexOf(lines)}`;
    finishing.current = false;
    setInserting(false);
    setFontSizePt(size);
    setInput(next);
    setFormulaNumber((number) => number + 1);
  };

  const insert = async () => {
    if (finishing.current || !input) return;
    history.commitPendingTransaction();
    const latex = latexOf(useEditorStore.getState().lines);
    if (!latex) {
      setToast(isEn ? "Enter a formula before inserting" : "请输入公式后再插入");
      return;
    }
    finishing.current = true;
    setInserting(true);
    try {
      await bridge.done({ kind: "inserted", latex, fontSizePt });
    } catch (reason) {
      // the app could not convert it: the formula stays for the user to correct
      finishing.current = false;
      setToast(insertFailure(String(reason), isEn));
    }
    setInserting(false);
  };

  const cancel = async () => {
    if (finishing.current) return;
    finishing.current = true;
    await bridge.done({ kind: "cancelled" });
  };

  /** The title bar's close: a changed formula is inserted, anything else is cancelled. */
  const close = () => {
    const latex = latexOf(useEditorStore.getState().lines);
    void (latex && `${fontSizePt}\n${latex}` !== opened.current ? insert() : cancel());
  };

  // the bridge's handlers are registered once; they call the latest render's functions
  const latest = useRef({ open, insert, close });
  latest.current = { open, insert, close };
  useEffect(() => {
    bridge.onOpen(() => void latest.current.open());
    bridge.onCloseRequested(() => latest.current.close());
    void latest.current.open();
  }, [bridge]);
  useEffect(() => onApplyShortcut(() => void latest.current.insert()), []);
  // each opened formula starts with the caret at its end; its rows mount in this render
  useEffect(() => {
    if (!formulaNumber) return;
    const frame = window.requestAnimationFrame(() => editorRef.current?.focus({ moveToEnd: true }));
    return () => window.cancelAnimationFrame(frame);
  }, [formulaNumber]);
  useEffect(() => {
    if (!toast) return;
    const timer = window.setTimeout(() => setToast(""), TOAST_MS);
    return () => window.clearTimeout(timer);
  }, [toast]);

  const layoutStore = useMemo<LayoutStore>(
    () => ({ read: () => bridge.readLayout(), write: (layout) => bridge.writeLayout(layout) }),
    [bridge],
  );

  // a word and the size over a hairline, with a pointer; in a column only the size's short name (小二, 10.5). The
  // list itself is the system's, invisible over it.
  const sizeName = CHINESE_FONT_SIZES.find((size) => size.pt === fontSizePt)?.name;
  const points = `${fontSizePt} ${isEn ? "pt" : "磅"}`;
  const sizeControl = (orientation: Orientation) => (
    <label className={styles.size} data-orientation={orientation} title={isEn ? "Formula font size" : "公式字号"}>
      {orientation === "horizontal" ? (
        <>
          <span className={styles.sizeWord}>{isEn ? "Size" : "字号"}</span>
          <span className={styles.sizeValue} aria-hidden="true">
            {sizeName ? `${sizeName}（${points}）` : points}
          </span>
          <CaretDownIcon small />
        </>
      ) : (
        <span className={styles.sizeValue} aria-hidden="true">
          {sizeName ?? fontSizePt}
        </span>
      )}
      <select
        className={styles.sizeSelect}
        value={fontSizePt}
        aria-label={isEn ? "Formula font size" : "公式字号"}
        onChange={(event) => setFontSizePt(wordFontSize(Number(event.target.value)))}
      >
        <optgroup label={isEn ? "Chinese sizes" : "中文字号"}>
          {CHINESE_FONT_SIZES.map((size) => (
            <option key={size.name} value={size.pt}>
              {isEn ? `${size.name} (${size.pt} pt)` : `${size.name}（${size.pt} 磅）`}
            </option>
          ))}
        </optgroup>
        <optgroup label={isEn ? "Point sizes" : "磅值"}>
          {pointSizes(fontSizePt).map((pt) => (
            <option key={pt} value={pt}>
              {isEn ? `${pt} pt` : `${pt} 磅`}
            </option>
          ))}
        </optgroup>
      </select>
    </label>
  );

  const undoRedo = (
    <>
      <Button
        kind="icon"
        aria-label={isEn ? "Undo" : "撤销"}
        title={isEn ? "Undo (Ctrl+Z)" : "撤销（Ctrl+Z）"}
        onClick={() => history.requestUndo()}
        disabled={!historyState.canUndo || historyState.isReplaying}
      >
        <UndoIcon />
      </Button>
      <Button
        kind="icon"
        aria-label={isEn ? "Redo" : "重做"}
        title={isEn ? "Redo (Ctrl+Y)" : "重做（Ctrl+Y）"}
        onClick={() => history.requestRedo()}
        disabled={!historyState.canRedo || historyState.isReplaying}
      >
        <RedoIcon />
      </Button>
    </>
  );

  // in a column: icons, named by their tooltips
  const insertName = input?.latex ? (isEn ? "Update" : "更新公式") : isEn ? "Insert" : "完成并插入";
  const actions = (orientation: Orientation) => {
    const compact = orientation === "vertical";
    const cancelName = isEn ? "Cancel" : "取消";
    return (
      <>
        <Button
          kind="secondary"
          compact={compact}
          aria-label={compact ? cancelName : undefined}
          title={compact ? cancelName : undefined}
          onClick={() => void cancel()}
        >
          {compact ? <CloseIcon /> : cancelName}
        </Button>
        <Button
          kind="primary"
          compact={compact}
          busy={inserting}
          aria-label={compact ? insertName : undefined}
          onClick={() => void insert()}
          aria-keyshortcuts="Control+S"
          title={compact ? `${insertName}${isEn ? " (Ctrl+S)" : "（Ctrl+S）"}` : isEn ? "Insert and close (Ctrl+S)" : "插入并关闭（Ctrl+S）"}
        >
          {compact ? <CheckIcon /> : insertName}
        </Button>
      </>
    );
  };

  const windowModules: LayoutModule[] = [
    { spec: SPECS.size, label: isEn ? "Size" : "字号", render: sizeControl },
    { spec: SPECS.history, label: isEn ? "Undo and redo" : "撤销与重做", render: () => undoRedo },
    { spec: SPECS.actions, label: isEn ? "Cancel and insert" : "取消与插入", render: actions },
  ];

  return (
    <>
      <EditorWorkspace
        windowModules={windowModules}
        layoutStore={layoutStore}
        editorRef={editorRef}
        editorInstanceKey={String(formulaNumber)}
        onReplaceDocument={replaceDocumentWithHistory}
      />
      {toast && (
        <Box role="status" style={{ left: "50%", bottom: 42, transform: "translateX(-50%)" }}>
          <span className={styles.toast}>{toast}</span>
        </Box>
      )}
    </>
  );
}
