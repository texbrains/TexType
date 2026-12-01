// The two documents the time budgets are measured on, written as package parts (document.ps1 pack zips them). Their
// formulas are LaTeX text: the run makes them Word equations or MathType objects with the add-in's own commands.
//   thesis    a thesis of about 290 pages: 8 chapters of 5 sections, Chinese body text, a table of contents, 80
//             figures with numbered captions and cross-references, 250 citation fields, 600 inline formulas and 31
//             display formulas in chapters 3 and 5 (an earlier add-in's thesis measurement document, rebuilt)
//   formulas  200 formulas in 10 chapters: in each, 14 inline in 7 paragraphs and 6 display ones
import { mkdirSync, writeFileSync, rmSync } from "node:fs";
import path from "node:path";
import { deflateSync, crc32 } from "node:zlib";
import { TYPES } from "./formulas.mjs";

const W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const xml = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

// a seeded generator, so every run measures the same document
function random(seed) {
  let s = seed >>> 0;
  return () => ((s = (s * 1664525 + 1013904223) >>> 0) / 2 ** 32);
}

// common Chinese characters, by code point (this kit's PowerShell scripts are ASCII; these files may be too)
const COMMON = "的一是在不了有和人这中大为上个国我以要他时来用们生到作地于出就分对成会可主发年动同工也能下过子说产种面而方后多定"
  + "行学法所民得经十三之进着等部度家电力里如水化高自二理起小物现实加量都两体制机当使点从业本去把性好应开它合还因由其些然";

const run = (text, props = "") => `<w:r>${props ? `<w:rPr>${props}</w:rPr>` : ""}<w:t xml:space="preserve">${xml(text)}</w:t></w:r>`;
const para = (body, props = "") => `<w:p>${props ? `<w:pPr>${props}</w:pPr>` : ""}${body}</w:p>`;
const field = (code, result, props = "") =>
  `<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> ${xml(code)} </w:instrText></w:r>`
  + `<w:r><w:fldChar w:fldCharType="separate"/></w:r>${run(result, props)}<w:r><w:fldChar w:fldCharType="end"/></w:r>`;
let bookmarkId = 0;
const bookmark = (name, body) => `<w:bookmarkStart w:id="${++bookmarkId}" w:name="${name}"/>${body}<w:bookmarkEnd w:id="${bookmarkId}"/>`;

const STYLES = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="${W}">
<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman" w:eastAsia="SimSun" w:cs="Times New Roman"/><w:sz w:val="24"/><w:szCs w:val="24"/><w:lang w:val="en-US" w:eastAsia="zh-CN"/></w:rPr></w:rPrDefault>
<w:pPrDefault><w:pPr><w:spacing w:line="360" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>
<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:pPr><w:ind w:firstLineChars="200" w:firstLine="480"/><w:jc w:val="both"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:pageBreakBefore/><w:spacing w:before="480" w:after="360"/><w:ind w:firstLine="0" w:firstLineChars="0"/><w:jc w:val="center"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:rFonts w:eastAsia="SimHei"/><w:b/><w:sz w:val="32"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="240" w:after="240"/><w:ind w:firstLine="0" w:firstLineChars="0"/><w:jc w:val="left"/><w:outlineLvl w:val="1"/></w:pPr><w:rPr><w:rFonts w:eastAsia="SimHei"/><w:b/><w:sz w:val="28"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Caption"><w:name w:val="caption"/><w:basedOn w:val="Normal"/><w:pPr><w:ind w:firstLine="0" w:firstLineChars="0"/><w:jc w:val="center"/></w:pPr><w:rPr><w:sz w:val="21"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="TOC1"><w:name w:val="toc 1"/><w:basedOn w:val="Normal"/><w:pPr><w:ind w:firstLine="0" w:firstLineChars="0"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="TOC2"><w:name w:val="toc 2"/><w:basedOn w:val="Normal"/><w:pPr><w:ind w:left="480" w:firstLine="0" w:firstLineChars="0"/></w:pPr></w:style>
<w:style w:type="character" w:styleId="Hyperlink"><w:name w:val="Hyperlink"/><w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr></w:style>
</w:styles>`;

// a small grey-striped picture, as every figure (one image part)
function png(width, height) {
  const rows = [];
  for (let y = 0; y < height; y++) {
    const row = Buffer.alloc(1 + width * 3);
    for (let x = 0; x < width; x++) row.fill(((x >> 4) + (y >> 4)) % 2 ? 0xd0 : 0x90, 1 + x * 3, 4 + x * 3);
    rows.push(row);
  }
  const chunk = (type, data) => {
    const head = Buffer.alloc(8);
    head.writeUInt32BE(data.length, 0);
    head.write(type, 4, "latin1");
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(Buffer.concat([head.subarray(4), data])) >>> 0, 0);
    return Buffer.concat([head, data, crc]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 2;
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(Buffer.concat(rows))), chunk("IEND", Buffer.alloc(0))]);
}

const picture = (n) => `<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="3600000" cy="2250000"/><wp:docPr id="${n}" name="Figure ${n}"/>`
  + `<a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">`
  + `<pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="${n}" name="figure${n}.png"/><pic:cNvPicPr/></pic:nvPicPr>`
  + `<pic:blipFill><a:blip r:embed="rIdImage"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>`
  + `<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="3600000" cy="2250000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>`
  + `</a:graphicData></a:graphic></wp:inline></w:drawing></w:r>`;

