export const RARE_INTEGRAL_SYMBOLS = {
  intclockwise: "∱",
  varointclockwise: "∲",
  ointctrclockwise: "∳",
  sumint: "⨋",
  iiiint: "⨌",
  intbar: "⨍",
  intBar: "⨎",
  fint: "⨏",
  cirfnint: "⨐",
  awint: "⨑",
  intctrclockwise: "⨑",
  rppolint: "⨒",
  scpolint: "⨓",
  npolint: "⨔",
  pointint: "⨕",
  quatint: "⨖",
  intlarhk: "⨗",
  intx: "⨘",
  intcap: "⨙",
  intcup: "⨚",
  upint: "⨛",
  lowint: "⨜",
} as const;

export const ESINT_INTEGRAL_REPLACEMENTS = {
  // Commands supplied by the esint package but absent from MathLive's native
  // command table; the editor draws them with the official esint10 paths.
  idotsint: "\\int\\!\\cdots\\!\\int",
  dotsint: "\\int\\!\\cdots\\!\\int",
  sqint: "⨖",
  sqiint: "⨖⨖",
  ointclockwise: "∱",
  varointctrclockwise: "∳",
  varoiint: "∯",
  landupint: "⨛",
  landdownint: "⨜",
  // Existing spellings whose editor glyph must also follow esint10.
  iiiint: "⨌",
  intclockwise: "∱",
  ointctrclockwise: "∳",
  varointclockwise: "∲",
  fint: "⨏",
} as const;

export const EXTENDED_INTEGRAL_SYMBOLS = {
  oiint: "∯",
  oiiint: "∰",
  ...RARE_INTEGRAL_SYMBOLS,
  ...ESINT_INTEGRAL_REPLACEMENTS,
} as const;

export const EXTENDED_INTEGRAL_COMMANDS = Object.freeze(
  Object.keys(EXTENDED_INTEGRAL_SYMBOLS),
);

export const EXTENDED_INTEGRAL_COMMAND_PATTERN_SOURCE = [
  ...EXTENDED_INTEGRAL_COMMANDS,
]
  .sort((left, right) => right.length - left.length)
  .join("|");

const CANONICAL_COMMAND_BY_CHARACTER = new Map<string, string>([
  ["∯", "oiint"],
  ["∰", "oiiint"],
  ["∱", "intclockwise"],
  ["∲", "varointclockwise"],
  ["∳", "ointctrclockwise"],
  ["⨋", "sumint"],
  ["⨌", "iiiint"],
  ["⨍", "intbar"],
  ["⨎", "intBar"],
  ["⨏", "fint"],
  ["⨐", "cirfnint"],
  // Keep the long-standing TexType spelling as the serialization form;
  // MathLive also accepts the esint alias \\awint.
  ["⨑", "intctrclockwise"],
  ["⨒", "rppolint"],
  ["⨓", "scpolint"],
  ["⨔", "npolint"],
  ["⨕", "pointint"],
  ["⨖", "quatint"],
  ["⨗", "intlarhk"],
  ["⨘", "intx"],
  ["⨙", "intcap"],
  ["⨚", "intcup"],
  ["⨛", "upint"],
  ["⨜", "lowint"],
]);

const EXTENDED_INTEGRAL_CHARACTER_PATTERN = /[∯∰∱∲∳⨋-⨜]/gu;

/**
 * MathLive and old OLE objects can serialize an integral as its Unicode glyph.
 * Convert it back to one canonical LaTeX command before it reaches the editor,
 * metadata store, or the app. A trailing command terminator prevents the
 * restored control word from consuming a following Latin variable.
 */
export function normalizeExtendedIntegralLatexCommands(source: string) {
  return source.replace(EXTENDED_INTEGRAL_CHARACTER_PATTERN, (character) => {
    const command = CANONICAL_COMMAND_BY_CHARACTER.get(character);
    return command ? `\\${command} ` : character;
  });
}
