// The matrix picker of the formula's right-click menu: the borders, then a rows × columns grid; a click on a cell
// inserts a matrix of that size with the chosen border (as a table grid in a word processor's menu).
import { useState } from "react";
import { Button } from "../controls/Button";
import { MathPreview } from "../components/MathPreview";
import type { Command } from "../types/command";
import styles from "./MatrixBuilder.module.css";

type MatrixDelimiter = "matrix" | "pmatrix" | "bmatrix" | "Bmatrix" | "vmatrix" | "Vmatrix";

/** The size grid: up to 5 rows by 5 columns (a larger matrix grows with Tab and the row/column commands). */
const MATRIX_GRID_SIZE = 5;
const matrixGridCells = Array.from({ length: MATRIX_GRID_SIZE * MATRIX_GRID_SIZE }, (_, index) => ({
  row: Math.floor(index / MATRIX_GRID_SIZE) + 1,
  column: (index % MATRIX_GRID_SIZE) + 1,
}));

const matrixDelimiterOptions: Array<{
  id: MatrixDelimiter;
  preview: string;
  labelZh: string;
  labelEn: string;
}> = [
  { id: "matrix", preview: "\\begin{matrix}a\\end{matrix}", labelZh: "无边界", labelEn: "Plain" },
  { id: "pmatrix", preview: "\\begin{pmatrix}a\\end{pmatrix}", labelZh: "圆括号", labelEn: "Parentheses" },
  { id: "bmatrix", preview: "\\begin{bmatrix}a\\end{bmatrix}", labelZh: "方括号", labelEn: "Brackets" },
  { id: "Bmatrix", preview: "\\begin{Bmatrix}a\\end{Bmatrix}", labelZh: "花括号", labelEn: "Braces" },
  { id: "vmatrix", preview: "\\begin{vmatrix}a\\end{vmatrix}", labelZh: "单竖线", labelEn: "Bars" },
  { id: "Vmatrix", preview: "\\begin{Vmatrix}a\\end{Vmatrix}", labelZh: "双竖线", labelEn: "Double bars" },
];

function createMatrixCommand(rows: number, columns: number, delimiter: MatrixDelimiter): Command {
  const body = Array.from({ length: rows }, () =>
    Array.from({ length: columns }, () => "\\placeholder{}").join(" & "),
  ).join(" \\\\ ");
  const option = matrixDelimiterOptions.find((candidate) => candidate.id === delimiter)!;
  return {
    exact: true,
    id: `custom-${delimiter}-${rows}x${columns}`,
    command: `\\begin{${delimiter}}`,
    category: "matrix",
    latex: `\\begin{${delimiter}}${body}\\end{${delimiter}}`,
    preview: option.preview,
    name: `${rows}×${columns} ${option.labelZh}矩阵`,
    nameEn: `${rows}×${columns} ${option.labelEn.toLowerCase()} matrix`,
    words: ["matrix", delimiter, "矩阵", "自定义矩阵", `${rows}x${columns}`],
    priority: 120,
  };
}

interface Props {
  isEn: boolean;
  onInsert: (command: Command) => void;
}

export function MatrixBuilder({ isEn, onInsert }: Props) {
  const [hover, setHover] = useState<{ rows: number; columns: number } | null>(null);
  const [delimiter, setDelimiter] = useState<MatrixDelimiter>("bmatrix");

  return (
    <section className={styles.builder} data-matrix-builder aria-label={isEn ? "Matrix" : "矩阵"}>
      <div className={styles.delimiters} role="group" aria-label={isEn ? "Matrix border" : "矩阵边界"}>
        {matrixDelimiterOptions.map((option) => (
          <Button
            key={option.id}
            kind="icon"
            chosen={delimiter === option.id && "solid"}
            aria-pressed={delimiter === option.id}
            onClick={() => setDelimiter(option.id)}
            title={isEn ? option.labelEn : option.labelZh}
            aria-label={isEn ? option.labelEn : option.labelZh}
          >
            <MathPreview latex={option.preview} fit maximumFitScale={1.15} fitInsetRatio={0.72} />
          </Button>
        ))}
      </div>
      <div
        className={styles.grid}
        role="grid"
        aria-label={isEn ? "Matrix rows and columns" : "矩阵行数和列数"}
        aria-rowcount={MATRIX_GRID_SIZE}
        aria-colcount={MATRIX_GRID_SIZE}
        onPointerLeave={() => setHover(null)}
      >
        {matrixGridCells.map(({ row, column }) => (
          <button
            key={`${row}-${column}`}
            type="button"
            role="gridcell"
            className={styles.cell}
            data-previewed={(hover && row <= hover.rows && column <= hover.columns) || undefined}
            aria-label={isEn ? `${row} × ${column}` : `${row} 行 ${column} 列`}
            data-matrix-rows={row}
            data-matrix-columns={column}
            onPointerEnter={() => setHover({ rows: row, columns: column })}
            onFocus={() => setHover({ rows: row, columns: column })}
            onClick={() => onInsert(createMatrixCommand(row, column, delimiter))}
          />
        ))}
      </div>
      <span className={styles.size} aria-live="polite">
        {hover ? `${hover.rows} × ${hover.columns}` : ""}
      </span>
    </section>
  );
}