function thesis() {
  const next = random(7);
  const pick = (items) => items[Math.floor(next() * items.length)];
  const cjk = (n) => Array.from({ length: n }, () => pick(COMMON)).join("");
  const formula = () => pick(TYPES)[1];
  const body = [];
  const toc = [];
  let inline = 600, cites = 250, figures = 0, displays = 0;
  const chapters = 8, sections = 5, paragraphs = 24;
  const figureEvery = Math.floor((chapters * sections * paragraphs) / 80);
  let count = 0;
  for (let c = 1; c <= chapters; c++) {
    const title = `第${c}章 ${cjk(6)}`;
    toc.push([1, title, `_Toc${100 + c}`]);
    body.push(para(bookmark(`_Toc${100 + c}`, run(title)), '<w:pStyle w:val="Heading1"/>'));
    // chapters 3 and 5 hold the display formulas (13 and 18, as the measured thesis)
    const chapterDisplays = c === 3 ? 13 : c === 5 ? 18 : 0;
    let placed = 0;
    for (let s = 1; s <= sections; s++) {
      const name = `${c}.${s} ${cjk(8)}`;
      toc.push([2, name, `_Toc${1000 + c * 10 + s}`]);
      body.push(para(bookmark(`_Toc${1000 + c * 10 + s}`, run(name)), '<w:pStyle w:val="Heading2"/>'));
      for (let k = 0; k < paragraphs; k++) {
        count++;
        let text = "";
        const pieces = 2 + Math.floor(next() * 5);
        for (let i = 0; i < pieces; i++) {
          text += run(cjk(20 + Math.floor(next() * 60)));
          if (inline > 0 && next() < 0.55) { text += run(`$${formula()}$`); inline--; }
          if (cites > 0 && next() < 0.24) { const n = 251 - cites--; text += field(`ADDIN EN.CITE <EndNote><Cite><RecNum>${n}</RecNum></Cite></EndNote>`, `[${n}]`, '<w:vertAlign w:val="superscript"/>'); }
        }
        if (figures > 0 && next() < 0.3) text += run("如图") + field(`REF _Ref${figures} \\h`, `图 ${c}-${figures}`) + run("所示。");
        body.push(para(text + run("。")));
        const j = (s - 1) * paragraphs + k;
        if (chapterDisplays && placed < chapterDisplays && j % Math.floor((sections * paragraphs) / chapterDisplays) === 0) {
          body.push(para(run(`$$${formula()}$$`)));
          placed++;
          displays++;
        }
        if (count % figureEvery === 0 && figures < 80) {
          figures++;
          body.push(para(picture(figures), '<w:jc w:val="center"/><w:ind w:firstLine="0" w:firstLineChars="0"/>'));
          body.push(para(bookmark(`_Ref${figures}`, run("图 ") + field("STYLEREF 1 \\s", String(c)) + run("-") + field("SEQ 图 \\* ARABIC \\s 1", String(figures)))
            + run(` ${cjk(10)}`), '<w:pStyle w:val="Caption"/>'));
        }
      }
    }
    while (placed < chapterDisplays) { body.push(para(run(`$$${formula()}$$`))); placed++; displays++; }
  }
  // the table of contents: a TOC field whose result lists every heading with a link and its page
  const entries = toc.map(([level, title, mark], i) => para(
    `<w:hyperlink w:anchor="${mark}" w:history="1">${run(title)}<w:r><w:tab/></w:r>${field(`PAGEREF ${mark} \\h`, String(3 + i * 7))}</w:hyperlink>`,
    `<w:pStyle w:val="TOC${level}"/><w:tabs><w:tab w:val="right" w:leader="dot" w:pos="8296"/></w:tabs>`));
  entries[0] = entries[0].replace("<w:hyperlink", '<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \\o "1-2" \\h \\z \\u </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:hyperlink');
  entries[entries.length - 1] = entries[entries.length - 1].replace(/<\/w:p>$/, '<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>');
  const front = [para(run("目  录"), '<w:jc w:val="center"/>'), ...entries];
  return { body: [...front, ...body], image: true, summary: `${count} body paragraphs, ${600 - inline} inline and ${displays} display formulas, ${figures} figures, ${250 - cites} citations` };
}

