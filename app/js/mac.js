// What is different on a Mac: names of keys, right click, and, inside the Mac program (mac/), the things Edge has and WebKit has not.
const port = window.webkit?.messageHandlers?.kradat;
export const MAC = /^Mac/.test(navigator.platform), APP = !!port;
const ask = (what, o = {}) => port.postMessage({ what, ...o });

/** The key that goes with letters and clicks: ⌘ on a Mac, Ctrl elsewhere. */
export const cmd = e => MAC ? e.metaKey : e.ctrlKey;
/** ⌘H, ⌘M, ⌘Q, ⌘W, and ⌃⌘ with any key belong to the system. */
export const taken = e => MAC && e.metaKey && (e.ctrlKey || !e.shiftKey && !e.altKey && ['KeyH', 'KeyM', 'KeyQ', 'KeyW'].includes(e.code));
const OWN = { H: '⌃', Space: '⌃' }, SIGN = { Enter: '↩', Delete: '⌫', Tab: '⇥' };
/** Key names inside any text, as this computer writes them: Ctrl+Shift+S or ⇧⌘S. */
export const keys = s => !MAC || !s ? s : s.replace(/((?:(?:Ctrl|Alt|Shift)\+)+)([^\s)]+)|\bDelete\b/g, (all, mods, k) => !mods ? SIGN.Delete
  : (mods.includes('Alt') ? '⌥' : '') + (mods.includes('Shift') ? '⇧' : '') + (mods.includes('Ctrl') ? OWN[k] || '⌘' : '') + (SIGN[k] || k)).replace(/Ctrl(?= )/g, '⌘');

if (MAC) {
  document.documentElement.dataset.mac = APP ? 'app' : '';
  // Control and a click is a right click.
  addEventListener('pointerdown', e => { if (e.ctrlKey && !e.button) Object.defineProperties(e, { button: { value: 2 }, ctrlKey: { value: false } }); }, true);
}

// ---- inside the Mac program ----
const TYPE = { png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp', bmp: 'image/bmp', heic: 'image/heic', tif: 'image/tiff', tiff: 'image/tiff', pdf: 'application/pdf' };
const at = path => '/native/file?path=' + encodeURIComponent(path);
const get = async u => { const r = await fetch(u, { cache: 'no-store' }); if (!r.ok) throw Object.assign(Error(await r.text()), { name: r.status === 404 ? 'NotFoundError' : 'Error' }); return r.arrayBuffer(); };
const send = async (u, bytes) => { const b = new Uint8Array(bytes), r = await fetch(u, { method: 'POST', body: b, headers: { 'X-Size': String(b.length) } }); if (!r.ok) throw Error(await r.text()); };

/** A file the user has chosen, with the part of FileSystemFileHandle this program uses. */
class MacFile {
  constructor(path, name) { this.path = path; this.name = name; this.kind = 'file'; }
  async isSameEntry(o) { return o?.path === this.path; }
  async queryPermission() { return 'granted'; }
  async requestPermission() { return 'granted'; }
  async getFile() {
    const s = await ask('stat', { path: this.path }); if (!s) throw Object.assign(Error('ไม่พบไฟล์นี้แล้ว'), { name: 'NotFoundError' });
    return { name: this.name, size: s.size, lastModified: s.time, type: '', arrayBuffer: () => get(at(this.path)) };
  }
  async createWritable() { let b; return { write: async x => { b = x; }, close: () => send(at(this.path), b), abort: async () => {} }; }
}
/** The list of recent files keeps only the values of a MacFile. */
export const revive = f => APP && f?.path ? new MacFile(f.path, f.name) : f;
const none = () => { throw new DOMException('', 'AbortError'); };
const exts = types => (types || []).flatMap(t => Object.values(t.accept).flat()).map(e => e.slice(1));

export const native = APP ? {
  async pick(accept, multiple) {
    const list = accept === 'image/*' ? ['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'heic', 'tif', 'tiff'] : accept.split(',').map(a => a.startsWith('image/') ? a.slice(6) : a.slice(1));
    const v = await Promise.all((await ask('open', { multiple: !!multiple, ext: list, once: true }) || []).map(async f => new File([await get(at(f.path))], f.name, { type: TYPE[f.name.split('.').pop().toLowerCase()] || '' })));
    return multiple ? v : v[0] || null;
  },
  print: (bytes, name) => send('/native/print?name=' + encodeURIComponent(name), bytes),
  drag: () => ask('drag'),
  state: (dirty, theme, color) => ask('state', { dirty, theme, color }),
  ready: () => ask('ready'),
} : null;

if (APP) {
  // The menu of the system belongs to boxes to type in; elsewhere it would be the one of a web browser.
  addEventListener('contextmenu', e => { if (!e.target.closest('input,textarea')) e.preventDefault(); });
  window.showOpenFilePicker = async o => { const v = await ask('open', { multiple: !!o?.multiple, ext: exts(o?.types) }); return v?.length ? v.map(revive) : none(); };
  window.showSaveFilePicker = async o => { const f = await ask('save', { name: o.suggestedName, ext: exts(o.types)[0] }); return f ? revive(f) : none(); };
  // Fonts of the Mac may be read without asking.
  window.queryLocalFonts = async () => (await ask('fonts')).map(f => ({ ...f, blob: async () => new Blob([await get('/native/font?name=' + encodeURIComponent(f.postscriptName))]) }));
  window.queryLocalFonts.free = true;
  // WebKit asks with a small button at every paste from a menu; this program is the user's own.
  const part = (i, t) => i.types.includes(t) ? i.getType(t).then(b => b.text()) : '';
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: {
    readText: async () => (await ask('paste')).text || '',
    writeText: text => ask('copy', { text }),
    read: async () => {
      const c = await ask('paste'), m = {};
      if (c.text) m['text/plain'] = new Blob([c.text], { type: 'text/plain' }); if (c.html) m['text/html'] = new Blob([c.html], { type: 'text/html' });
      if (c.png) m['image/png'] = new Blob([Uint8Array.from(atob(c.png), x => x.charCodeAt(0))], { type: 'image/png' });
      return [{ types: Object.keys(m), getType: async t => m[t] }];
    },
    write: async ([i]) => ask('copy', { text: await part(i, 'text/plain'), html: await part(i, 'text/html') }),
  } });
}

