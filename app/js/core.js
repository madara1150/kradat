// Loads the Rust core and its fonts, and draws what it lays out.
import init, * as K from '../pkg/kradat_core.js';
export { K };

const L = (family, base, r, b, i, z) => [[r, 0, 0], [b, 1, 0], [i, 0, 1], [z, 1, 1]].filter(x => x[0] != null).map(([f, bold, it]) => ({ family, file: `fonts/${base}${f}.ttf`, bold: !!bold, italic: !!it }));
const BUNDLED = [
  ...L('Laksaman', 'Laksaman', '', '-Bold', '-Italic', '-BoldItalic'), ...L('Norasi', 'Norasi', '', '-Bold', '-Italic', '-BoldItalic'),
  ...L('Loma', 'Loma', '', '-Bold', '-Oblique', '-BoldOblique'), ...L('Garuda', 'Garuda', '', '-Bold', '-Oblique', '-BoldOblique'),
  ...L('Noto Sans Thai', 'NotoSansThai', '-Regular', '-Bold'),
  ...['Sans', 'Serif', 'Mono'].flatMap(n => L('Liberation ' + n, 'Liberation' + n, '-Regular', '-Bold', '-Italic', '-BoldItalic')),
  ...L('Carlito', 'Carlito', '-Regular', '-Bold', '-Italic', '-BoldItalic'),
];
const loaded = new Set();
const css = [];

async function addFont(family, bold, italic, bytes) {
  const i = K.font_add(family, bold, italic, bytes);
  const f = new FontFace('kf' + i, bytes);
  document.fonts.add(f);
  await f.load();
  css[i] = `kf${i}, kf${8 + bold + 2 * italic}, kf${16 + bold}, sans-serif`; // the Thai fallback has the same weight
  loaded.add(family.toLowerCase());
  return i;
}

export async function start() {
  const files = BUNDLED.map(f => fetch(f.file).then(r => { if (!r.ok) throw Error('โหลดฟอนต์ไม่สำเร็จ: ' + f.file); return r.arrayBuffer(); }));
  await init();
  // In order, so font numbers are the same every time.
  for (const [i, f] of BUNDLED.entries()) await addFont(f.family, f.bold, f.italic, new Uint8Array(await files[i]));
}

/** CSS font for a font number, with a Thai fallback behind it. */
export const fontCss = (i, px) => `${px}px ${css[i]}`;
export const fontFor = (family, px, b, i) => fontCss(K.font_resolve(family, !!b, !!i), px);

// ---- fonts installed on this computer ----

let local = null; // family -> FontData[]
export const localFamilies = () => local ? [...local.keys()].sort((a, b) => a.localeCompare(b, 'th')) : [];
export const isReal = family => loaded.has(family.toLowerCase());
export const canLocal = () => 'queryLocalFonts' in window;

/** ask=false only uses a permission that was given before. */
export async function openLocalFonts(ask) {
  if (local) return true;
  if (!canLocal()) return false;
  if (!ask && !window.queryLocalFonts.free) {
    const p = await navigator.permissions.query({ name: 'local-fonts' }).catch(() => null);
    if (p?.state !== 'granted') return false;
  }
  const list = await window.queryLocalFonts().catch(() => []);
  if (!list.length) return false;
  local = new Map();
  for (const f of list) { if (!local.has(f.family)) local.set(f.family, []); local.get(f.family).push(f); }
  return true;
}

/** A .ttc holds several fonts; rebuild the one asked for as a plain font file. */
export function fromCollection(u8, psName) {
  const v = new DataView(u8.buffer, u8.byteOffset, u8.byteLength);
  if (v.getUint32(0) !== 0x74746366) return u8;
  const n = v.getUint32(8);
  const tables = o => Array.from({ length: v.getUint16(o + 4) }, (_, i) => { const p = o + 12 + i * 16; return { tag: v.getUint32(p), sum: v.getUint32(p + 4), off: v.getUint32(p + 8), len: v.getUint32(p + 12) }; });
  const name = ts => {
    const t = ts.find(t => t.tag === 0x6e616d65); if (!t) return '';
    const cnt = v.getUint16(t.off + 2), str = t.off + v.getUint16(t.off + 4);
    for (let i = 0; i < cnt; i++) {
      const p = t.off + 6 + i * 12;
      if (v.getUint16(p + 6) !== 6) continue;
      const wide = v.getUint16(p) !== 1, len = v.getUint16(p + 8), o = str + v.getUint16(p + 10);
      let s = '';
      for (let k = wide ? 1 : 0; k < len; k += wide ? 2 : 1) s += String.fromCharCode(v.getUint8(o + k));
      return s;
    }
    return '';
  };
  const all = Array.from({ length: n }, (_, i) => v.getUint32(12 + i * 4));
  const at = all.find(o => name(tables(o)) === psName) ?? all[0];
  const ts = tables(at);
  const head = 12 + ts.length * 16;
  let size = head; for (const t of ts) size += (t.len + 3) & ~3;
  const out = new Uint8Array(size), w = new DataView(out.buffer);
  out.set(u8.subarray(at, at + 12));
  let o = head;
  ts.forEach((t, i) => {
    const p = 12 + i * 16;
    w.setUint32(p, t.tag); w.setUint32(p + 4, t.sum); w.setUint32(p + 8, o); w.setUint32(p + 12, t.len);
    out.set(u8.subarray(t.off, t.off + t.len), o);
    o += (t.len + 3) & ~3;
  });
  return out;
}

