// Shared pieces: icons, buttons, menus, dialogs, messages.
import { cmd, keys } from './mac.js';
const P = {
  chart: 'M3.500 3.500v13h13M7 13.500V9.500M10.500 13.500V6M14 13.500v-5.500', cbar: 'M3.500 3.500v13h13M6 6.500h6M6 10h8.500M6 13.500h4', cline: 'M3.500 3.500v13h13M6 12.500l3-4 2.500 2.500 4-5.500', cpie: 'M10 3.500a6.500 6.500 0 1 0 6.500 6.500H10zM12.500 3.500a4.500 4.500 0 0 1 4 4h-4z', cother: 'M3.500 3.500v13h13M7 12.500h.01M9 8.500h.01M12 10.500h.01M13.500 6h.01M15 9h.01',
  filter: 'M3.500 4.500h13l-5 6v5.500l-3-1.700v-3.800z', cond: 'M3.500 4.500h13v11h-13zM3.500 8.200h13M3.500 11.800h13M6 6.300h5M6 10h8M6 13.700h3', dollar: 'M13.300 6.700C12.800 5.500 11.600 5 10 5 8 5 6.700 5.900 6.700 7.400c0 3.400 6.800 1.700 6.800 5.200C13.500 14.200 12 15 10 15c-1.800 0-3.100-.7-3.500-2.100M10 3.300v13.400', percent: 'M15 5L5 15M6.500 8a1.700 1.700 0 1 0 0-3.400 1.700 1.700 0 0 0 0 3.400zM13.500 15.400a1.700 1.700 0 1 0 0-3.400 1.700 1.700 0 0 0 0 3.400z', comma3: 'M3 13.500h.01M5.500 7.500v5M8.500 7.500h3v5h-3zM14 7.500h3v5h-3zM12.800 13l-.7 2',
  dec1: 'M3 13h.01M5.500 6.500h3.500V13H5.500zM11.500 9.700h6M14.500 6.700v6', dec0: 'M3 13h.01M5.500 6.500h3.500V13H5.500zM11.500 9.700h6', shield: 'M10 3l6 2.200v4.300c0 3.800-2.500 6.200-6 7.500-3.500-1.300-6-3.700-6-7.500V5.200z', lock: 'M5 9h10v7.500H5zM7 9V6.500a3 3 0 0 1 6 0V9', unlock: 'M5 9h10v7.500H5zM7 9V6.500a3 3 0 0 1 5.800-1', group: 'M7.500 4.500h9v11h-9M7.500 8.200h9M7.500 11.800h9M5 5.500H3v9h2', target: 'M10 3.500a6.500 6.500 0 1 0 0 13 6.500 6.500 0 0 0 0-13zM10 7a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM10 10h.01',
  dedup: 'M3.500 4.500h13M3.500 8.200h13M3.500 11.900h5M3.500 15.500h5M12 12l4 4M16 12l-4 4', textcol: 'M3.500 4.500h13v11h-13zM10 4.500v2M10 8.500v3M10 13.500v2M5.500 10h2M12.500 10h2', valid: 'M3.500 4.500h13v11h-13zM6.500 10l2.300 2.300 4.700-4.800', series: 'M4 5h.01M4 10h.01M4 15h.01M7.500 5h3M7.500 10h5.500M7.500 15h8.500', pivot: 'M3.500 3.500h13v13h-13zM3.500 7.500h13M7.500 3.500v13M10.500 13.500l3-3M13.500 12.500v-2h-2', tag: 'M3.500 3.500H10l6.500 6.500-6.500 6.500L3.500 10zM7 7h.01', tracein: 'M3.500 5h4v4h-4zM12.500 11h4v4h-4zM7.500 8l4.500 4M9.500 12.500H12.300V9.700', traceout: 'M3.500 5h4v4h-4zM12.500 11h4v4h-4zM7.800 9.300l4.700 3.700M8 12V9.200h2.800', alert: 'M10 3.500l7 12.500H3zM10 8v3.500M10 13.700h.01', topal: 'M3.500 3.500h13M10 6.500v8M7.500 9L10 6.500 12.500 9', midal: 'M3.500 10h3M13.500 10h3M10 3v4M8.500 5.500L10 7l1.500-1.500M10 17v-4M8.500 14.500L10 13l1.500 1.500', botal: 'M3.500 16.500h13M10 5.500v8M7.500 11l2.500 2.500 2.500-2.500', angle: 'M3.500 16.500h13M3.500 16.500L13 5M9 5.500l4-.5v4', expand: 'M3.500 4.500h13v11h-13zM10 7v6M7 10h6', shrink: 'M3.500 4.500h13v11h-13zM7 10h6', hide: 'M3.500 10S6 5.500 10 5.500 16.500 10 16.500 10 14 14.500 10 14.500 3.500 10 3.500 10zM4 16L16 4', clock: 'M10 3.500a6.500 6.500 0 1 0 0 13 6.500 6.500 0 0 0 0-13zM10 6.500V10l2.500 1.500', area: 'M3.500 3.500h4M3.500 3.500v4M16.500 3.500h-4M16.500 3.500v4M3.500 16.500h4M3.500 16.500v-4M16.500 16.500h-4M16.500 16.500v-4M7 7h6v6H7z', swap: 'M4 7h11M12.500 4.500L15 7l-2.500 2.500M16 13H5M7.500 10.500L5 13l2.500 2.500',
  cover: 'M5 3h10v14H5zM5 9h10M7.500 5.500h5M8 13h4', blank: 'M5.500 3h6l3.500 3.500V17h-9.500zM11.500 3v3.500H15M10.200 9.500v4.500M8 11.800h4.500', shapes: 'M3.500 3.500h7v7h-7zM13 8.200a4.400 4.400 0 1 1-4.500 4.800', textbox: 'M3.500 4.500h13v11h-13zM7 8.500V7.500h6v1M10 7.500v5M8.800 12.500h2.400', wordart: 'M3.500 14.500L8 4l4.500 10.500M5 11h6M14 6.500c1.500-1 2.500-1 3 .5s-3 3-3 5.500 2.500 2 3.500.5',
  bookmark: 'M6 3.500h8v13l-4-3.500-4 3.500z', comment: 'M3.500 4.500h13v9H10l-3.500 3v-3h-3z', dropcap: 'M3 11L6 4l3 7M4 9h4M11.500 5h5.500M11.500 8h5.500M3 13.500h14M3 16.500h14', equation: 'M3 10.500l1.500-.5 2.500 5.500L10 4.500h7M11.500 8l4.500 6M16 8l-4.500 6', rule: 'M3 10h14M6 5.500h8M6 14.500h8',
  look: 'M3.500 15.500L7 5l3.500 10.500M4.700 12h4.600M13 6.500h4M13 10h4M13 13.500h4', palette: 'M10 3.500a6.500 6.500 0 1 0 0 13c1.300 0 1.500-1 1-1.800-.6-1 0-2.200 1.200-2.200h1.800a2.500 2.500 0 0 0 2.500-2.500c0-3.600-2.900-6.500-6.500-6.500zM6.500 9.500h.01M9 6.800h.01M12.500 7.300h.01', space: 'M8 5h9M8 8h9M8 13h9M8 16h9M4 4v12M2.500 5.500L4 4l1.500 1.500M2.500 14.500L4 16l1.500-1.500', mark: 'M5 3h10v14H5zM7 13.500l6-7M7.500 10l3-3.500M9.500 14l3.500-4', pageborder: 'M4 3h12v14H4zM6.300 5.300h7.400v9.400H6.300z',
  columns: 'M3.500 4.500h5.500M3.500 8h5.500M3.500 11.500h5.500M3.500 15h5.500M11.500 4.500H17M11.500 8H17M11.500 11.500H17M11.500 15H17', nums: 'M3.500 4.500h.01M3.500 8h.01M3.500 11.500h.01M3.500 15h.01M7 4.500h9.500M7 8h9.500M7 11.500h9.500M7 15h6', note: 'M4 4.500h9M4 8h9M3.500 11.500h13M4 15.500h9M16 3.500V8M14.800 4.300L16 3.500', endnote: 'M4 4h12M4 7h12M4 10h6M12 13.500h4M12 16.500h4M9.500 12.500v4', caption: 'M4 3.500h12v8.500H4zM6 10l3-3 2 2 2-1.500L15 10M5.500 16h9', xref: 'M3.500 5h8M3.500 8.500h5M12 9.500l3-3 2 2M15 6.500V13a3 3 0 0 1-3 3H4M6 14l-2 2 2 2',
  people: 'M7.500 9.500a2.700 2.700 0 1 0 0-5.400 2.700 2.700 0 0 0 0 5.400zM2.800 16c0-2.700 2-4.500 4.700-4.500s4.700 1.800 4.700 4.500M13 4.500a2.500 2.500 0 0 1 0 4.700M14 11.700c2 .3 3.300 2 3.300 4.300', field: 'M4.500 6.500L2.500 10l2 3.500M15.500 6.500l2 3.500-2 3.500M7 10h6', eye: 'M2.500 10S5 5 10 5s7.500 5 7.500 5-2.500 5-7.500 5-7.500-5-7.500-5zM10 12a2 2 0 1 0 0-4 2 2 0 0 0 0 4z', mail: 'M3 5h14v10H3zM3 5.500l7 5.500 7-5.500', track: 'M4 4.500h7M4 8h5M4 11.500h3M9 15.500l.7-2.700 5.600-5.600 2 2-5.600 5.600z',
  yes: 'M4 4h12v12H4zM6.800 10.200l2.300 2.300 4.300-5', no: 'M4 4h12v12H4zM7.200 7.200l5.600 5.600M12.800 7.200l-5.600 5.600', prev: 'M12 4.500L6.500 10l5.500 5.500', next: 'M8 4.500l5.500 5.500L8 15.500', compare: 'M3.500 3.500h6v10h-6zM10.500 6.500h6v10h-6z', count: 'M4 5h12M4 9h8M4 13h5M12.500 12v4.500M15.500 12v4.500M11.200 13.300h5.600M11.200 15.300h5.600', ruler: 'M2.500 7h15v6h-15zM5.500 7v2.500M8.500 7v3.500M11.500 7v2.500M14.500 7v3.500',
  one: 'M6 4h8v12H6zM3 7v6M17 7v6', two: 'M3 4.500h6v11H3zM11 4.500h6v11h-6z', wide: 'M3.500 4h13v12h-13zM6 10h8M8 8l-2 2 2 2M12 8l2 2-2 2', flow: 'M3 4h14M3 16h14M3 8h3M3 12h3M14 8h3M14 12h3M8 7.500h4v5H8z', place: 'M3.500 3.500h13v13h-13zM8 8h4v4H8zM10 3.500V8M10 12v4.500M3.500 10H8M12 10h4.500', flip: 'M10 3v14M7.500 6L3 14h4.500zM12.500 6L17 14h-4.500z', alt: 'M3.500 4.500h13v8.500h-13zM6 9.500h4M6 7h7M3.500 16h9', dash: 'M3 6h14M3 10h3M8.500 10h3M14 10h3M3 14h.01M6 14h.01M9 14h.01M12 14h.01M15 14h.01',
  cut: 'M6.500 13.500L14 4M13.500 13.500L6 4M5 16.500a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM15 16.500a2 2 0 1 0 0-4 2 2 0 0 0 0 4z', copy: 'M7.500 7h8.500v9.500H7.500zM4 13V3.500h8.500', paste: 'M5 5h10v11.500H5zM7.500 3.500h5v3h-5zM7.500 10h5M7.500 13h5', bullets: 'M8 5.500h8.500M8 10h8.500M8 14.500h8.500M4 5.500h.01M4 10h.01M4 14.500h.01', numbers: 'M8 5.500h8.500M8 10h8.500M8 14.500h8.500M3.300 4.200l1-.7v3.500M3 9c.3-.8 2-.8 2 .2 0 .8-2 1.200-2 2h2.100M3 13.500h1.800l-1 1.200c1.600 0 1.500 2-.8 1.700', levels: 'M3.500 5h.01M6.500 5h10M6.500 10h.01M9.500 10h7M9.500 15h.01M12.500 15h4',
  headrow: 'M3.500 4.500h13v11h-13zM3.500 8.500h13M5.500 6.500h9', valign: 'M3.500 3.500h13M3.500 16.500h13M7 8h6M7 12h6', formula: 'M12.500 4.500c-3-1-3 1-3.500 4L8 14c-.4 2-1.200 2.500-2.800 2M6 9h6M12 11.500l4.500 5M16.500 11.500l-4.500 5', totext: 'M3 4.500h6v11H3zM3 10h6M6 4.500v11M12 7h5M12 10h5M12 13h3.500', resize: 'M4 9V4h5M16 11v5h-5M4 4l12 12',
  bigger: 'M2.500 15.500L7 5l4.500 10.500M4.200 11.800h5.600M13 7.500L15.500 5 18 7.500', smaller: 'M4 15.500l3.300-8 3.300 8M5.200 12.700h4.200M13 5l2.500 2.500L18 5',
  sup: 'M3 7l7 8.500M10 7l-7 8.500M13 5.200c.2-1 .9-1.500 1.800-1.500 1 0 1.700.6 1.700 1.500 0 1.200-1.500 1.900-3.500 3.600h3.700', sub: 'M3 4.500l7 8.500M10 4.500L3 13M13 13.700c.2-1 .9-1.500 1.800-1.500 1 0 1.700.6 1.700 1.500 0 1.200-1.500 1.900-3.500 3.600h3.700',
  brush: 'M5 3.500h10v4H5zM15 5.500h2V10H10v2.500M8.500 12.500h3v4.500h-3z', indent: 'M3.500 5h13M9.500 8.300h7M9.500 11.600h7M3.500 15h13M3.500 8l2.500 2-2.500 2', outdent: 'M3.500 5h13M9.500 8.300h7M9.500 11.600h7M3.500 15h13M6 8l-2.500 2L6 12',
  link: 'M8.500 11.500a3 3 0 0 0 4.300 0l2.700-2.700a3 3 0 0 0-4.300-4.300l-1.200 1.200M11.500 8.500a3 3 0 0 0-4.300 0l-2.700 2.700a3 3 0 0 0 4.300 4.300l1.200-1.200', toc: 'M3.500 5h8M15.500 5h1M5.500 8.500h6M15.500 8.500h1M5.500 12h6M15.500 12h1M3.500 15.500h8M15.500 15.500h1',
  omega: 'M4 16h4.500v-1.700A5.200 5.200 0 1 1 11.500 14.300V16H16', calendar: 'M4 5.500h12v11H4zM4 9h12M7.500 3.500v3M12.500 3.500v3', hf: 'M5 3h10a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM6.500 6h7M6.500 14h7', para: 'M9 10.500a3.500 3.500 0 0 1 0-7h6.500M10 3.500v13M13.500 3.500v13',
  margins: 'M4 3h12v14H4zM7 3v14M13 3v14M4 6h12M4 14h12', turn: 'M3.500 8.500h8v8h-8zM8 3.500c4.500 0 7.500 2.500 7.500 7M13 8.300l2.500 2.500L18 8.300', merge: 'M3.500 4.500h13v11h-13zM6 10h3M14 10h-3M7.500 8.500L9 10l-1.500 1.500M12.500 8.500L11 10l1.500 1.500', split: 'M3.500 4.500h13v11h-13zM10 4.500v11M10 10H5.500M10 10h4.500',
  rows: 'M3.500 4.500h13v11h-13zM3.500 8.200h13M3.500 11.800h13', cols: 'M3.500 4.500h13v11h-13zM8 4.500v11M12.300 4.500v11', width: 'M3.500 4.500v11M16.500 4.500v11M6 10h8M8 8l-2 2 2 2M12 8l2 2-2 2', keyb: 'M2.500 5.500h15v9h-15zM5 8.200h.01M8 8.200h.01M11 8.200h.01M14 8.200h.01M6.500 11.800h7',
  home: 'M3.5 9L10 3.5 16.5 9v7a1 1 0 0 1-1 1h-3.5v-5h-4v5H4.5a1 1 0 0 1-1-1z', plus: 'M10 4v12M4 10h12', x: 'M5 5l10 10M15 5L5 15', search: 'M9 3.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM13 13l3.5 3.5',
  undo: 'M7 4L3.5 7.5 7 11M4 7.5h8a4.5 4.5 0 0 1 0 9H8', redo: 'M13 4l3.500 3.500L13 11M16 7.500H8a4.500 4.500 0 0 0 0 9h4',
  bold: 'M6 4h4.500a3 3 0 0 1 0 6H6zM6 10h5.500a3 3 0 0 1 0 6H6z', italic: 'M12 4h-3M11 16H8M11.500 4l-3 12M14 4h-3M9 16H6', under: 'M6 3.500v5.500a4 4 0 0 0 8 0V3.500M5 16.500h10', strike: 'M3.500 10h13M13.500 6.500C13 4.800 11.700 4 10 4 8 4 6.500 5 6.500 6.700M6.500 13.200C6.800 15 8.200 16 10 16c2.200 0 3.700-1 3.700-3 0-.5-.1-.8-.3-1.200',
  color: 'M5.500 13.500L10 3.500l4.500 10M7 10.500h6', hl: 'M7 12.500l-1-1 6.500-7.500 4 4L9 14.500l-1-1zM6 11.500l-2.500 4.500 4 .5 1.500-2',
  left: 'M3.500 5h13M3.500 8.300h8M3.500 11.600h13M3.500 15h8', center: 'M3.500 5h13M6 8.300h8M3.500 11.600h13M6 15h8', right: 'M3.500 5h13M8.500 8.300h8M3.500 11.600h13M8.500 15h8', justify: 'M3.500 5h13M3.500 8.300h13M3.500 11.600h13M3.500 15h8',
  thai: 'M3.500 4.500v11M16.500 4.500v11M6 7h8M6 10h8M6 13h8', list: 'M8 5.500h8.500M8 10h8.500M8 14.500h8.500M4 5.500h.01M4 10h.01M4 14.500h.01', line: 'M9 5h7.500M9 10h7.500M9 15h7.500M4.500 4v12M2.800 5.700L4.500 4l1.700 1.700M2.800 14.300L4.500 16l1.700-1.700',
  image: 'M3.500 5a1 1 0 0 1 1-1h11a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1zM3.500 13l3.500-3.500 3 3 2.500-2 4 3.500M12.700 7.400h.01', table: 'M3.500 4.500h13v11h-13zM3.500 8.200h13M3.500 11.800h13M8 4.500v11M12.300 4.500v11', pagebreak: 'M5 3.500V7h10V3.500M5 16.500V13h10v3.500M2.500 10h2M7 10h2M11 10h2M15.500 10h2',
  page: 'M5.500 3h6l3.500 3.500V16a1 1 0 0 1-1 1H5.500a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM11.500 3v3.500H15', side: 'M3.500 4.500h13v11h-13zM8 4.500v11', letter: 'M5.500 16.500V9.500c0-3 1.700-5 4.500-5s4.500 2 4.500 5v7M5.500 11c1.800 0 2.800-.8 2.800-2.300',
  car: 'M4 6l4 4 4-4', check: 'M4 10.500l4 4 8-9', folder: 'M3 5.500a1 1 0 0 1 1-1h3.500l2 2H16a1 1 0 0 1 1 1V15a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z', dl: 'M10 3.500v9M6.500 9.500L10 13l3.500-3.500M4 16.500h12', print: 'M6 7V3.500h8V7M6 14H3.500V8a1 1 0 0 1 1-1h11a1 1 0 0 1 1 1v6H14M6 11.500h8v5H6z',
  cursor: 'M5 3.500l10 6-4.500 1.200L8.500 15z', textedit: 'M3.500 5.500V4h9v1.500M8 4v11M6.500 15h3M12 16l.6-2.400 4-4 1.800 1.800-4 4z', addtext: 'M3.500 6V4h10v2M8.500 4v11.500M6.500 15.500h4M15.500 10.500v6M12.500 13.500h6', pen: 'M4 16l1-3.800L13.500 3.700l2.800 2.800L7.800 15zM11.700 5.500l2.800 2.800', rect: 'M3.500 5h13v10h-13z', oval: 'M10 5c4 0 6.700 2.200 6.700 5S14 15 10 15s-6.700-2.200-6.700-5S6 5 10 5z', arrow: 'M4 16L16 4M9.500 4H16v6.500',
  sign: 'M3 13.500c2-6 4-9 5.300-8.300 1.700 1-3.500 8-2 8.600 1.200.4 2.500-3.300 3.700-3.100.9.200 0 2.300 1 2.600.900.200 1.500-1.300 2.500-1.300.8 0 .8 1 3 1M3 16.800h14', rotr: 'M15.500 4v3.500H12M15.300 7.300A6 6 0 1 0 16 10.500', trash: 'M4 5.500h12M8 5.500V4h4v1.500M5.500 5.500l.7 11h7.600l.7-11M8.500 8.500v5M11.500 8.500v5', merge: 'M7 3.500H4v13h3M13 3.500h3v13h-3M10 6.500v7M7 10h6', extract: 'M11 3H5.500a1 1 0 0 0-1 1v12a1 1 0 0 0 1 1h9M10 10h7M14.500 7.500L17 10l-2.500 2.500',
  sum: 'M14.500 6V4h-9l5 6-5 6h9v-2', border: 'M3.500 3.500h13v13h-13zM10 3.500v13M3.500 10h13', fill: 'M9 3.500l6.500 6.500L9.500 16 3.500 10zM3.500 10h12M17 13.500c.8 1.200 1 1.700 1 2.200a1 1 0 0 1-2 0c0-.5.200-1 1-2.200z', num: 'M3.500 6l1.500-1v7M8 7c0-1.300.8-2 1.900-2 1.200 0 1.900.7 1.900 1.700C11.800 8.500 8 10 8 12h4M14 5.300h3L15.300 8c1.200 0 2 .8 2 2s-.8 2-2 2c-.8 0-1.400-.3-1.700-.8M3.500 15.500h13', wrap: 'M3.500 5h13M3.500 10h10.500a2.500 2.500 0 0 1 0 5H10M11.700 13L9.700 15l2 2M3.500 15H6', sort: 'M6 4v12M3.500 13.500L6 16l2.500-2.500M11 5h5.500M11 9.500h4M11 14h2.500', more: 'M5 10h.01M10 10h.01M15 10h.01', moon: 'M16 11.500A6.500 6.500 0 0 1 8.500 4a6.500 6.500 0 1 0 7.500 7.500z', up: 'M5 12l5-5 5 5', down: 'M5 8l5 5 5-5', eraser: 'M8 16l-4.500-4.500 7.500-7.500 5.500 5.500L10 16zM7 8l5.500 5.500M6.500 16h10',
  center2: 'M3.500 5.500h13v9h-13zM6 10h8M8 8l-2 2 2 2M12 8l2 2-2 2', freeze: 'M3.500 3.500h13v13h-13zM3.500 7.500h13M7.500 3.500v13', font: 'M3 15L7 5l4 10M4.500 11.500h5M12 12.500a2.500 2.500 0 1 0 5 0 2.500 2.500 0 0 0-5 0zM17 9.500V15',
};
export const icon = (n, cls = 'i') => {
  const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  s.setAttribute('viewBox', n === 'car' ? '0 0 16 16' : '0 0 20 20'); s.setAttribute('class', cls); s.setAttribute('aria-hidden', 'true');
  const p = document.createElementNS(s.namespaceURI, 'path'); p.setAttribute('d', P[n] || ''); s.append(p);
  if (n === 'list' || n === 'more' || n === 'bullets' || n === 'image') s.style.strokeWidth = n === 'image' ? '' : 2;
  return s;
};
const HUE = { doc: 262, sheet: 158, pdf: 25 };
export const kindIcon = k => {
  const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  s.setAttribute('viewBox', '0 0 16 18'); s.setAttribute('class', 'kind'); s.setAttribute('aria-hidden', 'true');
  const add = (d, f, st) => { const p = document.createElementNS(s.namespaceURI, 'path'); p.setAttribute('d', d); p.setAttribute('fill', f); if (st) { p.setAttribute('stroke', st); p.setAttribute('stroke-width', 1.4); p.setAttribute('stroke-linecap', 'round'); } s.append(p); };
  add('M3 1h7l5 5v10a1.500 1.500 0 0 1-1.500 1.500h-10.500A1.500 1.500 0 0 1 1.500 16V2.500A1.500 1.500 0 0 1 3 1z', `oklch(52% .15 ${HUE[k]})`);
  add('M10 1l5 5h-3.500A1.500 1.500 0 0 1 10 4.500z', `oklch(82% .07 ${HUE[k]})`);
  add({ doc: 'M4.500 9h7M4.500 11.500h7M4.500 14h4', sheet: 'M4.500 9h7v5h-7zM8 9v5M4.500 11.500h7', pdf: 'M4.500 14c3-1 5-4 4-6.500-1.500 0 0 5 3.500 5' }[k], 'none', '#fff');
  return s;
};