/** Commands of the menu bar, files from Finder, and leaving the program. */
export function macApp(app, more) {
  const dialogOpen = () => !!document.querySelector('dialog');
  // Undo and Select All go the same way as the keys, so every editor and every small box answers in its own way.
  const press = (code, key, shiftKey, or) => { const t = document.activeElement || document.body; if (t.dispatchEvent(new KeyboardEvent('keydown', { code, key, shiftKey, metaKey: true, bubbles: true, cancelable: true }))) document.execCommand(or); };
  const free = {
    undo: () => press('KeyZ', 'z', false, 'undo'), redo: () => press('KeyZ', 'z', true, 'redo'), all: () => press('KeyA', 'a', false, 'selectAll'),
  }, cur = f => app.cur && f(app.cur), f = {
    doc: () => app.create('doc'), sheet: () => app.create('sheet'), open: () => app.open(), home: () => app.show(null),
    save: () => cur(e => app.save(e)), saveas: () => cur(e => app.save(e, true)), print: () => cur(e => app.print(e)),
    close: () => app.cur ? app.close(app.cur) : ask('close'), in: () => cur(e => e.setZoom(e.zoom * 1.15)), out: () => cur(e => e.setZoom(e.zoom / 1.15)), full: () => cur(e => e.setZoom(1)), ...more,
  };
  app.command = n => { if (free[n]) free[n](); else if (!dialogOpen()) f[n]?.(); };
  app.openPaths = async v => { for (const x of v) await app.openHandle(revive(x)); };
  /** Asks about every unsaved file; true when the program may end. */
  app.leave = async () => {
    if (dialogOpen()) return false;
    for (const e of app.eds.filter(e => e.dirty)) { await app.close(e); if (app.eds.includes(e)) return false; }
    return true;
  };
  document.getElementById('bar').addEventListener('pointerdown', e => { if (!e.button && !e.target.closest('button,.tab')) native.drag(); });
  native.ready();
}
