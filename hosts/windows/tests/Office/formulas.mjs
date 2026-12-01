// The formula types every level-2 run writes, one formula each (LaTeX as the editor takes it), and how a Word equation
// or a MathType object of it reads back where that is written another way: Word's own forms (\to for \rightarrow, \ge
// for \geq, an upright small letter as \mathrm), MathType's (its MathML import writes an aligned environment as a
// matrix, as MathType 7.9.1 does: testing/corpus/mathtype; capital Greek in its Text style reads back as \Gamma).
export const TYPES = [
  ["sum and equals", "a+b=c"],
  ["fraction", "\\frac{a+1}{b}"],
  ["roots", "\\sqrt{x}+\\sqrt[3]{y}"],
  ["scripts", "x_{i}^{2}"],
  ["big operator", "\\sum_{i=1}^{n}i^{2}"],
  ["integral", "\\int_{0}^{1}f(x)\\,dx"],
  ["limit and function names", "\\lim_{x\\to 0}\\frac{\\sin x}{x}"],
  ["stretched brackets", "\\left(\\frac{a}{b}\\right)"],
  ["matrix", "\\begin{pmatrix}a&b\\\\c&d\\end{pmatrix}"],
  ["cases", "f(x)=\\begin{cases}1&x>0\\\\0&x\\le 0\\end{cases}"],
  ["accents", "\\hat{a}+\\vec{v}+\\bar{x}"],
  ["over and under", "\\overline{AB}+\\underbrace{a+b}_{n}"],
  ["Greek letters and symbols", "\\alpha+\\beta\\geq\\Gamma\\infty\\partial\\nabla", {
    word: "\\alpha+\\beta\\ge\\Gamma\\infty\\partial\\nabla",
    mathtype: "\\alpha+\\beta\\ge\\Gamma\\infty\\partial\\nabla",
  }],
  ["text", "x=1\\text{ if }y"],
  ["aligned lines", "\\begin{aligned}a&=b\\\\c&=d\\end{aligned}", { mathtype: "\\begin{matrix}a & =b \\\\ c & =d\\end{matrix}" }],
  ["binomial", "\\binom{n}{k}", { mathtype: "(\\begin{matrix}n \\\\ k\\end{matrix})" }],
  ["fonts", "\\mathbb{R}+\\mathbf{F}"],
  ["arrows", "A\\rightarrow B\\Leftrightarrow C", { word: "A\\to B\\Leftrightarrow C", mathtype: "A\\to B\\Leftrightarrow C" }],
];