/** h('div.cls', {props}, ...children) */
export function h(tag, props = {}, ...kids) {
  const [t, ...cls] = tag.split('.');
  const e = document.createElement(t || 'div');
  if (cls.length) e.className = cls.join(' ');
  for (const [k, v] of Object.entries(props || {})) {
    if (v == null || v === false) continue;
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'style') typeof v === 'string' ? e.style.cssText = v : Object.assign(e.style, v);
    else if (k in e && k !== 'list') e[k] = v;
    else e.setAttribute(k, v === true ? '' : v);
  }
  e.append(...kids.flat(Infinity).filter(k => k != null && k !== false));
  return e;
}

/** Toolbar button. Keeps focus in the editor. */
export function tb(ic, label, fn, o = {}) {
  const b = h('button.tb' + (o.big ? '.big' : o.text ? '.text' : ''), { type: 'button', title: o.key ? `${label} (${keys(o.key)})` : label, 'aria-label': label, onclick: () => fn(b), onpointerdown: e => e.preventDefault() },
    o.glyph && h('span.glyph', { 'aria-hidden': 'true' }, o.glyph), ic && icon(ic), o.text && h('span', {}, o.text, o.big && o.menu && icon('car', 'i car')), o.menu && !o.big && icon('car', 'i car'));
  return b;
}
export const gap = () => h('span.gap');

