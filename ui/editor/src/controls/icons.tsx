// The one icon family of the editor (TeXBrains sheet): solid ink on a 24-unit grid, drawn at --icon-size; bars, letters
// and tools are straight solid shapes with square ends (bars 2.7 thick), arrows are swooshes or pointer triangles.
// The formatting row (alignment, B, I, the colour icons) shares one frame: top 4.4, foot 21.2, a colour bar where the
// alignment icons' last bar is. Colour appears only in the
// colour icons' bars (--local-format-color, --local-background-color, set by their button). Every icon in the
// interface comes from here (tools/check-structure.mjs).
// Generated outlines: the LaTeX logo from LM Roman (GUST Font License); B, I and the colour icons traced from the
// owner's drawings.
import type { ReactNode } from "react";
import styles from "./icons.module.css";

type IconProps = { small?: boolean };

function Icon({ small, children }: IconProps & { children: ReactNode }) {
  return (
    <svg className={small ? styles.small : styles.icon} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
      {children}
    </svg>
  );
}

/** The last edit taken back: a swoosh back to a pointer. */
export function UndoIcon({ small }: IconProps) {
  return <Icon small={small}><path d="M1.6 9.4 8.8 3.2v12.4z M8.2 7C14.8 6.8 20.6 9.1 22.6 17.6 19.5 12.9 15.3 11.7 8.2 12.1z M9.6 13.5c4.6-.2 8.3 1.2 10.7 5.8-3-3.3-6.1-4.3-10.7-4.3z M11 16.3c3.2 0 5.8 1 7.6 4.2-2.4-2.2-4.6-3-7.6-3.1z" /></Icon>;
}

/** The edit put back: the undo swoosh mirrored. */
export function RedoIcon({ small }: IconProps) {
  return <Icon small={small}><path transform="translate(24 0) scale(-1 1)" d="M1.6 9.4 8.8 3.2v12.4z M8.2 7C14.8 6.8 20.6 9.1 22.6 17.6 19.5 12.9 15.3 11.7 8.2 12.1z M9.6 13.5c4.6-.2 8.3 1.2 10.7 5.8-3-3.3-6.1-4.3-10.7-4.3z M11 16.3c3.2 0 5.8 1 7.6 4.2-2.4-2.2-4.6-3-7.6-3.1z" /></Icon>;
}

/** Rows to the left: a pointer and bars ragged right. */
export function AlignLeftIcon({ small }: IconProps) {
  return <Icon small={small}><path d="M1.4 12 6.2 8.6v6.8z M8 4.4h14v2.7h-14z M8 9.1h9v2.7h-9z M8 13.8h12v2.7h-12z M8 18.5h7v2.7h-7z" /></Icon>;
}

/** Rows centred: bars on a middle line. */
export function AlignCenterIcon({ small }: IconProps) {
  return <Icon small={small}><path d="M2.5 4.4h19v2.7h-19z M6 9.1h12v2.7h-12z M4 13.8h16v2.7h-16z M7 18.5h10v2.7h-10z" /></Icon>;
}

/** Rows to the right: a pointer and bars ragged left. */
export function AlignRightIcon({ small }: IconProps) {
  return <Icon small={small}><path d="M22.6 12 17.8 8.6v6.8z M2 4.4h14v2.7h-14z M7 9.1h9v2.7h-9z M4 13.8h12v2.7h-12z M9 18.5h7v2.7h-7z" /></Icon>;
}

/** Bold: a slanted heavy B between two speed bars. */
export function BoldIcon({ small }: IconProps) {
  return <Icon small={small}><path fillRule="evenodd" d="M11.62 5.49L18.76 5.49C20.47 5.49 21.62 6.86 21.62 8.74C21.62 10.63 20.27 12.12 18.78 12.27C20.07 12.51 20.67 13.6 20.67 14.79C20.67 15.59 20.57 16.04 20.07 16.04L17.55 16.04L13.49 20.11L2.38 20.11L6.42 10.01L7.1 10.01ZM10.6 8.84L17.49 8.84L16.86 10.43Q16.67 10.91 16.19 10.91L9.78 10.91ZM8.69 14L15.71 14C15.95 14 15.87 14.6 15.67 15.03C15.35 15.79 14.92 16.18 14.32 16.18L7.81 16.18ZM7.91 4.4L11.48 4.4L6.84 9.04L3.27 9.04ZM17.87 16.96L21.44 16.96L17.2 21.2L13.63 21.2Z" /></Icon>;
}

/** Italic: a slanted I between two speed bars. */
export function ItalicIcon({ small }: IconProps) {
  return <Icon small={small}><path d="M13.68 5.49L20.52 5.49L19.35 8.41L15.74 8.41L12.23 17.19L14.67 17.19L11.75 20.11L3.48 20.11L4.65 17.19L8.26 17.19L11.78 8.41L10.76 8.41ZM9.97 4.4L13.54 4.4L9.53 8.41L5.96 8.41ZM15.9 17.19L19.47 17.19L15.46 21.2L11.89 21.2Z" /></Icon>;
}

