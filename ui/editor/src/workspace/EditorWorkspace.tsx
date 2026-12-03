import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Button } from "../controls/Button";
import { LatexLogo } from "../controls/icons";
import { MathEditor } from "../editor/MathEditor";
import { FormulaToolbar } from "../toolbar/FormulaToolbar";
import { LatexSourceEditor } from "../source-editor/LatexSourceEditor";
import { formatLatexSourceForEditor } from "../source-editor/latexSourceEditorSupport";
import { useEditorStore } from "../stores/editorStore";
import { formatFormulaLinesUniversal } from "../clipboard/LatexCopyService";
import { parseUniversalLatexSourceDraft } from "../clipboard/latexSourceParse";
import { normalizeChineseLatex } from "../editor/normalizeChineseLatex";
import { storedLatexToUser, userLatexToStored } from "@app/kernel/latex/exam-zh-symbols.ts";
import { reconcileFormulaLines } from "../history/documentHistory";
import { useHistorySnapshot } from "../history/EditorSession";
import type { FormulaAlignment, FormulaLine } from "../types/formula";
import { AlignmentControls, FormulaFormattingControls, useTypingStyle } from "./FormulaFormattingControls";
import { FormulaContextMenu } from "./FormulaContextMenu";
import { ModuleLayout, useWindowLayout, type LayoutModule } from "../layout/ModuleLayout";
import type { ModuleSpec } from "../layout/layoutRules";
import type { EditorWorkspaceProps } from "./workspaceTypes";
import styles from "./EditorWorkspace.module.css";

const SOURCE_SHORTCUT = "Ctrl+\\";
const SOURCE_SHORTCUT_KEYS = "Control+Backslash";

// The workspace's own modules and their default places: after the window's size (bottom edge, order 10) the
// alignment, formatting and source toggle; the symbol panel on the right. The layout button comes first.
const LAYOUT_BUTTON_PLACE: ModuleSpec["place"] = { edge: "bottom", half: "start", order: 0 };
const SPECS = {
  alignment: { id: "alignment", kind: "tool", removable: true, place: { edge: "bottom", half: "start", order: 20 } },
  format: { id: "format", kind: "tool", removable: true, place: { edge: "bottom", half: "start", order: 30 } },
  source: { id: "source", kind: "tool", removable: true, place: { edge: "bottom", half: "start", order: 40 } },
  symbols: { id: "symbols", kind: "panel", removable: true, place: { edge: "right", half: "start", order: 0 } },
} satisfies Record<string, ModuleSpec>;

interface SourceDraftFallback {
  source: string;
  error: string;
  previewLines: FormulaLine[] | null;
}

/**
 * The Office window's editor: the formula rows with the LaTeX source dock in the centre, and every control a module of
 * the module layer (ui/editor/src/layout): the window's own (size, undo / redo, Cancel and Insert), the alignment,
 * the formatting, the source toggle and the symbol panel, each movable to any edge and removable.
 */