let open = null;
export function closePop() { open?.remove(); open = null; }
export function pop(anchor, content, o = {}) {
  const same = open && open._a === anchor;
  closePop();
  if (same && !o.force) return null;
  const p = h('div.pop', { role: 'menu', onpointerdown: e => { if (!e.target.closest('input,select,textarea')) e.preventDefault(); } }, content);
  p._a = anchor;
  document.body.append(p);
  const r = anchor.getBoundingClientRect ? anchor.getBoundingClientRect() : { left: anchor.x, right: anchor.x, top: anchor.y, bottom: anchor.y };
  const w = p.offsetWidth, ht = p.offsetHeight;
  p.style.left = Math.max(6, Math.min(r.left, innerWidth - w - 6)) + 'px';
  p.style.top = (r.bottom + 4 + ht > innerHeight - 6 ? Math.max(6, r.top - ht - 4) : r.bottom + 4) + 'px';
  open = p;
  return p;
}
addEventListener('pointerdown', e => { if (open && !open.contains(e.target) && !(open._a.contains?.(e.target))) closePop(); }, true);
addEventListener('blur', closePop);
addEventListener('resize', closePop);
addEventListener('keydown', e => {
  if (!open) return;
  if (e.key === 'Escape') { closePop(); e.stopPropagation(); e.preventDefault(); return; }
  if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp' && e.key !== 'Enter' || document.activeElement?.closest('.pop') && e.key === 'Enter' && !open.querySelector('.cur')) return;
  const it = [...open.querySelectorAll('.mi:not(:disabled)')]; if (!it.length) return;
  let i = it.findIndex(x => x.classList.contains('cur'));
  if (e.key === 'Enter') { if (i >= 0) { it[i].click(); e.preventDefault(); e.stopPropagation(); } return; }
  it[i]?.classList.remove('cur');
  i = (i + (e.key === 'ArrowDown' ? 1 : -1) + it.length) % it.length;
  it[i].classList.add('cur'); it[i].scrollIntoView({ block: 'nearest' });
  e.preventDefault(); e.stopPropagation();
}, true);