/** The layout: the window as four solid regions. */
export function LayoutIcon({ small }: IconProps) {
  return <Icon small={small}><path d="M2.5 3h19v4.2h-19z M2.5 9.2h5.6V21H2.5z M10.1 9.2h11.4v6.4H10.1z M10.1 17.6h11.4V21H10.1z" /></Icon>;
}

/** A matrix: solid square brackets round four cells. */
export function MatrixIcon({ small }: IconProps) {
  return <Icon small={small}><path d="M3 3h4.4v2.4H5.6v13.2h1.8V21H3z M21 3h-4.4v2.4h1.8v13.2h-1.8V21H21z M8 7.6h3.2v3.2H8z M12.8 7.6H16v3.2h-3.2z M8 13.2h3.2v3.2H8z M12.8 13.2H16v3.2h-3.2z" /></Icon>;
}

/** More, below: a pointer triangle. */
export function CaretDownIcon({ small }: IconProps) {
  return <Icon small={small}><path d="M6.5 9h11L12 15.5z" /></Icon>;
}

/** More, beside: a pointer triangle. */
export function CaretRightIcon({ small }: IconProps) {
  return <Icon small={small}><path d="M9 6.5v11l6.5-5.5z" /></Icon>;
}

/** Removed: a solid bin, two slots cut out. */
export function TrashIcon({ small }: IconProps) {
  return <Icon small={small}><path d="M9.4 2.8h5.2v2H9.4z M4.6 5.4h14.8v2.4H4.6z M6.2 8.8h11.6l-1 11.3c-.1.9-.8 1.5-1.7 1.5H8.9c-.9 0-1.6-.6-1.7-1.5z M9.8 11v7.6h1.5V11z M12.7 11v7.6h1.5V11z" /></Icon>;
}

/** Back to the default: a solid ring turning back to a pointer. */
export function ResetIcon({ small }: IconProps) {
  return <Icon small={small}><path d="M7.07 5.56A8.6 8.6 0 1 0 17.53 6.01L15.79 8.08A5.9 5.9 0 1 1 8.62 7.77z M13.44 4.35L18.97 4.29L14.35 9.8z" /></Icon>;
}

/** Another colour: a solid plus. */
export function PlusIcon({ small }: IconProps) {
  return <Icon small={small}><path d="M10.7 4h2.6v6.7H20v2.6h-6.7V20h-2.6v-6.7H4v-2.6h6.7z" /></Icon>;
}

/** Cancel: a solid cross. */
export function CloseIcon({ small }: IconProps) {
  return <Icon small={small}><path d="M6.2 4.4 12 10.2l5.8-5.8 1.8 1.8-5.8 5.8 5.8 5.8-1.8 1.8-5.8-5.8-5.8 5.8-1.8-1.8 5.8-5.8-5.8-5.8z" /></Icon>;
}

/** Insert: a solid tick. */
export function CheckIcon({ small }: IconProps) {
  return <Icon small={small}><path d="M3.4 12.8l1.9-1.9 4.4 4.4 9-9 1.9 1.9-10.9 10.9z" /></Icon>;
}

/** The font colour: a flat-topped A, its crossbar cut free of the left leg, over a bar in the chosen colour. */
export function FontColorIcon() {
  return (
    <Icon>
      <path d="M11.13 4.4 14.31 4.4 19.64 16.8 15.62 16.8 14.48 14.15 9.86 14.15 11.12 11.84 13.49 11.84 11.94 8.25 7.27 16.8 4.36 16.8z" />
      <rect className={styles.colorBar} x="2.5" y="18.5" width="19" height="2.7" />
    </Icon>
  );
}

/** A colour sample in the colour menus: the A alone, centred, in the colour it stands for (currentColor). */
export function SampleIcon() {
  return (
    <Icon>
      <path transform="translate(0 2.2)" d="M11.13 4.4 14.31 4.4 19.64 16.8 15.62 16.8 14.48 14.15 9.86 14.15 11.12 11.84 13.49 11.84 11.94 8.25 7.27 16.8 4.36 16.8z" />
    </Icon>
  );
}

/** The background colour: a paint roller (roller, arm, grip, set apart) over a framed bar filled with the chosen colour. */
export function BackgroundColorIcon() {
  return (
    <Icon>
      <path d="M5 4.4 16.47 4.4 16.47 8.92 5 8.92z M17.57 6.01 19.47 6.01 19.47 11.92 11.02 11.92 11.02 10.02 17.57 10.02z M10.17 13.02 13.11 13.02 13.11 16.8 10.17 16.8z" />
      <path fillRule="evenodd" d="M2.5 18.5 21.5 18.5 21.5 21.2 2.5 21.2z M3.2 19.2 3.2 20.5 20.8 20.5 20.8 19.2z" />
      <rect className={styles.backgroundBar} x="3.2" y="19.2" width="17.6" height="1.3" />
    </Icon>
  );
}

