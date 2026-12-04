// Why a formula cannot be inserted, worded for the user: the formula engine's (English) messages, which the app
// passes on as text, in the user's language.
const KNOWN: { pattern: RegExp; zh: (m: RegExpMatchArray) => string; en: (m: RegExpMatchArray) => string }[] = [
  {
    pattern: /^Unsupported LaTeX: (.+)$/,
    zh: (m) => `无法识别 LaTeX 命令 ${m[1]}。`,
    en: (m) => `The LaTeX command ${m[1]} is not known.`,
  },
];

export function insertFailure(message: string, isEn: boolean): string {
  for (const known of KNOWN) {
    const match = message.match(known.pattern);
    if (match) return isEn ? known.en(match) : known.zh(match);
  }
  return message;
}
