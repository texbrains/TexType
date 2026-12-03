import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import { useEditorStore } from "../stores/editorStore";
import type { Command, CommandCategory } from "../types/command";
import { Button } from "../controls/Button";
import { TemplateButton } from "./TemplateButton";
import { toolbarGroups } from "./toolbarGroups";
import styles from "./FormulaToolbar.module.css";

interface Props {
  onInsert: (command: Command) => void;
  /** On the top or bottom edge: the tabs in one row and the templates in rows that scroll sideways. */
  horizontal?: boolean;
}

// a template row's height in the horizontal toolbar
const HORIZONTAL_TEMPLATE_HEIGHT = 30;

/**
 * The symbol panel: a tab per category and the templates/symbols of the active one. A click inserts. A tab shows its
 * templates at once (no entrance animation).
 */
export function FormulaToolbar({ onInsert, horizontal = false }: Props) {
  const [activeId, setActiveId] = useState<CommandCategory>("common");
  const isEn = useEditorStore((state) => state.language) === "en";
  // the button titles name commands in the user's spelling (exam-zh's \cong for ≌)
  useEditorStore((state) => state.examZhSymbols);
  const tabsRef = useRef<HTMLElement>(null);
  const templatesRef = useRef<HTMLDivElement>(null);
  const groups = toolbarGroups();
  const activeGroup = groups.find((group) => group.id === activeId) ?? groups[0];

  useLayoutEffect(() => {
    tabsRef.current
      ?.querySelector<HTMLElement>(`[data-category="${activeId}"]`)
      ?.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "auto" });
    // another category starts at its first template
    templatesRef.current?.scrollTo({ left: 0, top: 0, behavior: "auto" });
  }, [activeId]);

  // horizontal: the wheel scrolls the tabs and the templates sideways
  useEffect(() => {
    if (!horizontal) return;
    const scrollers = [tabsRef.current, templatesRef.current].filter((element): element is HTMLElement => Boolean(element));
    const wheel = (event: WheelEvent) => {
      if (event.ctrlKey || event.metaKey || Math.abs(event.deltaX) > Math.abs(event.deltaY)) return;
      const target = event.currentTarget as HTMLElement;
      if (target.scrollWidth <= target.clientWidth) return;
      event.preventDefault();
      target.scrollLeft += event.deltaY;
    };
    for (const scroller of scrollers) scroller.addEventListener("wheel", wheel, { passive: false });
    return () => {
      for (const scroller of scrollers) scroller.removeEventListener("wheel", wheel);
    };
  }, [horizontal]);

  const orientation = horizontal ? "horizontal" : "vertical";
  return (
    <aside className={styles.toolbar} data-orientation={orientation} aria-label={isEn ? "Formula toolbar" : "公式工具栏"}>
      <nav ref={tabsRef} className={styles.tabs} data-orientation={orientation} aria-label={isEn ? "Formula categories" : "公式分类"}>
        {groups.map((group) => {
          const active = group.id === activeGroup.id;
          return (
            <Button
              key={group.id}
              kind="text"
              chosen={active}
              data-category={group.id}
              aria-pressed={active}
              // a press opens the category: no wait for the click
              onPointerDown={(event) => {
                if (event.button === 0) setActiveId(group.id);
              }}
              onClick={() => setActiveId(group.id)}
            >
              {isEn ? group.labelEn : group.labelZh}
            </Button>
          );
        })}
      </nav>

      <div
        ref={templatesRef}
        className={styles.templates}
        data-orientation={orientation}
        style={horizontal ? ({ "--local-template-height": `${HORIZONTAL_TEMPLATE_HEIGHT}px` } as CSSProperties) : undefined}
        aria-label={isEn ? "Formula templates" : "公式模板"}
      >
        {activeGroup.items.map((item) => (
          <TemplateButton key={item.command.id} command={item.command} isEn={isEn} onInsert={onInsert} />
        ))}
      </div>
    </aside>
  );
}