export function EditorWorkspace({
  windowModules,
  layoutStore,
  editorRef,
  editorInstanceKey,
  onPasteImage,
  onReplaceDocument,
}: EditorWorkspaceProps) {
  const workspaceRef = useRef<HTMLElement>(null);
  // where the formula's right-click menu is open
  const [menuAt, setMenuAt] = useState<{ x: number; y: number } | null>(null);
  const closeMenu = useCallback(() => setMenuAt(null), []);
  const [sourceOpen, setSourceOpen] = useState(false);
  const [sourceDraftFallback, setSourceDraftFallback] = useState<SourceDraftFallback | null>(null);
  const [sourceFocused, setSourceFocused] = useState(false);
  const sourceFocusedRef = useRef(false);
  const typing = useTypingStyle();
  const title = useEditorStore((state) => state.title);
  const lines = useEditorStore((state) => state.lines);
  const activeLineId = useEditorStore((state) => state.activeLineId);
  const isEn = useEditorStore((state) => state.language) === "en";
  const zoom = useEditorStore((state) => state.zoom);
  const formulaAlignment = useEditorStore((state) => state.formulaAlignment);
  const setFormulaAlignment = useEditorStore((state) => state.setFormulaAlignment);
  const latexFormatProfile = useEditorStore((state) => state.latexFormatProfile);
  // the source is written in the user's spelling of the congruence and similarity signs
  const examZhSymbols = useEditorStore((state) => state.examZhSymbols);
  const historyReplayActive = useHistorySnapshot().isReplaying;
  const sourceLatex = useMemo(
    () => storedLatexToUser(formatLatexSourceForEditor(formatFormulaLinesUniversal(lines, latexFormatProfile))),
    // examZhSymbols: storedLatexToUser reads the setting
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [lines, latexFormatProfile, examZhSymbols],
  );

  const handleSourceFocusChange = (focused: boolean) => {
    sourceFocusedRef.current = focused;
    setSourceFocused(focused);
  };

  useLayoutEffect(() => {
    setSourceDraftFallback(null);
    handleSourceFocusChange(false);
  }, [editorInstanceKey]);

  useLayoutEffect(() => {
    if (!historyReplayActive) return;
    setSourceDraftFallback(null);
    handleSourceFocusChange(false);
  }, [historyReplayActive]);

  // Closing the source ends its draft and its focus: the rows answer again (a blur just before the close is cut
  // short by the editor's unmount and would leave them a preview).
  useEffect(() => {
    if (sourceOpen) return;
    setSourceDraftFallback(null);
    handleSourceFocusChange(false);
  }, [sourceOpen]);

  // Ctrl+\ moves focus between the formula and the LaTeX source, opening the source when needed.
  useEffect(() => {
    const toggleFormulaSourceFocus = (event: KeyboardEvent) => {
      if (
        event.isComposing ||
        !event.ctrlKey ||
        event.metaKey ||
        event.altKey ||
        event.shiftKey ||
        event.code !== "Backslash"
      ) {
        return;
      }
      const workspace = workspaceRef.current;
      if (!workspace || !event.composedPath().includes(workspace)) return;
      event.preventDefault();
      event.stopImmediatePropagation();

      if (sourceFocusedRef.current) {
        handleSourceFocusChange(false);
        window.requestAnimationFrame(() => editorRef.current?.focus());
        return;
      }
      setSourceOpen(true);
      // the source editor mounts after the next render
      const focusSource = () => {
        const content = workspaceRef.current?.querySelector<HTMLElement>("[data-source-editor] .cm-content");
        content?.focus({ preventScroll: true });
        return Boolean(content);
      };
      window.requestAnimationFrame(() => {
        if (!focusSource()) window.requestAnimationFrame(focusSource);
      });
    };
    document.addEventListener("keydown", toggleFormulaSourceFocus, true);
    return () => document.removeEventListener("keydown", toggleFormulaSourceFocus, true);
  }, [editorRef]);

  const applyFormulaAlignment = (alignment: FormulaAlignment) => {
    setFormulaAlignment(alignment);
    editorRef.current?.focus();
  };

  // A source edit replaces the rows as it is typed; an incomplete one only previews.
  const applySource = (source: string) => {
    const parsed = parseUniversalLatexSourceDraft(source, latexFormatProfile);
    if (!parsed.valid) {
      const previewValues = (parsed.previewValues ?? parsed.values).map((value) =>
        normalizeChineseLatex(userLatexToStored(value)),
      );
      setSourceDraftFallback({
        source,
        error: parsed.error ?? "invalid-latex",
        previewLines: previewValues.length
          ? reconcileFormulaLines(previewValues, lines, parsed.modes, parsed.displayStyles)
          : null,
      });
      return parsed;
    }

    setSourceDraftFallback(null);
    const values = parsed.values.map((value) => normalizeChineseLatex(userLatexToStored(value)));
    const nextLines = reconcileFormulaLines(values, lines, parsed.modes, parsed.displayStyles);
    onReplaceDocument(
      {
        title,
        lines: nextLines,
        activeLineId: nextLines.some((line) => line.id === activeLineId) ? activeLineId : nextLines[0]?.id ?? null,
        formulaAlignment,
        selectionByLineId: sourceFocusedRef.current ? {} : editorRef.current?.getSelectionMap() ?? {},
      },
      "source-apply",
    );
    return parsed;
  };

  const renderVisualEditor = () => {
    const previewLines = sourceDraftFallback?.previewLines;
    if (sourceDraftFallback && !previewLines) {
      return (
        <section
          className={styles.draft}
          data-source-draft-error={sourceDraftFallback.error}
          aria-live="polite"
          aria-label={isEn ? "Unclosed LaTeX" : "LaTeX 未闭合"}
        >
          <div className={styles.draftHeading}>
            <LatexLogo small />
            <span>{isEn ? "Incomplete LaTeX environment" : "LaTeX 环境未闭合"}</span>
          </div>
          <pre className={styles.draftCode}>{sourceDraftFallback.source || " "}</pre>
        </section>
      );
    }

    const visualLines = previewLines ?? lines;
    return (
      <MathEditor
        key={editorInstanceKey}
        ref={editorRef}
        lines={visualLines}
        activeLineId={
          visualLines.some((line) => line.id === activeLineId) ? activeLineId : visualLines[0]?.id ?? null
        }
        formulaAlignment={formulaAlignment}
        zoom={zoom}
        persistentTypingStyle={typing.style}
        previewOnly={sourceFocused || Boolean(sourceDraftFallback)}
        onPreviewActivate={sourceDraftFallback ? undefined : () => handleSourceFocusChange(false)}
        draftError={sourceDraftFallback?.error}
        onPasteImage={previewLines ? undefined : onPasteImage}
        onContextMenu={previewLines ? undefined : (x, y) => setMenuAt({ x, y })}
      />
    );
  };

  const sourceToggleLabel = sourceOpen
    ? isEn ? "Hide LaTeX source" : "收起 LaTeX 源码"
    : isEn ? "Show LaTeX source" : "展开 LaTeX 源码";

  const modules: LayoutModule[] = [
    ...(windowModules ?? []),
    {
      spec: SPECS.alignment,
      label: isEn ? "Alignment" : "对齐方式",
      render: () => (
        <AlignmentControls isEn={isEn} formulaAlignment={formulaAlignment} onAlignment={applyFormulaAlignment} />
      ),
    },
    {
      spec: SPECS.format,
      label: isEn ? "Formatting" : "格式",
      render: (orientation) => (
        <FormulaFormattingControls editorRef={editorRef} isEn={isEn} typing={typing} vertical={orientation === "vertical"} />
      ),
    },
    {
      spec: SPECS.source,
      label: isEn ? "LaTeX source" : "LaTeX 源码",
      // in a column only its icon
      render: (orientation) => (
        <Button
          kind="icon"
          active={sourceOpen}
          aria-pressed={sourceOpen}
          aria-label={sourceToggleLabel}
          aria-keyshortcuts={SOURCE_SHORTCUT_KEYS}
          title={`${sourceToggleLabel}${isEn ? ` (${SOURCE_SHORTCUT})` : `（${SOURCE_SHORTCUT}）`}`}
          data-source-toggle
          onClick={() => setSourceOpen(!sourceOpen)}
        >
          <LatexLogo small={orientation === "vertical"} />
        </Button>
      ),
    },
    {
      spec: SPECS.symbols,
      label: isEn ? "Symbols and templates" : "符号与模板",
      render: (orientation) => (
        <FormulaToolbar
          horizontal={orientation === "horizontal"}
          onInsert={(command) => editorRef.current?.insertCommand(command)}
        />
      ),
    },
  ];

  const layout = useWindowLayout(modules, LAYOUT_BUTTON_PLACE, layoutStore);
  // The source opens where its button is: in the panel place of the LaTeX button's edge, outward of that edge's
  // tools, in place of the symbols when they are there (at their size, so nothing moves). Without the button (in the
  // tray; Ctrl+\ still opens it): on the symbols' edge, else at the bottom.
  const sourceEdge = layout.edgeOf(SPECS.source.id) ?? layout.edgeOf(SPECS.symbols.id) ?? "bottom";
  const sourcePanel = sourceOpen
    ? {
        edge: sourceEdge,
        id: "source",
        label: isEn ? "LaTeX source" : "LaTeX 源码",
        initialSize: { horizontal: 190, vertical: 320 },
        node: (
          <LatexSourceEditor
            key={editorInstanceKey}
            latex={sourceLatex}
            onLiveChange={applySource}
            onFocusChange={handleSourceFocusChange}
            forceExternalSync={historyReplayActive}
          />
        ),
      }
    : null;

  return (
    <main ref={workspaceRef} className={styles.workspace}>
      <ModuleLayout modules={modules} state={layout} transient={sourcePanel} isEn={isEn}>
        <section className={styles.pane}>
          <div className={styles.rows}>{renderVisualEditor()}</div>
        </section>
      </ModuleLayout>
      {menuAt && (
        <FormulaContextMenu
          at={menuAt}
          isEn={isEn}
          onInsert={(command) => editorRef.current?.insertCommand(command)}
          onClose={closeMenu}
        />
      )}
    </main>
  );
}