/** Load a family from this computer into the core. Returns true when something new was loaded. */
export async function useLocal(family) {
  if (isReal(family) || !local) return false;
  const key = [...local.keys()].find(k => k.toLowerCase() === family.toLowerCase());
  if (!key) return false;
  const want = { regular: [0, 0], normal: [0, 0], bold: [1, 0], italic: [0, 1], oblique: [0, 1], 'bold italic': [1, 1], 'bold oblique': [1, 1] };
  let any = false;
  for (const f of local.get(key)) {
    const w = want[f.style.toLowerCase()];
    if (!w) continue;
    try {
      const raw = new Uint8Array(await (await f.blob()).arrayBuffer());
      await addFont(key, !!w[0], !!w[1], fromCollection(raw, f.postscriptName));
      any = true;
    } catch (e) { console.warn('ใช้ฟอนต์ไม่ได้', f.fullName, e); }
  }
  return any;
}

// ---- drawing ----

/** Draw items at `k` pixels per point. obj(id) gives {image} or {label}. */
export function draw(ctx, items, k, obj) {
  let font = '';
  for (const it of items) {
    if (it[0] === 't') {
      const f = fontCss(it[4], it[5] * k);
      if (f !== font) ctx.font = font = f;
      ctx.fillStyle = '#' + it[6];
      ctx.fillText(it[3], it[1] * k, it[2] * k);
    } else if (it[0] === 'r') {
      ctx.fillStyle = '#' + it[5];
      ctx.fillRect(it[1] * k, it[2] * k, it[3] * k, it[4] * k);
    } else if (it[0] === 'l') {
      ctx.strokeStyle = '#' + it[6];
      ctx.lineWidth = Math.max(it[5] * k, 0.75);
      ctx.beginPath(); ctx.moveTo(it[1] * k, it[2] * k); ctx.lineTo(it[3] * k, it[4] * k); ctx.stroke();
    } else if (it[0] === 'p') {
      const p = new Path2D(it[1]);
      ctx.save(); ctx.scale(k, k);
      if (it[2]) { ctx.fillStyle = '#' + it[2]; ctx.fill(p); }
      if (it[3]) {
        const w = Math.max(it[4], .75 / k);
        ctx.strokeStyle = '#' + it[3]; ctx.lineWidth = w; ctx.lineJoin = 'round';
        ctx.setLineDash([[], [w, w * 2], [w * 4, w * 3], [w * 4, w * 2, w, w * 2]][it[5]] || []);
        ctx.stroke(p);
      }
      ctx.restore();
    } else if (it[0] === 'g') {
      ctx.save(); ctx.translate(it[1] * k, it[2] * k); ctx.rotate(it[3] * Math.PI / 180);
      draw(ctx, it[4], k, obj);
      ctx.restore(); font = '';
    } else if (it[0] === 'o') {
      const o = obj?.(it[5]);
      const [x, y, w, h] = [it[1] * k, it[2] * k, it[3] * k, it[4] * k];
      if (o?.image) ctx.drawImage(o.image, x, y, w, h);
      else {
        ctx.fillStyle = '#eef0f4'; ctx.fillRect(x, y, w, h);
        ctx.strokeStyle = '#b9bfcc'; ctx.lineWidth = 1; ctx.strokeRect(x + .5, y + .5, w - 1, h - 1);
        ctx.fillStyle = '#4a5060'; ctx.font = font = fontCss(8, 9 * k); ctx.save(); ctx.beginPath(); ctx.rect(x, y, w, h); ctx.clip();
        ctx.fillText(o?.label || '', x + 4 * k, y + Math.min(h / 2 + 3 * k, h - 2 * k)); ctx.restore(); font = '';
      }
    }
  }
}

export const J = s => JSON.parse(s);
export const errText = e => (e?.message || String(e)).replace(/^Error: /, '');
