// Usage: node installer/pestrip.js <in.dll> <out.dll>  (tesseract.exe and libtesseract-5.dll come
// with ~97 MB of DWARF debug info; this cuts it off, the program itself is unchanged)
// Drop the trailing debug sections (long "/N" names: DWARF) and the COFF symbol table of a PE file.
const fs = require("fs");
const [src, dst] = process.argv.slice(2);
const b = fs.readFileSync(src);
const pe = b.readUInt32LE(0x3c);
const n = b.readUInt16LE(pe + 6);
const optSize = b.readUInt16LE(pe + 20);
const opt = pe + 24;
const secAlign = b.readUInt32LE(opt + 32);
const sec = opt + optSize;
let keep = n;
while (keep > 0 && b[sec + (keep - 1) * 40] === 0x2f /* '/' */) keep--;
if (keep === n) { fs.copyFileSync(src, dst); console.log("no debug", src); process.exit(0); }
let end = 0, vend = 0;
for (let i = 0; i < keep; i++) {
  const o = sec + i * 40;
  const vsz = b.readUInt32LE(o + 8), va = b.readUInt32LE(o + 12), rsz = b.readUInt32LE(o + 16), rp = b.readUInt32LE(o + 20);
  end = Math.max(end, rp + rsz); vend = Math.max(vend, va + Math.max(vsz, rsz));
}
// every data directory must stay inside what is kept
const ndir = b.readUInt32LE(opt + (b.readUInt16LE(opt) === 0x20b ? 108 : 92));
const dirs = opt + (b.readUInt16LE(opt) === 0x20b ? 112 : 96);
for (let i = 0; i < ndir; i++) { const va = b.readUInt32LE(dirs + i * 8), sz = b.readUInt32LE(dirs + i * 8 + 4); if (sz && va + sz > vend && i !== 4) throw new Error("directory " + i + " in a dropped section"); }
const out = Buffer.from(b.subarray(0, end));
out.writeUInt16LE(keep, pe + 6);
out.writeUInt32LE(0, pe + 12); // PointerToSymbolTable
out.writeUInt32LE(0, pe + 16); // NumberOfSymbols
out.writeUInt32LE(Math.ceil(vend / secAlign) * secAlign, opt + 56); // SizeOfImage
out.fill(0, sec + keep * 40, sec + n * 40);
fs.writeFileSync(dst, out);
console.log((b.length / 1e6).toFixed(1), "->", (out.length / 1e6).toFixed(1), "MB", src.split(/[\/]/).pop());