/** items: {label, ic, art, key, fn, on, off, sub, style}, {head} or '-' */
export function menu(anchor, items) {
  return pop(anchor, items.filter(Boolean).map(i => i === '-' ? h('hr') : i.head ? h('div.mh', {}, i.head) : h('button.mi', { type: 'button', role: 'menuitem', disabled: i.off, 'aria-checked': i.on == null ? null : String(!!i.on), onclick: () => { closePop(); i.fn(); } },
    i.ic && icon(i.ic), i.art, h('span', { style: i.style || '' }, i.label, i.sub && h('small', {}, i.sub)), i.key && h('span.r', {}, keys(i.key)), i.on && h('span.r', {}, icon('check')))));
}

export const PALETTE = ['#000000', '#434343', '#7f7f7f', '#bfbfbf', '#ffffff', '#7a1f1f', '#c00000', '#ff0000', '#e36c0a', '#ffc000', '#ffff00', '#92d050', '#00b050', '#1e7a4f', '#00b0f0', '#0070c0', '#1f3f8f', '#002060', '#7030a0', '#d0378c', '#fde9d9', '#fff2cc', '#e2efda', '#ddebf7'];
export const MARKS = ['#ffff00', '#00ff00', '#00ffff', '#ffc9e0', '#ffd8a8', '#d0bfff', '#c0eb75', '#c0c0c0'];
export function colors(anchor, list, fn, none) {
  pop(anchor, [h('div.colors', {}, list.map(c => h('button', { type: 'button', style: `background:${c}`, title: c, 'aria-label': 'สี ' + c, onclick: () => { closePop(); fn(c); } }))),
    none && h('button.mi', { type: 'button', onclick: () => { closePop(); fn(null); } }, none),
    h('label.mi', {}, 'สีอื่น', h('input', { type: 'color', style: 'margin-left:auto;width:44px;height:24px;border:0;background:none', onchange: e => { const v = e.target.value; closePop(); fn(v); } }))]);
}