function formulas() {
  const body = [];
  let n = 0;
  const formula = () => TYPES[n++ % TYPES.length][1];
  for (let c = 1; c <= 10; c++) {
    body.push(para(run(`Chapter ${c}`), '<w:pStyle w:val="Heading1"/>'));
    for (let k = 1; k <= 7; k++) {
      body.push(para(run(`Text ${c}.${k} with `) + run(`$${formula()}$`) + run(" and ") + run(`$${formula()}$`) + run(" inside.")));
      if (k <= 6) body.push(para(run(`$$${formula()}$$`)));
    }
  }
  return { body, image: false, summary: `${n} formulas` };
}

/** Writes the parts of document `kind` into `folder` (emptied first); returns what it holds. */
export function writeParts(kind, folder) {
  const { body, image, summary } = { thesis, formulas }[kind]();
  rmSync(folder, { recursive: true, force: true });
  for (const sub of ["_rels", "word/_rels", "word/media"]) mkdirSync(path.join(folder, sub), { recursive: true });
  const ns = `xmlns:w="${W}" xmlns:r="${R}" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math" `
    + `xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"`;
  const section = '<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1800" w:bottom="1440" w:left="1800" w:header="851" w:footer="992" w:gutter="0"/></w:sectPr>';
  writeFileSync(path.join(folder, "word/document.xml"),
    `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document ${ns}><w:body>${body.join("")}${section}</w:body></w:document>`);
  writeFileSync(path.join(folder, "word/styles.xml"), STYLES);
  writeFileSync(path.join(folder, "[Content_Types].xml"), '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
    + '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/>'
    + '<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>'
    + '<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>');
  writeFileSync(path.join(folder, "_rels/.rels"), '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
    + '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>');
  writeFileSync(path.join(folder, "word/_rels/document.xml.rels"), '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
    + '<Relationship Id="rIdStyles" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>'
    + (image ? '<Relationship Id="rIdImage" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/figure.png"/>' : "")
    + "</Relationships>");
  if (image) writeFileSync(path.join(folder, "word/media/figure.png"), png(320, 200));
  return summary;
}