/** The LaTeX source: the LaTeX logo, set as TeX sets it (LM Roman outlines); small in a narrow column. */
export function LatexLogo({ small }: IconProps) {
  return (
    <svg
      className={small ? styles.logoSmall : styles.logo}
      viewBox="0 0 50.78 22"
      fill="currentColor"
      aria-hidden="true"
    >
      <path d="M11.64 10.84H11.14C10.92 12.88 10.64 15.38 7.12 15.38H5.48C4.54 15.38 4.5 15.24 4.5 14.58V3.92C4.5 3.24 4.5 2.96 6.4 2.96H7.06V2.34C6.34 2.4 4.52 2.4 3.7 2.4C2.92 2.4 1.36 2.4 0.66 2.34V2.96H1.14C2.68 2.96 2.72 3.18 2.72 3.9V14.44C2.72 15.16 2.68 15.38 1.14 15.38H0.66V16H11.08Z M16.05 11V10.54H15.79C14.88 10.54 14.68 10.43 14.51 9.94L11.27 0.56C11.2 0.37 11.17 0.26 10.93 0.26C10.69 0.26 10.64 0.35 10.57 0.56L7.46 9.53C7.19 10.29 6.59 10.52 5.78 10.54V11L7.31 10.96L9.04 11V10.54C8.29 10.54 7.91 10.16 7.91 9.77C7.91 9.72 7.93 9.57 7.94 9.54L8.63 7.58H12.34L13.13 9.88C13.14 9.94 13.18 10.03 13.18 10.09C13.18 10.54 12.34 10.54 11.93 10.54V11C12.47 10.96 13.52 10.96 14.09 10.96ZM12.17 7.12H8.79L10.48 2.24Z M27.25 6.96 26.87 2.46H14.65L14.27 6.96H14.77C15.05 3.74 15.35 3.08 18.37 3.08C18.73 3.08 19.25 3.08 19.45 3.12C19.87 3.2 19.87 3.42 19.87 3.88V14.42C19.87 15.1 19.87 15.38 17.77 15.38H16.97V16C17.79 15.94 19.83 15.94 20.75 15.94C21.67 15.94 23.73 15.94 24.55 16V15.38H23.75C21.65 15.38 21.65 15.1 21.65 14.42V3.88C21.65 3.48 21.65 3.2 22.01 3.12C22.23 3.08 22.77 3.08 23.15 3.08C26.17 3.08 26.47 3.74 26.75 6.96Z M37.7 15.15H37.2C36.7 18.23 36.24 19.69 32.8 19.69H30.14C29.2 19.69 29.16 19.55 29.16 18.89V13.55H30.96C32.9 13.55 33.12 14.19 33.12 15.89H33.62V10.59H33.12C33.12 12.31 32.9 12.93 30.96 12.93H29.16V8.13C29.16 7.47 29.2 7.33 30.14 7.33H32.72C35.78 7.33 36.32 8.43 36.64 11.21H37.14L36.58 6.71H25.32V7.33H25.8C27.34 7.33 27.38 7.55 27.38 8.27V18.75C27.38 19.47 27.34 19.69 25.8 19.69H25.32V20.31H36.86Z M50.3 16V15.38H49.92C48.88 15.38 48.46 15.28 48.04 14.66L43.82 8.28L46.56 4.26C47 3.62 47.68 2.98 49.46 2.96V2.34L47.24 2.4C46.44 2.4 45.48 2.4 44.68 2.34V2.96C45.48 2.98 45.92 3.42 45.92 3.88C45.92 4.08 45.88 4.12 45.74 4.34L43.46 7.72L40.88 3.86C40.84 3.8 40.74 3.64 40.74 3.56C40.74 3.32 41.18 2.98 42.04 2.96V2.34C41.34 2.4 39.88 2.4 39.12 2.4L36.52 2.34V2.96H36.9C38 2.96 38.38 3.1 38.76 3.66L42.44 9.22L39.16 14.06C38.88 14.46 38.28 15.38 36.26 15.38V16L38.48 15.94C39.22 15.94 40.32 15.94 41.04 16V15.38C40.12 15.36 39.78 14.82 39.78 14.46C39.78 14.28 39.84 14.2 39.98 13.98L42.82 9.78L45.98 14.56C46.02 14.64 46.08 14.72 46.08 14.78C46.08 15.02 45.64 15.36 44.78 15.38V16C45.48 15.94 46.94 15.94 47.7 15.94Z" />
    </svg>
  );
}
