import type { RefObject } from "react";
import type { MathEditorHandle, MathEditorInsertionTarget } from "../editor/MathEditor";
import type { DocumentSnapshot, ReplaceDocumentEntry } from "../history/historyTypes";
import type { LayoutModule, LayoutStore } from "../layout/ModuleLayout";

export interface EditorWorkspaceProps {
  /** The window's own modules (the Office window: the size, undo / redo, Cancel and Insert). */
  windowModules?: readonly LayoutModule[];
  /** Where the window's layout is kept; without one it holds until the window closes. */
  layoutStore?: LayoutStore;
  editorRef: RefObject<MathEditorHandle | null>;
  /** Changes when another formula is opened: the rows and the source editor start afresh. */
  editorInstanceKey?: string;
  /** An image pasted into the rows (the entry point for recognizing it). */
  onPasteImage?: (file: File, target: MathEditorInsertionTarget) => void;
  onReplaceDocument: (snapshot: DocumentSnapshot, source: ReplaceDocumentEntry["source"]) => boolean;
}
