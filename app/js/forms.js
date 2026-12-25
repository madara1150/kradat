// A dialog made from a list of fields, shared by the document and table editors.
import { K } from './core.js';
import { h, dialog, field, input, select, clamp } from './ui.js';

export const OK = [['ยกเลิก', null], ['ใช้', true, 'primary']];
export const hex = c => c ? c.slice(1).toUpperCase() : null;
export const num = v => { const x = parseFloat(K.thai_tool('arabicdigits', String(v)).replace(/,/g, '')); return Number.isFinite(x) ? x : null; };
export const swatch = c => h('i.sw', { style: `background:${c}` });

/** A dialog of fields. rows: [key, label, kind, value, options], ['', label, 'pair', [row, row]], or a node. Resolves to the values, or null. */
export async function form(title, rows, buttons = OK) {
  const get = {};
  const one = ([key, label, kind, val, o = {}]) => {
    let e;
    if (kind === 'sel') { e = select(o.opts, String(val)); get[key] = () => e.value; }
    else if (kind === 'area') { e = h('textarea.f', { value: val || '', rows: o.rows || 4, placeholder: o.hint || '' }); get[key] = () => e.value; }
    else if (kind === 'color') { e = h('input.f', { type: 'color', value: '#' + (val || '000000') }); get[key] = () => hex(e.value); }
    else if (kind === 'num') {
      const u = o.unit || 1, was = val == null ? '' : String(+(val / u).toFixed(2));
      e = input(was, { inputMode: 'decimal', placeholder: o.hint || '' });
      get[key] = () => { if (e.value === was) return val ?? null; const x = num(e.value); return x == null ? null : clamp(x * u, o.min ?? 0, o.max ?? 2000); };
    } else { e = input(val || '', { placeholder: o.hint || '', ...(o.list && { list: o.list }) }); get[key] = () => e.value; }
    e.setAttribute('aria-label', label || o.label || ''); e.autofocus = !!o.first; return e;
  };
  const body = rows.filter(Boolean).map(r => {
    if (!Array.isArray(r)) return r;
    if (r[2] === 'check') { const e = h('input', { type: 'checkbox', checked: !!r[3] }); get[r[0]] = () => e.checked; return h('label.ck', {}, e, r[1]); }
    if (r[2] === 'pair') return field(r[1], h('div.two', {}, r[3].map(one)));
    const e = one(r); return r[2] === 'area' && !r[1] ? e : field(r[1], e);
  });
  const v = await dialog(title, body, buttons);
  return v == null ? null : { $: v, ...Object.fromEntries(Object.entries(get).map(([k, f]) => [k, f()])) };
}
