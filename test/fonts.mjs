// The fonts that Windows ships as collections (.ttc) must load.  node test/fonts.mjs
import { readFileSync, existsSync } from 'node:fs';
import assert from 'node:assert/strict';
import { K, fromCollection } from '../app/js/core.js';
K.initSync({ module: readFileSync(new URL('../app/pkg/kradat_core_bg.wasm', import.meta.url)) });
for (const [f, ps] of [['angsana.ttc', 'AngsanaNew-Bold'], ['cordia.ttc', 'CordiaNew'], ['tahoma.ttf', 'Tahoma']]) {
  const p = 'C:/Windows/Fonts/' + f; if (!existsSync(p)) { console.log('skip', f); continue; }
  const raw = new Uint8Array(readFileSync(p)), one = fromCollection(raw, ps);
  assert.equal(new DataView(one.buffer, one.byteOffset).getUint32(0) !== 0x74746366, true);
  assert.equal(typeof K.font_add(ps, false, false, one), 'number'); console.log('ok', f, ps, one.length, 'of', raw.length);
}