export function toast(msg, bad) {
  const t = h('div.toast' + (bad ? '.bad' : ''), { role: bad ? 'alert' : 'status' }, keys(msg));
  const all = document.getElementById('toasts');
  all.append(t);
  while (all.children.length > 3) all.firstChild.remove();
  setTimeout(() => t.remove(), bad ? 7000 : 3200);
}

/** Resolves to the pressed button's value, or null. build(d) may add content. */
export function dialog(title, body, buttons = [['ปิด', null]]) {
  return new Promise(res => {
    const d = h('dialog', {}, h('h2', {}, title));
    let val = null;
    // The close event may come late; keys typed right after the button must find the work done.
    const end = () => { d.remove(); res(val); };
    const f = h('form', { method: 'dialog', onsubmit: e => { e.preventDefault(); val = e.submitter?._v?.() ?? null; d.close(); end(); } }, body,
      h('div.end', {}, buttons.map(([l, v, c]) => { const b = h('button.btn' + (c ? '.' + c : ''), { type: 'submit' }, l); b._v = typeof v === 'function' ? v : () => v; return b; })));
    d.append(f);
    d.addEventListener('close', end);
    d.addEventListener('keydown', e => {
      e.stopPropagation();
      if (e.key === 'Enter' && (e.target.tagName === 'INPUT' || cmd(e))) { e.preventDefault(); (f.querySelector('.btn.primary') || f.querySelector('.btn')).click(); }
    });
    document.body.append(d);
    d.showModal();
    (d.querySelector('input,select,textarea') || d.querySelector('.btn.primary'))?.focus();
  });
}
export const field = (label, input) => h('div.row', {}, h('label', {}, label), input);
export const input = (value = '', o = {}) => h('input.f', { value, ...o });
export const select = (opts, value) => { const s = h('select.f', {}, opts.map(([v, l]) => h('option', { value: v }, l))); s.value = value; return s; };

export const clamp = (v, a, b) => Math.max(a, Math.min(b, v));

/** Small drawing from path data: [[d, fill, stroke, width]] */
export function pic(w, hh, parts, cls = '') {
  const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  s.setAttribute('viewBox', `0 0 ${w} ${hh}`); s.setAttribute('width', w); s.setAttribute('height', hh); s.setAttribute('aria-hidden', 'true'); if (cls) s.setAttribute('class', cls);
  for (const [d, fill, stroke, sw] of parts) { const p = document.createElementNS(s.namespaceURI, 'path'); p.setAttribute('d', d); p.setAttribute('fill', fill || 'none'); if (stroke) { p.setAttribute('stroke', stroke); p.setAttribute('stroke-width', sw || 1); } s.append(p); }
  return s;
}

/** Grid of pictures to pick from in a menu: [{label, art, fn, on}] */
export const tiles = (list, cls = '') => h('div.tiles' + cls, {}, list.map(i => h('button.tile', { type: 'button', title: i.label, 'aria-label': i.label, 'aria-pressed': i.on == null ? null : String(!!i.on), onclick: () => { closePop(); i.fn(); } }, i.art, i.text && h('span', {}, i.text))));
