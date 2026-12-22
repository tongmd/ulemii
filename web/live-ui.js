'use strict';

// Native Open-Intelligent-UI (`openui-lang` 1.0) reactive inline component runtime for Ulemii chat.
// Evaluates `$state` bindings, `@functions`, and 28+ interactive layout, input, chart, map,
// timeline, table, and vector drawing primitives at 0ms local latency with zero external CDNs.
(function () {
  const SVG_NS = 'http://www.w3.org/2000/svg';
  const CHART_PALETTE = ['#2D5A43', '#0066CC', '#D97706', '#7C3AED', '#0D9488', '#E11D48'];

  const COLOR_TOKENS = {
    ink: '#1D1D1F',
    muted: '#6E6E73',
    faint: '#86868B',
    surface: '#F5F5F7',
    border: 'rgba(0,0,0,0.08)',
    info: '#0066CC',
    success: '#2D5A43',
    warning: '#B45309',
    danger: '#C93B2B',
    purple: '#6D28D9',
    pink: '#BE185D',
    chart1: '#2D5A43',
    chart2: '#0066CC',
    chart3: '#D97706',
    chart4: '#7C3AED',
    chart5: '#0D9488',
    chart6: '#E11D48',
  };

  const BG_TINTS = {
    surface: '#F5F5F7',
    faint: '#F2EFE8',
    border: 'rgba(0,0,0,0.08)',
    ink: '#1D1D1F',
    info: 'rgba(0, 102, 204, 0.10)',
    success: 'rgba(45, 90, 67, 0.11)',
    warning: 'rgba(180, 83, 9, 0.11)',
    danger: 'rgba(201, 59, 43, 0.11)',
    purple: 'rgba(109, 40, 217, 0.10)',
    pink: 'rgba(190, 24, 93, 0.10)',
    chart1: '#2D5A43',
    chart2: '#0066CC',
    chart3: '#D97706',
    chart4: '#7C3AED',
    chart5: '#0D9488',
    chart6: '#E11D48',
  };

  function el(tag, cls = '', text = '') {
    const n = document.createElement(tag);
    if (cls) n.className = cls;
    if (text !== '' && text !== null && text !== undefined) n.textContent = String(text);
    return n;
  }

  function svgEl(tag, attrs = {}) {
    const n = document.createElementNS(SVG_NS, tag);
    for (const [k, v] of Object.entries(attrs)) {
      if (v !== null && v !== undefined && v !== '') n.setAttribute(k, String(v));
    }
    return n;
  }

  function resolveColor(c, forBg = false) {
    if (!c || typeof c !== 'string') return '';
    const key = c.trim();
    if (forBg && BG_TINTS[key]) return BG_TINTS[key];
    if (COLOR_TOKENS[key]) return COLOR_TOKENS[key];
    if (/^#[0-9a-fA-F]{3,8}$/.test(key) || /^rgba?\([^)]+\)$/.test(key)) return key;
    return '';
  }

  function resolveLength(v) {
    if (typeof v === 'number' && Number.isFinite(v)) return `${v}px`;
    if (typeof v === 'string' && /^(\d+(\.\d+)?(px|%|rem|em|vh|vw)|auto)$/.test(v.trim())) return v.trim();
    return '';
  }

  function resolveRadius(r) {
    if (r === 0 || r === '0') return '0px';
    if (typeof r === 'number') return `${r}px`;
    return ({ sm: '8px', md: '12px', lg: '16px', xl: '20px', full: '9999px' })[r] || '';
  }

  function iconSvg(name, size = 'sm', color = '') {
    const px = ({ sm: 15, md: 18, lg: 22, xl: 28 })[size] || 16;
    const stroke = resolveColor(color) || 'currentColor';
    const svg = svgEl('svg', {
      viewBox: '0 0 24 24',
      width: px,
      height: px,
      fill: 'none',
      stroke,
      'stroke-width': '1.9',
      'stroke-linecap': 'round',
      'stroke-linejoin': 'round',
      class: 'oui-icon',
      'aria-hidden': 'true',
    });
    const k = String(name || '').toLowerCase();
    const paths = {
      plus: ['M12 5v14', 'M5 12h14'],
      minus: ['M5 12h14'],
      copy: ['M9 9h10v11H9z', 'M5 15H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v1'],
      check: ['M20 6 9 17l-5-5'],
      'check-circle': ['M22 11.08V12a10 10 0 1 1-5.93-9.14', 'M22 4 12 14.01l-3-3'],
      circle: ['M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20z'],
      mail: ['M4 5h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2z', 'm22 7-10 6L2 7'],
      send: ['M22 2 11 13', 'm22 2-7 20-4-9-9-4 20-7z'],
      'map-pin': ['M20 10c0 6-8 12-8 12s-8-6-8-12a8 8 0 0 1 16 0Z', 'M12 7a3 3 0 1 0 0 6 3 3 0 0 0 0-6z'],
      clock: ['M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20z', 'M12 6v6l4 2'],
      'rotate-ccw': ['M3 12a9 9 0 1 0 3-6.7L3 8', 'M3 3v5h5'],
      'arrow-right': ['M5 12h14', 'm12 5 7 7-7 7'],
      'external-link': ['M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6', 'M15 3h6v6', 'M10 14 21 3'],
      info: ['M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20z', 'M12 16v-4', 'M12 8h.01'],
      sun: ['M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8z', 'M12 2v2', 'M12 20v2', 'M4.93 4.93l1.41 1.41', 'M17.66 17.66l1.41 1.41', 'M2 12h2', 'M20 12h2'],
      heart: ['M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z'],
      sparkles: ['m12 3 1.9 5.8L20 10.7l-6.1 1.9L12 18.5l-1.9-5.9L4 10.7l6.1-1.9L12 3z'],
      coffee: ['M17 8h1a4 4 0 1 1 0 8h-1', 'M3 8h14v9a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4Z'],
      'trending-up': ['m22 7-8.5 8.5-5-5L2 17', 'M16 7h6v6'],
    };
    for (const d of paths[k] || paths.sparkles) {
      svg.append(svgEl('path', { d }));
    }
    return svg;
  }

  // ==========================================================================
  // Lexer & Recursive-Descent Parser for `openui-lang` 1.0
  // ==========================================================================
  function tokenize(src) {
    const tokens = [];
    let i = 0;
    const n = src.length;
    while (i < n) {
      const ch = src[i];
      if (ch === ' ' || ch === '\t' || ch === '\r') {
        i++;
        continue;
      }
      if (ch === '/' && src[i + 1] === '/') {
        while (i < n && src[i] !== '\n') i++;
        continue;
      }
      if (ch === '\n' || ch === ';') {
        tokens.push({ t: 'NL' });
        i++;
        continue;
      }
      if (ch === '"') {
        let s = '';
        i++;
        while (i < n && src[i] !== '"') {
          if (src[i] === '\\' && i + 1 < n) {
            const nxt = src[i + 1];
            s += nxt === 'n' ? '\n' : nxt === 't' ? '\t' : nxt === 'r' ? '\r' : nxt;
            i += 2;
          } else {
            s += src[i++];
          }
        }
        if (i < n) i++;
        tokens.push({ t: 'STR', v: s });
        continue;
      }
      if ((ch >= '0' && ch <= '9') || (ch === '.' && src[i + 1] >= '0' && src[i + 1] <= '9')) {
        let num = '';
        while (i < n && ((src[i] >= '0' && src[i] <= '9') || src[i] === '.')) num += src[i++];
        tokens.push({ t: 'NUM', v: Number(num) });
        continue;
      }
      const two = src.slice(i, i + 2);
      if (['==', '!=', '>=', '<=', '&&', '||'].includes(two)) {
        tokens.push({ t: 'OP', v: two });
        i += 2;
        continue;
      }
      if ('()[]{},:.+-*/%><!?='.includes(ch)) {
        tokens.push({ t: ch === '=' ? 'EQ' : 'SYM', v: ch });
        i++;
        continue;
      }
      if (/[A-Za-z_$@]/.test(ch)) {
        let id = ch;
        i++;
        while (i < n && /[A-Za-z0-9_$]/.test(src[i])) id += src[i++];
        if (id === 'true') tokens.push({ t: 'BOOL', v: true });
        else if (id === 'false') tokens.push({ t: 'BOOL', v: false });
        else if (id === 'null') tokens.push({ t: 'NULL', v: null });
        else tokens.push({ t: 'ID', v: id });
        continue;
      }
      i++;
    }
    tokens.push({ t: 'EOF' });
    return tokens;
  }

  function parseProgram(src) {
    const tokens = tokenize(src);
    let pos = 0;
    const peek = (off = 0) => tokens[pos + off] || { t: 'EOF' };
    const next = () => tokens[pos++] || { t: 'EOF' };
    const skipNL = () => {
      while (peek().t === 'NL') pos++;
    };

    function parseExpr() {
      return parseTernary();
    }

    function parseTernary() {
      let cond = parseOr();
      if (peek().t === 'SYM' && peek().v === '?') {
        next();
        skipNL();
        const yes = parseExpr();
        skipNL();
        if (peek().t === 'SYM' && peek().v === ':') next();
        skipNL();
        const no = parseExpr();
        return { k: 'tern', cond, yes, no };
      }
      return cond;
    }

    function parseOr() {
      let left = parseAnd();
      while (peek().t === 'OP' && peek().v === '||') {
        next();
        skipNL();
        left = { k: 'bin', op: '||', l: left, r: parseAnd() };
      }
      return left;
    }

    function parseAnd() {
      let left = parseCmp();
      while (peek().t === 'OP' && peek().v === '&&') {
        next();
        skipNL();
        left = { k: 'bin', op: '&&', l: left, r: parseCmp() };
      }
      return left;
    }

    function parseCmp() {
      let left = parseAdd();
      while (
        (peek().t === 'OP' && ['==', '!=', '>=', '<='].includes(peek().v)) ||
        (peek().t === 'SYM' && ['>', '<'].includes(peek().v))
      ) {
        const op = next().v;
        skipNL();
        left = { k: 'bin', op, l: left, r: parseAdd() };
      }
      return left;
    }

    function parseAdd() {
      let left = parseMul();
      while (peek().t === 'SYM' && (peek().v === '+' || peek().v === '-')) {
        const op = next().v;
        skipNL();
        left = { k: 'bin', op, l: left, r: parseMul() };
      }
      return left;
    }

    function parseMul() {
      let left = parseUnary();
      while (peek().t === 'SYM' && ['*', '/', '%'].includes(peek().v)) {
        const op = next().v;
        skipNL();
        left = { k: 'bin', op, l: left, r: parseUnary() };
      }
      return left;
    }

    function parseUnary() {
      if (peek().t === 'SYM' && (peek().v === '!' || peek().v === '-')) {
        const op = next().v;
        return { k: 'un', op, x: parseUnary() };
      }
      return parsePostfix();
    }

    function parsePostfix() {
      let node = parsePrimary();
      for (;;) {
        if (peek().t === 'SYM' && peek().v === '.') {
          next();
          const prop = next();
          if (prop.t === 'ID') node = { k: 'mem', obj: node, prop: prop.v };
        } else if (peek().t === 'SYM' && peek().v === '[') {
          next();
          skipNL();
          const idx = parseExpr();
          skipNL();
          if (peek().t === 'SYM' && peek().v === ']') next();
          node = { k: 'idx', obj: node, idx };
        } else {
          break;
        }
      }
      return node;
    }

    function parseArgs(endChar) {
      const list = [];
      skipNL();
      while (peek().t !== 'EOF' && !(peek().t === 'SYM' && peek().v === endChar)) {
        list.push(parseExpr());
        skipNL();
        if (peek().t === 'SYM' && peek().v === ',') {
          next();
          skipNL();
        } else {
          break;
        }
      }
      if (peek().t === 'SYM' && peek().v === endChar) next();
      return list;
    }

    function parsePrimary() {
      skipNL();
      const tok = peek();
      if (tok.t === 'STR' || tok.t === 'NUM' || tok.t === 'BOOL' || tok.t === 'NULL') {
        next();
        return { k: 'lit', v: tok.v };
      }
      if (tok.t === 'SYM' && tok.v === '(') {
        next();
        skipNL();
        const inner = parseExpr();
        skipNL();
        if (peek().t === 'SYM' && peek().v === ')') next();
        return inner;
      }
      if (tok.t === 'SYM' && tok.v === '[') {
        next();
        return { k: 'arr', items: parseArgs(']') };
      }
      if (tok.t === 'SYM' && tok.v === '{') {
        next();
        const entries = [];
        skipNL();
        while (peek().t !== 'EOF' && !(peek().t === 'SYM' && peek().v === '}')) {
          const keyTok = next();
          const key = keyTok.v ?? '';
          skipNL();
          let val = { k: 'lit', v: true };
          if (peek().t === 'SYM' && peek().v === ':') {
            next();
            skipNL();
            val = parseExpr();
          }
          entries.push([String(key), val]);
          skipNL();
          if (peek().t === 'SYM' && peek().v === ',') {
            next();
            skipNL();
          } else {
            break;
          }
        }
        if (peek().t === 'SYM' && peek().v === '}') next();
        return { k: 'obj', entries };
      }
      if (tok.t === 'ID') {
        next();
        if (peek().t === 'SYM' && peek().v === '(') {
          next();
          return { k: 'call', name: tok.v, args: parseArgs(')') };
        }
        return { k: 'ref', name: tok.v };
      }
      next();
      return { k: 'lit', v: null };
    }

    const stateDecls = new Map();
    const defs = new Map();
    skipNL();
    while (peek().t !== 'EOF') {
      if (peek().t === 'ID' && peek(1).t === 'EQ') {
        const name = next().v;
        next();
        const expr = parseExpr();
        if (name.startsWith('$')) stateDecls.set(name, expr);
        else defs.set(name, expr);
      } else {
        next();
      }
      skipNL();
    }
    return { stateDecls, defs };
  }

  // ==========================================================================
  // Built-in `@functions` Library
  // ==========================================================================
  const num = v => (typeof v === 'number' && Number.isFinite(v) ? v : Number(v) || 0);
  const roundTo = (v, d = 0) => {
    const f = Math.pow(10, Math.max(0, Math.min(8, num(d))));
    return Math.round(num(v) * f) / f;
  };

  const FUNCTIONS = {
    '@Count': a => (Array.isArray(a) ? a.length : 0),
    '@First': a => (Array.isArray(a) && a.length ? a[0] : null),
    '@Last': a => (Array.isArray(a) && a.length ? a[a.length - 1] : null),
    '@Sum': a => (Array.isArray(a) ? a.reduce((s, x) => s + num(x), 0) : 0),
    '@Avg': a => (Array.isArray(a) && a.length ? a.reduce((s, x) => s + num(x), 0) / a.length : 0),
    '@Min': (a, b) => (Array.isArray(a) ? (a.length ? Math.min(...a.map(num)) : 0) : Math.min(num(a), num(b))),
    '@Max': (a, b) => (Array.isArray(a) ? (a.length ? Math.max(...a.map(num)) : 0) : Math.max(num(a), num(b))),
    '@Round': (x, d = 0) => (Array.isArray(x) ? x.map(v => roundTo(v, d)) : roundTo(x, d)),
    '@Floor': x => Math.floor(num(x)),
    '@Ceil': x => Math.ceil(num(x)),
    '@Abs': x => Math.abs(num(x)),
    '@Pow': (x, y) => Math.pow(num(x), num(y)),
    '@Clamp': (v, lo, hi) => Math.min(num(hi), Math.max(num(lo), num(v))),
    '@Percent': (part, whole, d = 1) => (num(whole) === 0 ? 0 : roundTo((num(part) / num(whole)) * 100, d)),
    '@Payment': (principal, annualRatePct, months) => {
      const P = num(principal);
      const n = Math.max(1, num(months));
      const r = num(annualRatePct) / 100 / 12;
      if (r === 0) return roundTo(P / n, 2);
      return roundTo((P * r * Math.pow(1 + r, n)) / (Math.pow(1 + r, n) - 1), 2);
    },
    '@Allocate': (total, weights) => {
      if (!Array.isArray(weights) || !weights.length) return [];
      const sumW = weights.reduce((s, w) => s + Math.max(0, num(w)), 0) || 1;
      const cents = Math.round(num(total) * 100);
      const raw = weights.map(w => (cents * Math.max(0, num(w))) / sumW);
      const floored = raw.map(Math.floor);
      let rem = cents - floored.reduce((s, c) => s + c, 0);
      const order = raw.map((v, idx) => [v - floored[idx], idx]).sort((a, b) => b[0] - a[0]);
      for (let k = 0; k < rem; k++) floored[order[k % order.length][1]]++;
      return floored.map(c => c / 100);
    },
    '@Default': (v, fallback) => (v === null || v === undefined || v === '' ? fallback : v),
    '@Join': (arr, sep = ', ') => (Array.isArray(arr) ? arr.join(String(sep)) : ''),
    '@Split': (s, sep = ',') => String(s ?? '').split(String(sep)),
    '@Replace': (s, from, to) => String(s ?? '').split(String(from ?? '')).join(String(to ?? '')),
    '@Capitalize': s => {
      const str = String(s ?? '');
      return str ? str[0].toUpperCase() + str.slice(1) : '';
    },
    '@Plural': (count, singular, plural) => {
      const n = num(count);
      return `${n} ${n === 1 ? singular : plural || `${singular}s`}`;
    },
    '@Format': (val, style = 'number', decimals = 0, currency = 'CNY') => {
      const n = num(val);
      try {
        if (style === 'currency') {
          return new Intl.NumberFormat(undefined, {
            style: 'currency',
            currency: currency || 'CNY',
            maximumFractionDigits: decimals ?? 2,
          }).format(n);
        }
        if (style === 'compact') {
          return new Intl.NumberFormat(undefined, {
            notation: 'compact',
            maximumFractionDigits: decimals ?? 1,
          }).format(n);
        }
        if (style === 'percent') {
          return `${roundTo(n, decimals ?? 1)}%`;
        }
        return new Intl.NumberFormat(undefined, { maximumFractionDigits: decimals ?? 2 }).format(n);
      } catch {
        return String(roundTo(n, 2));
      }
    },
    '@Includes': (list, item) =>
      Array.isArray(list) ? list.includes(item) : typeof list === 'string' ? list.includes(String(item)) : false,
    '@Toggle': (list, item) => {
      const arr = Array.isArray(list) ? list.slice() : [];
      const idx = arr.indexOf(item);
      if (idx >= 0) arr.splice(idx, 1);
      else arr.push(item);
      return arr;
    },
    '@Append': (list, item) => (Array.isArray(list) ? [...list, item] : [item]),
    '@Prepend': (list, item) => (Array.isArray(list) ? [item, ...list] : [item]),
    '@Concat': (a, b) => [...(Array.isArray(a) ? a : []), ...(Array.isArray(b) ? b : [])],
    '@Remove': (list, field, value) =>
      Array.isArray(list)
        ? list.filter(it => (field ? it?.[field] !== value : it !== value))
        : [],
    '@RemoveAt': (list, index) => {
      if (!Array.isArray(list)) return [];
      const copy = list.slice();
      const idx = index < 0 ? copy.length + index : index;
      if (idx >= 0 && idx < copy.length) copy.splice(idx, 1);
      return copy;
    },
    '@Update': (list, field, value, setField, setValue) =>
      Array.isArray(list)
        ? list.map(it =>
            (field ? it?.[field] === value : it === value) ? { ...it, [setField]: setValue } : it
          )
        : [],
    '@Filter': (arr, field, op, val) => {
      if (!Array.isArray(arr)) return [];
      return arr.filter(item => {
        const lhs = field ? item?.[field] : item;
        switch (op) {
          case '==': return lhs === val;
          case '!=': return lhs !== val;
          case '>': return num(lhs) > num(val);
          case '<': return num(lhs) < num(val);
          case '>=': return num(lhs) >= num(val);
          case '<=': return num(lhs) <= num(val);
          case 'contains': return String(lhs ?? '').toLowerCase().includes(String(val ?? '').toLowerCase());
          default: return Boolean(lhs);
        }
      });
    },
    '@Sort': (arr, field, dir = 'asc') => {
      if (!Array.isArray(arr)) return [];
      const mul = dir === 'desc' ? -1 : 1;
      return arr.slice().sort((a, b) => {
        const va = field ? a?.[field] : a;
        const vb = field ? b?.[field] : b;
        if (typeof va === 'number' && typeof vb === 'number') return (va - vb) * mul;
        return String(va ?? '').localeCompare(String(vb ?? '')) * mul;
      });
    },
    '@Top': (arr, field, k = 5) => FUNCTIONS['@Sort'](arr, field, 'desc').slice(0, Math.max(0, num(k))),
    '@GroupBy': (arr, keyField, valField) => {
      if (!Array.isArray(arr)) return [];
      const map = new Map();
      for (const row of arr) {
        const k = String(row?.[keyField] ?? '');
        map.set(k, (map.get(k) || 0) + (valField ? num(row?.[valField]) : 1));
      }
      return Array.from(map, ([key, value]) => ({ key, value }));
    },
    '@Take': (arr, k) => (Array.isArray(arr) ? (k >= 0 ? arr.slice(0, k) : arr.slice(k)) : []),
    '@Slice': (arr, s, e) => (Array.isArray(arr) || typeof arr === 'string' ? arr.slice(s, e) : []),
    '@Unique': arr => (Array.isArray(arr) ? Array.from(new Set(arr)) : []),
    '@Reverse': arr => (Array.isArray(arr) ? arr.slice().reverse() : []),
    '@Range': (start, end, step = 1) => {
      const out = [];
      const st = num(step) || 1;
      for (let v = num(start); st > 0 ? v < num(end) : v > num(end); v += st) {
        out.push(v);
        if (out.length >= 200) break;
      }
      return out;
    },
    '@Flatten': arr => (Array.isArray(arr) ? arr.flat() : []),
    '@Chunk': (arr, size = 2) => {
      if (!Array.isArray(arr)) return [];
      const sz = Math.max(1, num(size));
      const out = [];
      for (let i = 0; i < arr.length; i += sz) out.push(arr.slice(i, i + sz));
      return out;
    },
    '@Today': () => new Date().toISOString().slice(0, 10),
  };

  function appendRichInline(container, text) {
    const str = String(text ?? '');
    let pos = 0;
    const pattern = /\*\*([^*\n]+)\*\*|\*([^*\n]+)\*|`([^`\n]+)`|\[([^\]\n]+)\]\((https:\/\/[^\s)]+)\)/g;
    for (const m of str.matchAll(pattern)) {
      if (m.index > pos) container.append(str.slice(pos, m.index));
      if (m[1]) container.append(el('strong', '', m[1]));
      else if (m[2]) container.append(el('em', '', m[2]));
      else if (m[3]) container.append(el('code', 'oui-inline-code', m[3]));
      else if (m[4] && m[5]) {
        const a = el('a', 'oui-link', m[4]);
        a.href = m[5];
        a.target = '_blank';
        a.rel = 'noopener noreferrer';
        container.append(a);
      }
      pos = m.index + m[0].length;
    }
    if (pos < str.length) container.append(str.slice(pos));
  }

  async function copyText(str) {
    const val = String(str ?? '');
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(val);
      return;
    }
    const ta = el('textarea');
    ta.value = val;
    ta.style.position = 'fixed';
    ta.style.opacity = '0';
    document.body.append(ta);
    ta.select();
    document.execCommand('copy');
    ta.remove();
  }

  function sendPromptToChat(promptText, stateObj) {
    const text = String(promptText || '').trim();
    if (!text) return;
    const goal = document.getElementById('goal');
    const composer = document.getElementById('composer');
    if (!goal || !composer) return;
    let payload = text;
    if (stateObj && Object.keys(stateObj).length) {
      const pairs = Object.entries(stateObj)
        .filter(([, v]) => v !== null && v !== undefined && v !== '')
        .slice(0, 8)
        .map(([k, v]) => `${k.replace(/^\$/, '')}: ${Array.isArray(v) ? v.join(', ') : v}`);
      if (pairs.length && !pairs.every(p => text.includes(p.split(': ')[1]))) {
        payload = `${text}（${pairs.join('，')}）`;
      }
    }
    goal.value = payload;
    goal.dispatchEvent(new Event('input', { bubbles: true }));
    composer.requestSubmit();
  }

  // ==========================================================================
  // Chart, Map, & SearchImage Renderers
  // ==========================================================================
  function renderChart(type, rows, xKey, seriesKeys, format, stacked, heightPx) {
    const wrap = el('div', 'oui-chart');
    const data = Array.isArray(rows) ? rows.filter(r => r && typeof r === 'object') : [];
    if (!data.length) {
      wrap.append(el('p', 'oui-caption', '暂无图表数据'));
      return wrap;
    }
    const sample = data[0];
    const keys = Object.keys(sample);
    const xField = xKey && keys.includes(xKey) ? xKey : keys.find(k => typeof sample[k] === 'string') || keys[0];
    const yFields =
      Array.isArray(seriesKeys) && seriesKeys.length
        ? seriesKeys
        : keys.filter(k => k !== xField && typeof sample[k] === 'number');
    const activeSeries = yFields.length ? yFields : [keys[keys.length - 1]];
    const kind = String(type || 'bar').toLowerCase();

    if (kind === 'donut' || kind === 'pie') {
      const field = activeSeries[0];
      const total = data.reduce((s, r) => s + Math.max(0, num(r[field])), 0) || 1;
      const box = el('div', 'oui-donut-wrap');
      const svg = svgEl('svg', { viewBox: '0 0 160 160', width: '148', height: '148', class: 'oui-donut-svg' });
      const cx = 80, cy = 80, r = 54;
      const circ = 2 * Math.PI * r;
      let offset = 0;
      const legend = el('div', 'oui-chart-legend');
      data.slice(0, 8).forEach((row, idx) => {
        const val = Math.max(0, num(row[field]));
        const frac = val / total;
        const len = frac * circ;
        const color = CHART_PALETTE[idx % CHART_PALETTE.length];
        if (kind === 'donut') {
          const seg = svgEl('circle', {
            cx,
            cy,
            r,
            fill: 'none',
            stroke: color,
            'stroke-width': '22',
            'stroke-dasharray': `${len} ${circ - len}`,
            'stroke-dashoffset': String(-offset),
            transform: 'rotate(-90 80 80)',
          });
          svg.append(seg);
        } else {
          const startAng = (offset / circ) * Math.PI * 2 - Math.PI / 2;
          const endAng = ((offset + len) / circ) * Math.PI * 2 - Math.PI / 2;
          const x1 = cx + 66 * Math.cos(startAng);
          const y1 = cy + 66 * Math.sin(startAng);
          const x2 = cx + 66 * Math.cos(endAng);
          const y2 = cy + 66 * Math.sin(endAng);
          const large = frac > 0.5 ? 1 : 0;
          const d = frac >= 0.999
            ? `M ${cx} ${cy - 66} A 66 66 0 1 1 ${cx - 0.01} ${cy - 66} Z`
            : `M ${cx} ${cy} L ${x1} ${y1} A 66 66 0 ${large} 1 ${x2} ${y2} Z`;
          svg.append(svgEl('path', { d, fill: color }));
        }
        offset += len;
        const item = el('div', 'oui-legend-row');
        const dot = el('span', 'oui-legend-dot');
        dot.style.background = color;
        const shown = format === 'percent' ? `${roundTo(frac * 100, 1)}%` : String(roundTo(val, 2));
        item.append(dot, el('span', 'oui-legend-label', String(row[xField] ?? '')), el('strong', 'oui-legend-val', shown));
        legend.append(item);
      });
      box.append(svg, legend);
      wrap.append(box);
      return wrap;
    }

    if (kind === 'bar' && activeSeries.length === 1 && data.length <= 10) {
      const field = activeSeries[0];
      const maxVal = Math.max(1, ...data.map(r => Math.abs(num(r[field]))));
      const bars = el('div', 'oui-bars');
      data.forEach((row, idx) => {
        const val = num(row[field]);
        const pct = Math.max(2, Math.min(100, (Math.abs(val) / maxVal) * 100));
        const line = el('div', 'oui-bar-row');
        const track = el('div', 'oui-bar-track');
        const fill = el('div', 'oui-bar-fill');
        fill.style.width = `${pct}%`;
        fill.style.background = CHART_PALETTE[idx % CHART_PALETTE.length];
        track.append(fill);
        line.append(
          el('span', 'oui-bar-label', String(row[xField] ?? '')),
          track,
          el('strong', 'oui-bar-val', FUNCTIONS['@Format'](val, 'number', 2))
        );
        bars.append(line);
      });
      wrap.append(bars);
      return wrap;
    }

    // SVG Line / Area / Multi-series Bar / Scatter plot
    const W = 520;
    const H = Math.max(140, Math.min(320, num(heightPx) || 184));
    const padL = 44, padR = 16, padT = 16, padB = 30;
    const plotW = W - padL - padR;
    const plotH = H - padT - padB;
    let maxY = 1;
    let minY = 0;
    for (const r of data) {
      if (stacked) {
        const sum = activeSeries.reduce((s, f) => s + Math.max(0, num(r[f])), 0);
        if (sum > maxY) maxY = sum;
      } else {
        for (const f of activeSeries) {
          const v = num(r[f]);
          if (v > maxY) maxY = v;
          if (v < minY) minY = v;
        }
      }
    }
    const spanY = maxY - minY || 1;
    const yAt = v => padT + plotH - ((v - minY) / spanY) * plotH;
    const svg = svgEl('svg', { viewBox: `0 0 ${W} ${H}`, class: 'oui-plot-svg' });

    for (let g = 0; g <= 3; g++) {
      const val = minY + (spanY * g) / 3;
      const y = yAt(val);
      svg.append(svgEl('line', { x1: padL, y1: y, x2: W - padR, y2: y, stroke: 'rgba(0,0,0,0.07)', 'stroke-width': '1' }));
      const lbl = svgEl('text', { x: padL - 6, y: y + 4, 'text-anchor': 'end', fill: '#86868B', 'font-size': '10.5' });
      lbl.textContent = FUNCTIONS['@Format'](val, 'compact', 1);
      svg.append(lbl);
    }

    if (kind === 'bar') {
      const band = plotW / data.length;
      data.forEach((row, i) => {
        let acc = 0;
        activeSeries.forEach((f, sIdx) => {
          const val = Math.max(0, num(row[f]));
          const barW = stacked ? Math.min(34, band * 0.62) : Math.min(26, (band * 0.68) / activeSeries.length);
          const x = stacked
            ? padL + i * band + (band - barW) / 2
            : padL + i * band + band * 0.16 + sIdx * (barW + 2);
          const yTop = yAt(stacked ? acc + val : val);
          const yBot = yAt(stacked ? acc : 0);
          acc += val;
          svg.append(
            svgEl('rect', {
              x,
              y: Math.min(yTop, yBot),
              width: Math.max(4, barW),
              height: Math.max(2, Math.abs(yBot - yTop)),
              rx: '4',
              fill: CHART_PALETTE[sIdx % CHART_PALETTE.length],
            })
          );
        });
      });
    } else {
      activeSeries.forEach((f, sIdx) => {
        const color = CHART_PALETTE[sIdx % CHART_PALETTE.length];
        const pts = data.map((row, i) => {
          const x = data.length === 1 ? padL + plotW / 2 : padL + (i / (data.length - 1)) * plotW;
          const y = yAt(num(row[f]));
          return [x, y];
        });
        if (kind === 'area' && pts.length > 1) {
          const dArea =
            `M ${pts[0][0]} ${yAt(minY)} ` +
            pts.map(([x, y]) => `L ${x} ${y}`).join(' ') +
            ` L ${pts[pts.length - 1][0]} ${yAt(minY)} Z`;
          svg.append(svgEl('path', { d: dArea, fill: color, opacity: '0.14' }));
        }
        if (kind !== 'scatter' && pts.length > 1) {
          const dLine = pts.map(([x, y], idx) => `${idx === 0 ? 'M' : 'L'} ${x} ${y}`).join(' ');
          svg.append(svgEl('path', { d: dLine, fill: 'none', stroke: color, 'stroke-width': '2.4', 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }));
        }
        pts.forEach(([x, y]) => {
          svg.append(svgEl('circle', { cx: x, cy: y, r: kind === 'scatter' ? '4.5' : '3.2', fill: '#FFFFFF', stroke: color, 'stroke-width': '2.2' }));
        });
      });
    }

    const stepLbl = Math.max(1, Math.ceil(data.length / 6));
    data.forEach((row, i) => {
      if (i % stepLbl !== 0 && i !== data.length - 1) return;
      const x = kind === 'bar'
        ? padL + (i + 0.5) * (plotW / data.length)
        : data.length === 1 ? padL + plotW / 2 : padL + (i / (data.length - 1)) * plotW;
      const t = svgEl('text', { x, y: H - 9, 'text-anchor': 'middle', fill: '#6E6E73', 'font-size': '10.5' });
      t.textContent = String(row[xField] ?? '').slice(0, 10);
      svg.append(t);
    });

    wrap.append(svg);
    return wrap;
  }

  function renderMap(markers, drawRoute, selectedVar, heightPx, ctx) {
    const pts = Array.isArray(markers) ? markers.filter(m => m && m.__marker) : [];
    const wrap = el('div', 'oui-map-card');
    if (!pts.length) return wrap;
    const H = Math.max(168, Math.min(320, num(heightPx) || 204));
    const W = 540;
    const lats = pts.map(p => num(p.lat));
    const lngs = pts.map(p => num(p.lng));
    const minLat = Math.min(...lats), maxLat = Math.max(...lats);
    const minLng = Math.min(...lngs), maxLng = Math.max(...lngs);
    const spanLat = Math.max(0.006, maxLat - minLat);
    const spanLng = Math.max(0.006, maxLng - minLng);

    const project = p => {
      const x = 52 + ((num(p.lng) - minLng) / spanLng) * (W - 104);
      const y = H - 42 - ((num(p.lat) - minLat) / spanLat) * (H - 84);
      return [pts.length === 1 ? W / 2 : x, pts.length === 1 ? H / 2 : y];
    };

    const selectedLabel = selectedVar ? ctx.getState(selectedVar) : pts[0].label;
    const svg = svgEl('svg', { viewBox: `0 0 ${W} ${H}`, class: 'oui-map-svg', role: 'img', 'aria-label': 'Interactive route map' });
    svg.append(svgEl('rect', { x: 0, y: 0, width: W, height: H, rx: '16', fill: '#EEF3EF' }));
    // Subtle stylized river & street grid
    svg.append(
      svgEl('path', { d: `M 0 ${H * 0.72} Q ${W * 0.35} ${H * 0.56} ${W} ${H * 0.80} L ${W} ${H} L 0 ${H} Z`, fill: '#DCEAF5', opacity: '0.68' }),
      svgEl('path', { d: `M 32 24 L ${W - 24} ${H - 30} M 48 ${H - 26} L ${W - 40} 28 M ${W * 0.48} 10 L ${W * 0.52} ${H - 10}`, stroke: '#FFFFFF', 'stroke-width': '5', opacity: '0.75' })
    );

    const coords = pts.map(project);
    if (drawRoute && coords.length > 1) {
      const d = coords.map(([x, y], idx) => `${idx === 0 ? 'M' : 'L'} ${x} ${y}`).join(' ');
      svg.append(
        svgEl('path', {
          d,
          fill: 'none',
          stroke: '#0066CC',
          'stroke-width': '3',
          'stroke-dasharray': '6 5',
          'stroke-linecap': 'round',
          'stroke-linejoin': 'round',
        })
      );
    }

    pts.forEach((p, idx) => {
      const [x, y] = coords[idx];
      const isSel = selectedLabel === p.label || (!selectedLabel && idx === 0);
      const g = svgEl('g', { class: 'oui-map-pin', style: 'cursor:pointer' });
      g.append(
        svgEl('circle', { cx: x, cy: y, r: isSel ? '16' : '13', fill: isSel ? '#2D5A43' : '#0066CC', stroke: '#FFFFFF', 'stroke-width': '2.5' })
      );
      const t = svgEl('text', { x, y: y + 4.2, 'text-anchor': 'middle', fill: '#FFFFFF', 'font-size': '11.5', 'font-weight': '700' });
      t.textContent = p.icon ? String(p.icon).slice(0, 2) : String(idx + 1);
      g.append(t);

      const pillW = Math.min(156, Math.max(64, [...String(p.label)].length * 11 + 18));
      const pillX = Math.max(8, Math.min(W - pillW - 8, x - pillW / 2));
      const pillY = y > 44 ? y - 36 : y + 20;
      g.append(svgEl('rect', { x: pillX, y: pillY, width: pillW, height: 22, rx: '11', fill: isSel ? '#1D1D1F' : 'rgba(255,255,255,0.92)' }));
      const lbl = svgEl('text', { x: pillX + pillW / 2, y: pillY + 14.5, 'text-anchor': 'middle', fill: isSel ? '#FFFFFF' : '#1D1D1F', 'font-size': '11', 'font-weight': '600' });
      lbl.textContent = String(p.label).slice(0, 13);
      g.append(lbl);

      g.addEventListener('click', () => {
        if (selectedVar) ctx.setState(selectedVar, p.label);
      });
      svg.append(g);
    });

    wrap.append(svg);
    const pills = el('div', 'oui-map-pills');
    pts.forEach((p, idx) => {
      const isSel = selectedLabel === p.label || (!selectedLabel && idx === 0);
      const b = el('button', 'oui-seg-btn' + (isSel ? ' is-active' : ''), `${idx + 1}. ${p.label}`);
      b.type = 'button';
      b.onclick = () => {
        if (selectedVar) ctx.setState(selectedVar, p.label);
      };
      pills.append(b);
    });
    wrap.append(pills);
    return wrap;
  }

  function renderSearchVisual(query, aspectRatio = 1.45, radius = 'lg') {
    const q = String(query || '').trim();
    const box = el('div', 'oui-visual-tile');
    const ar = Math.max(0.6, Math.min(3.2, num(aspectRatio) || 1.45));
    box.style.aspectRatio = String(ar);
    box.style.borderRadius = resolveRadius(radius) || '16px';
    let h = 0;
    for (let i = 0; i < q.length; i++) h = (h * 31 + q.charCodeAt(i)) >>> 0;
    const themes = [
      ['#E8F1EC', '#CFE3D8', '#2D5A43'],
      ['#EAF1FA', '#D3E3F8', '#0066CC'],
      ['#F6EFE4', '#EADBC3', '#8C5A2B'],
      ['#EFEBF8', '#DDD4F3', '#5B3FA8'],
    ];
    const [bg1, bg2, accent] = themes[h % themes.length];
    box.style.background = `linear-gradient(135deg, ${bg1}, ${bg2})`;
    const inner = el('div', 'oui-visual-caption');
    inner.style.color = accent;
    inner.append(iconSvg('sparkles', 'md', accent), el('strong', '', q));
    box.append(inner);
    return box;
  }

  // ==========================================================================
  // Main Reactive Evaluator & DOM Builder
  // ==========================================================================
  function renderIntelligentUi(uiPayload) {
    const container = el('section', 'oui-surface');
    const rawProgram =
      typeof uiPayload === 'string'
        ? uiPayload
        : typeof uiPayload?.program === 'string'
          ? uiPayload.program
          : '';
    if (!rawProgram.trim()) return container;

    const ast = parseProgram(rawProgram);
    const state = {};
    const initialState = {};
    const timers = new Map();

    const baseCtx = {
      getState: name => state[name],
      setState: (name, val) => {
        if (state[name] === val) return;
        state[name] = val;
        rerender();
      },
      resetVars: names => {
        const targets = names.length ? names : Object.keys(initialState);
        for (const k of targets) state[k] = structuredCloneSafe(initialState[k]);
        rerender();
      },
    };

    function structuredCloneSafe(v) {
      try {
        return JSON.parse(JSON.stringify(v));
      } catch {
        return v;
      }
    }

    function evalNode(node, locals = {}, visiting = new Set()) {
      if (!node) return null;
      switch (node.k) {
        case 'lit':
          return node.v;
        case 'arr':
          return node.items.map(it => evalNode(it, locals, visiting));
        case 'obj': {
          const o = {};
          for (const [k, v] of node.entries) o[k] = evalNode(v, locals, visiting);
          return o;
        }
        case 'ref': {
          const name = node.name;
          if (Object.prototype.hasOwnProperty.call(locals, name)) return locals[name];
          if (name.startsWith('$')) return Object.prototype.hasOwnProperty.call(state, name) ? state[name] : null;
          if (ast.defs.has(name) && !visiting.has(name)) {
            const nextVis = new Set(visiting);
            nextVis.add(name);
            return evalNode(ast.defs.get(name), locals, nextVis);
          }
          return null;
        }
        case 'mem': {
          const obj = evalNode(node.obj, locals, visiting);
          if (Array.isArray(obj)) return obj.map(it => it?.[node.prop]);
          return obj?.[node.prop] ?? null;
        }
        case 'idx': {
          const obj = evalNode(node.obj, locals, visiting);
          const idx = evalNode(node.idx, locals, visiting);
          return obj?.[idx] ?? null;
        }
        case 'un': {
          const x = evalNode(node.x, locals, visiting);
          return node.op === '!' ? !x : -num(x);
        }
        case 'tern':
          return evalNode(node.cond, locals, visiting)
            ? evalNode(node.yes, locals, visiting)
            : evalNode(node.no, locals, visiting);
        case 'bin': {
          if (node.op === '&&') return evalNode(node.l, locals, visiting) && evalNode(node.r, locals, visiting);
          if (node.op === '||') return evalNode(node.l, locals, visiting) || evalNode(node.r, locals, visiting);
          const l = evalNode(node.l, locals, visiting);
          const r = evalNode(node.r, locals, visiting);
          switch (node.op) {
            case '+':
              return typeof l === 'string' || typeof r === 'string'
                ? `${l ?? ''}${r ?? ''}`
                : roundTo(num(l) + num(r), 6);
            case '-': return roundTo(num(l) - num(r), 6);
            case '*': return roundTo(num(l) * num(r), 6);
            case '/': return num(r) === 0 ? 0 : roundTo(num(l) / num(r), 6);
            case '%': return num(r) === 0 ? 0 : num(l) % num(r);
            case '==': return l === r;
            case '!=': return l !== r;
            case '>': return num(l) > num(r);
            case '<': return num(l) < num(r);
            case '>=': return num(l) >= num(r);
            case '<=': return num(l) <= num(r);
            default: return null;
          }
        }
        case 'call':
          return evalCall(node, locals, visiting);
        default:
          return null;
      }
    }

    function makeActionRunner(actionAst, locals) {
      if (!actionAst) return null;
      return async () => {
        if (actionAst.k === 'call') {
          const nm = actionAst.name;
          if (nm === 'Action') {
            const steps = actionAst.args[0]?.k === 'arr' ? actionAst.args[0].items : actionAst.args;
            for (const step of steps) {
              const fn = makeActionRunner(step, locals);
              if (fn) await fn();
            }
            return;
          }
          if (nm === '@Set') {
            const target = actionAst.args[0]?.name;
            if (target?.startsWith('$')) {
              const nextVal = evalNode(actionAst.args[1], locals);
              baseCtx.setState(target, nextVal);
            }
            return;
          }
          if (nm === '@Reset') {
            const vars = actionAst.args.map(a => a?.name).filter(n => n?.startsWith('$'));
            baseCtx.resetVars(vars);
            return;
          }
          if (nm === '@CopyToClipboard') {
            const txt = evalNode(actionAst.args[0], locals);
            await copyText(txt);
            window.celebrateBear?.('celebrate', String(txt || '').slice(0, 24));
            return;
          }
          if (nm === '@ToAssistant') {
            const prompt = evalNode(actionAst.args[0], locals);
            sendPromptToChat(prompt, state);
            return;
          }
          if (nm === '@OpenUrl') {
            const url = String(evalNode(actionAst.args[0], locals) || '');
            if (/^https:\/\//i.test(url)) window.open(url, '_blank', 'noopener,noreferrer');
            return;
          }
        }
      };
    }

    function bindingVar(argAst) {
      return argAst?.k === 'ref' && argAst.name.startsWith('$') ? argAst.name : null;
    }

    function toDom(val) {
      if (val instanceof Node) return val;
      if (Array.isArray(val)) {
        const frag = document.createDocumentFragment();
        for (const item of val) frag.append(toDom(item));
        return frag;
      }
      if (val === null || val === undefined || val === false) return document.createTextNode('');
      return el('span', '', String(val));
    }

    function evalCall(node, locals, visiting) {
      const { name, args } = node;
      if (name === '@Each') {
        const arr = evalNode(args[0], locals, visiting);
        const varName = String(evalNode(args[1], locals, visiting) || 'item');
        if (!Array.isArray(arr) || !args[2]) return [];
        return arr.slice(0, 60).map((item, index) =>
          evalNode(args[2], { ...locals, [varName]: item, [`${varName}_index`]: index }, visiting)
        );
      }
      if (FUNCTIONS[name]) {
        const evaluated = args.map(a => evalNode(a, locals, visiting));
        return FUNCTIONS[name](...evaluated);
      }
      if (name.startsWith('@')) return null;
      return renderComponent(name, args, locals, visiting);
    }

    function renderComponent(name, args, locals, visiting) {
      const ev = idx => (idx < args.length ? evalNode(args[idx], locals, visiting) : undefined);

      switch (name) {
        case 'Col': {
          const box = el('div', 'oui-col');
          const gap = ev(1);
          const align = ev(2);
          if (gap !== undefined && gap !== null) box.style.gap = `${num(gap) * 4}px`;
          if (align) box.style.alignItems = align === 'start' ? 'flex-start' : align === 'end' ? 'flex-end' : align;
          box.append(toDom(ev(0)));
          return box;
        }
        case 'Row': {
          const box = el('div', 'oui-row');
          const gap = ev(1), align = ev(2), justify = ev(3), wrap = ev(4);
          if (gap !== undefined && gap !== null) box.style.gap = `${num(gap) * 4}px`;
          if (align) box.style.alignItems = align === 'start' ? 'flex-start' : align === 'end' ? 'flex-end' : align;
          if (justify) {
            box.style.justifyContent =
              justify === 'between' ? 'space-between' : justify === 'start' ? 'flex-start' : justify === 'end' ? 'flex-end' : justify;
          }
          if (wrap) box.style.flexWrap = 'wrap';
          box.append(toDom(ev(0)));
          return box;
        }
        case 'Grid': {
          const box = el('div', 'oui-grid');
          const cols = Math.max(1, Math.min(12, num(ev(1) ?? 2)));
          const minW = ev(2);
          const gap = ev(3);
          box.style.gridTemplateColumns = minW
            ? `repeat(auto-fit, minmax(min(100%, ${num(minW)}px), 1fr))`
            : `repeat(${cols}, minmax(0, 1fr))`;
          if (gap !== undefined && gap !== null) box.style.gap = `${num(gap) * 4}px`;
          box.append(toDom(ev(0)));
          return box;
        }
        case 'Box': {
          const box = el('div', 'oui-box');
          const dir = ev(1), gap = ev(2), pad = ev(3), bg = ev(4), rad = ev(5);
          const width = ev(7), height = ev(8), flex = ev(9), align = ev(10), justify = ev(11), wrap = ev(12);
          box.style.flexDirection = dir === 'row' ? 'row' : 'column';
          if (gap !== undefined && gap !== null) box.style.gap = `${num(gap) * 4}px`;
          if (pad !== undefined && pad !== null) box.style.padding = `${num(pad) * 4}px`;
          const bgCol = resolveColor(bg, true);
          if (bgCol) box.style.background = bgCol;
          const rVal = resolveRadius(rad);
          if (rVal) box.style.borderRadius = rVal;
          const wVal = resolveLength(width);
          if (wVal) box.style.width = wVal;
          const hVal = resolveLength(height);
          if (hVal) box.style.height = hVal;
          if (typeof flex === 'number') box.style.flex = String(Math.max(0, flex));
          if (align) box.style.alignItems = align === 'start' ? 'flex-start' : align === 'end' ? 'flex-end' : align;
          if (justify) box.style.justifyContent = justify === 'between' ? 'space-between' : justify;
          if (wrap) box.style.flexWrap = 'wrap';
          box.append(toDom(ev(0)));
          return box;
        }
        case 'Card': {
          const variant = ev(1) || 'soft';
          const card = el('div', `oui-card oui-card-${variant}`);
          const gap = ev(2), pad = ev(3);
          if (gap !== undefined && gap !== null) card.style.gap = `${num(gap) * 4}px`;
          if (pad !== undefined && pad !== null) card.style.padding = `${num(pad) * 4}px`;
          card.append(toDom(ev(0)));
          return card;
        }
        case 'Carousel': {
          const strip = el('div', 'oui-carousel');
          const itemW = num(ev(1) || 236);
          const gap = ev(2);
          if (gap !== undefined && gap !== null) strip.style.gap = `${num(gap) * 4}px`;
          const kids = ev(0);
          for (const child of Array.isArray(kids) ? kids : [kids]) {
            const slot = el('div', 'oui-carousel-item');
            slot.style.flex = `0 0 min(82vw, ${itemW}px)`;
            slot.append(toDom(child));
            strip.append(slot);
          }
          return strip;
        }
        case 'Popover': {
          const det = el('details', 'oui-popover');
          const sum = el('summary', 'oui-popover-trigger');
          sum.append(toDom(ev(0)));
          const panel = el('div', 'oui-popover-panel');
          panel.append(toDom(ev(1)));
          det.append(sum, panel);
          return det;
        }
        case 'Divider':
          return el('hr', 'oui-divider');
        case 'Spacer':
          return el('span', 'oui-spacer');
        case 'Title': {
          const size = ev(1) || 'md';
          const h = el('div', `oui-title oui-title-${size}`, String(ev(0) ?? ''));
          const col = resolveColor(ev(2));
          if (col) h.style.color = col;
          return h;
        }
        case 'Text': {
          const content = ev(0);
          const size = ev(1) || 'md';
          const color = resolveColor(ev(2));
          const weight = ev(3);
          const italic = ev(4);
          const strike = ev(5);
          const tabular = ev(6);
          const p = el('div', `oui-text oui-text-${size}`);
          if (color) p.style.color = color;
          if (weight === 'semibold') p.style.fontWeight = '640';
          else if (weight === 'medium') p.style.fontWeight = '540';
          if (italic) p.style.fontStyle = 'italic';
          if (strike) p.style.textDecoration = 'line-through';
          if (tabular) p.style.fontVariantNumeric = 'tabular-nums';
          if (Array.isArray(content)) {
            p.classList.add('oui-text-inline');
            for (const part of content) {
              if (typeof part === 'string') appendRichInline(p, part);
              else p.append(toDom(part));
            }
          } else {
            appendRichInline(p, content);
          }
          return p;
        }
        case 'Caption': {
          const c = el('span', 'oui-caption', String(ev(0) ?? ''));
          const col = resolveColor(ev(1));
          if (col) c.style.color = col;
          return c;
        }
        case 'Label':
          return el('span', 'oui-label', String(ev(0) ?? ''));
        case 'Badge': {
          const tone = ev(1) || 'neutral';
          const b = el('span', `oui-badge oui-badge-${tone}`);
          const ic = ev(2);
          if (ic) b.append(iconSvg(ic, 'sm'));
          b.append(el('span', '', String(ev(0) ?? '')));
          return b;
        }
        case 'Link': {
          const text = String(ev(0) ?? '');
          const url = String(ev(1) ?? '');
          if (!/^https:\/\//i.test(url)) return el('span', 'oui-caption', text);
          const a = el('a', 'oui-link', text);
          a.href = url;
          a.target = '_blank';
          a.rel = 'noopener noreferrer';
          return a;
        }
        case 'Icon':
          return iconSvg(ev(0), ev(1) || 'md', ev(2));
        case 'List': {
          const items = Array.isArray(ev(0)) ? ev(0) : [];
          const marker = ev(1) || 'bullet';
          const timeline = Boolean(ev(2));
          const list = el('div', `oui-list oui-list-${marker}` + (timeline ? ' is-timeline' : ''));
          items.forEach((item, idx) => {
            if (item instanceof Node) {
              list.append(item);
            } else {
              const row = el('div', 'oui-list-item');
              const mk = el('span', 'oui-list-marker', marker === 'number' ? `${idx + 1}` : marker === 'none' ? '' : '•');
              const body = el('div', 'oui-list-body');
              appendRichInline(body, item);
              row.append(mk, body);
              list.append(row);
            }
          });
          return list;
        }
        case 'ListItem': {
          const row = el('div', 'oui-list-item');
          const markerText = ev(2);
          const mk = el('span', 'oui-list-marker' + (markerText ? ' has-tag' : ''), markerText ? String(markerText) : '•');
          const body = el('div', 'oui-list-body');
          body.append(el('strong', 'oui-list-title', String(ev(0) ?? '')));
          const desc = ev(1);
          if (desc) {
            const p = el('div', 'oui-list-desc');
            appendRichInline(p, desc);
            body.append(p);
          }
          if (args[3]) body.append(toDom(ev(3)));
          row.append(mk, body);
          return row;
        }
        case 'Markdown': {
          const box = el('div', 'oui-markdown');
          const lines = String(ev(0) ?? '').split(/\r?\n/);
          for (const line of lines) {
            const t = line.trim();
            if (!t) continue;
            if (t.startsWith('### ')) box.append(el('div', 'oui-title oui-title-sm', t.slice(4)));
            else if (t.startsWith('## ')) box.append(el('div', 'oui-title oui-title-md', t.slice(3)));
            else if (t.startsWith('- ') || t.startsWith('* ')) {
              const li = el('div', 'oui-md-bullet');
              appendRichInline(li, t.slice(2));
              box.append(li);
            } else {
              const p = el('p', 'oui-text oui-text-sm');
              appendRichInline(p, t);
              box.append(p);
            }
          }
          return box;
        }
        case 'Quote': {
          const q = el('blockquote', 'oui-quote');
          const p = el('p', '');
          appendRichInline(p, ev(0));
          q.append(p);
          const cite = ev(1);
          if (cite) q.append(el('cite', '', String(cite)));
          return q;
        }
        case 'Code': {
          const codeText = String(ev(0) ?? '');
          const wrap = el('div', 'oui-code-wrap');
          const pre = el('pre', 'oui-code', codeText);
          const copyBtn = el('button', 'oui-btn oui-btn-soft oui-btn-sm', '复制');
          copyBtn.type = 'button';
          copyBtn.onclick = async () => {
            await copyText(codeText);
            copyBtn.textContent = '已复制';
            setTimeout(() => { copyBtn.textContent = '复制'; }, 1400);
          };
          wrap.append(copyBtn, pre);
          return wrap;
        }
        case 'Table': {
          const cols = Array.isArray(ev(0)) ? ev(0) : [];
          const rows = Array.isArray(ev(1)) ? ev(1) : [];
          const wrap = el('div', 'oui-table-wrap');
          const tbl = el('table', 'oui-table');
          if (cols.length) {
            const thead = tbl.createTHead();
            const tr = thead.insertRow();
            cols.forEach(c => tr.append(el('th', '', String(c ?? ''))));
          }
          const tbody = tbl.createTBody();
          for (const r of rows) {
            if (!Array.isArray(r)) continue;
            const tr = tbody.insertRow();
            r.forEach(cell => {
              const td = el('td', typeof cell === 'number' || /^[¥$€£+-]?\d/.test(String(cell ?? '')) ? 'is-num' : '');
              if (cell instanceof Node) td.append(cell);
              else appendRichInline(td, cell);
              tr.append(td);
            });
          }
          wrap.append(tbl);
          return wrap;
        }
        case 'Button': {
          const label = String(ev(0) ?? '');
          const runner = makeActionRunner(args[1], locals);
          const variant = ev(2) || 'solid';
          const color = ev(3) || 'primary';
          const size = ev(4) || 'md';
          const ic = ev(5);
          const disabled = Boolean(ev(6));
          const block = Boolean(ev(7));
          const btn = el('button', `oui-btn oui-btn-${variant} oui-btn-${color} oui-btn-${size}` + (block ? ' is-block' : ''));
          btn.type = 'button';
          btn.disabled = disabled;
          if (ic) btn.append(iconSvg(ic, 'sm'));
          const span = el('span', '', label);
          btn.append(span);
          btn.onclick = async () => {
            if (args[1]?.name === '@CopyToClipboard') {
              await runner?.();
              const orig = span.textContent;
              span.textContent = document.documentElement.lang === 'en' ? 'Copied' : '已复制';
              setTimeout(() => { span.textContent = orig; }, 1400);
            } else if (runner) {
              await runner();
            } else {
              sendPromptToChat(label, state);
            }
          };
          return btn;
        }
        case 'IconButton': {
          const ic = ev(0) || 'plus';
          const runner = makeActionRunner(args[1], locals);
          const label = String(ev(2) || ic);
          const variant = ev(3) || 'soft';
          const btn = el('button', `oui-icon-btn oui-btn-${variant}`);
          btn.type = 'button';
          btn.setAttribute('aria-label', label);
          btn.title = label;
          btn.append(iconSvg(ic, 'sm'));
          btn.onclick = () => runner?.();
          return btn;
        }
        case 'Pressable': {
          const runner = makeActionRunner(args[1], locals);
          const selected = Boolean(ev(2));
          const pad = ev(3);
          const bg = resolveColor(ev(4), true);
          const rad = resolveRadius(ev(5));
          const btn = el('button', 'oui-pressable' + (selected ? ' is-selected' : ''));
          btn.type = 'button';
          if (pad !== undefined && pad !== null) btn.style.padding = `${num(pad) * 4}px`;
          if (bg) btn.style.background = bg;
          if (rad) btn.style.borderRadius = rad;
          btn.append(toDom(ev(0)));
          btn.onclick = () => runner?.();
          return btn;
        }
        case 'Slider': {
          const bVar = bindingVar(args[0]);
          const min = num(ev(1) ?? 0);
          const max = num(ev(2) ?? 100);
          const step = num(ev(3) || 1);
          const label = ev(4);
          const unit = String(ev(5) ?? '');
          const curVal = num(bVar ? state[bVar] : ev(0));
          const wrap = el('label', 'oui-slider-field');
          if (bVar) wrap.dataset.ouiVar = bVar;
          const top = el('div', 'oui-slider-head');
          const valNode = el('strong', 'oui-slider-val', unit === '$' || unit === '¥' ? `${unit}${curVal}` : `${curVal}${unit}`);
          top.append(el('span', 'oui-label', String(label ?? '')), valNode);
          const input = el('input', 'oui-slider');
          input.type = 'range';
          input.min = String(min);
          input.max = String(max);
          input.step = String(step);
          input.value = String(curVal);
          const syncPct = v => {
            const pct = max > min ? ((v - min) / (max - min)) * 100 : 0;
            input.style.setProperty('--oui-pct', `${Math.max(0, Math.min(100, pct))}%`);
          };
          syncPct(curVal);
          input.oninput = () => {
            const v = Number(input.value);
            syncPct(v);
            if (bVar) baseCtx.setState(bVar, v);
          };
          wrap.append(top, input);
          return wrap;
        }
        case 'SegmentedControl': {
          const bVar = bindingVar(args[0]);
          const cur = bVar ? state[bVar] : ev(0);
          const opts = Array.isArray(ev(1)) ? ev(1) : [];
          const seg = el('div', 'oui-segmented');
          seg.setAttribute('role', 'tablist');
          for (const opt of opts) {
            const val = typeof opt === 'object' && opt ? opt.value : opt;
            const lbl = typeof opt === 'object' && opt ? opt.label : opt;
            const active = cur === val;
            const btn = el('button', 'oui-seg-btn' + (active ? ' is-active' : ''), String(lbl ?? ''));
            btn.type = 'button';
            btn.setAttribute('role', 'tab');
            btn.setAttribute('aria-selected', String(active));
            btn.onclick = () => {
              if (bVar) baseCtx.setState(bVar, val);
            };
            seg.append(btn);
          }
          return seg;
        }
        case 'RadioGroup': {
          const bVar = bindingVar(args[0]);
          const cur = bVar ? state[bVar] : ev(0);
          const opts = Array.isArray(ev(1)) ? ev(1) : [];
          const groupLabel = ev(2);
          const variant = ev(3) || 'pills';
          const wrap = el('div', 'oui-field');
          if (groupLabel) wrap.append(el('span', 'oui-label', String(groupLabel)));
          const box = el('div', variant === 'cards' ? 'oui-radio-cards' : 'oui-segmented');
          for (const opt of opts) {
            const val = typeof opt === 'object' && opt ? opt.value : opt;
            const lbl = typeof opt === 'object' && opt ? opt.label : opt;
            const desc = typeof opt === 'object' && opt ? opt.description : '';
            const active = cur === val;
            const btn = el('button', (variant === 'cards' ? 'oui-pressable' : 'oui-seg-btn') + (active ? ' is-active is-selected' : ''));
            btn.type = 'button';
            btn.append(el('strong', '', String(lbl ?? '')));
            if (desc) btn.append(el('span', 'oui-caption', String(desc)));
            btn.onclick = () => {
              if (bVar) baseCtx.setState(bVar, val);
            };
            box.append(btn);
          }
          wrap.append(box);
          return wrap;
        }
        case 'Checkbox': {
          const bVar = bindingVar(args[0]);
          const checked = Boolean(bVar ? state[bVar] : ev(0));
          const text = String(ev(1) ?? '');
          const strike = Boolean(ev(2));
          const lbl = el('label', 'oui-checkbox' + (checked && strike ? ' is-done' : ''));
          const inp = el('input');
          inp.type = 'checkbox';
          inp.checked = checked;
          inp.onchange = () => {
            if (bVar) baseCtx.setState(bVar, inp.checked);
          };
          lbl.append(inp, el('span', '', text));
          return lbl;
        }
        case 'Input': {
          const bVar = bindingVar(args[0]);
          const cur = bVar ? state[bVar] : ev(0);
          const label = ev(1);
          const type = ev(2) === 'number' ? 'number' : 'text';
          const ph = ev(3);
          const wrap = el('label', 'oui-field');
          if (label) wrap.append(el('span', 'oui-label', String(label)));
          const inp = el('input', 'oui-input');
          if (bVar) inp.dataset.ouiFocus = bVar;
          inp.type = type;
          if (ph) inp.placeholder = String(ph);
          inp.value = cur === null || cur === undefined ? '' : String(cur);
          inp.oninput = () => {
            if (!bVar) return;
            const nextVal = type === 'number' ? (inp.value === '' ? 0 : Number(inp.value)) : inp.value;
            baseCtx.setState(bVar, nextVal);
          };
          wrap.append(inp);
          return wrap;
        }
        case 'TextArea': {
          const bVar = bindingVar(args[0]);
          const cur = bVar ? state[bVar] : ev(0);
          const label = ev(1);
          const ph = ev(2);
          const rows = Math.max(2, Math.min(12, num(ev(3) || 3)));
          const wrap = el('label', 'oui-field');
          if (label) wrap.append(el('span', 'oui-label', String(label)));
          const ta = el('textarea', 'oui-textarea');
          if (bVar) ta.dataset.ouiFocus = bVar;
          ta.rows = rows;
          if (ph) ta.placeholder = String(ph);
          ta.value = cur === null || cur === undefined ? '' : String(cur);
          ta.oninput = () => {
            if (bVar) baseCtx.setState(bVar, ta.value);
          };
          wrap.append(ta);
          return wrap;
        }
        case 'Select': {
          const bVar = bindingVar(args[0]);
          const cur = bVar ? state[bVar] : ev(0);
          const opts = Array.isArray(ev(1)) ? ev(1) : [];
          const label = ev(2);
          const wrap = el('label', 'oui-field');
          if (label) wrap.append(el('span', 'oui-label', String(label)));
          const sel = el('select', 'oui-select');
          for (const opt of opts) {
            const val = typeof opt === 'object' && opt ? opt.value : opt;
            const lbl = typeof opt === 'object' && opt ? opt.label : opt;
            const o = el('option', '', String(lbl ?? ''));
            o.value = String(val ?? '');
            if (String(cur) === String(val)) o.selected = true;
            sel.append(o);
          }
          sel.onchange = () => {
            if (bVar) baseCtx.setState(bVar, sel.value);
          };
          wrap.append(sel);
          return wrap;
        }
        case 'DatePicker': {
          const bVar = bindingVar(args[0]);
          const cur = bVar ? state[bVar] : ev(0);
          const label = ev(1);
          const wrap = el('label', 'oui-field');
          if (label) wrap.append(el('span', 'oui-label', String(label)));
          const inp = el('input', 'oui-input');
          inp.type = 'date';
          inp.value = String(cur || '');
          inp.onchange = () => {
            if (bVar) baseCtx.setState(bVar, inp.value);
          };
          wrap.append(inp);
          return wrap;
        }
        case 'Timer': {
          const bVar = bindingVar(args[0]) || '$__timer';
          const secs = Math.max(0, Math.floor(num(state[bVar] ?? ev(0) ?? 60)));
          const label = ev(1) || (document.documentElement.lang === 'en' ? 'Timer' : '计时');
          const mm = String(Math.floor(secs / 60)).padStart(2, '0');
          const ss = String(secs % 60).padStart(2, '0');
          const card = el('div', 'oui-timer');
          const running = timers.has(bVar);
          const toggle = el('button', 'oui-btn oui-btn-solid oui-btn-primary oui-btn-sm', running ? '暂停' : '开始');
          toggle.type = 'button';
          toggle.onclick = () => {
            if (timers.has(bVar)) {
              clearInterval(timers.get(bVar));
              timers.delete(bVar);
              rerender();
            } else {
              const id = setInterval(() => {
                if (!container.isConnected) {
                  clearInterval(id);
                  timers.delete(bVar);
                  return;
                }
                const nextS = Math.max(0, Math.floor(num(state[bVar])) - 1);
                state[bVar] = nextS;
                if (nextS === 0) {
                  clearInterval(id);
                  timers.delete(bVar);
                }
                rerender();
              }, 1000);
              timers.set(bVar, id);
              rerender();
            }
          };
          card.append(el('span', 'oui-label', String(label)), el('strong', 'oui-timer-digits', `${mm}:${ss}`), toggle);
          return card;
        }
        case 'Form': {
          const f = el('div', 'oui-col');
          f.append(toDom(ev(0)));
          return f;
        }
        case 'Chart':
          return renderChart(ev(0), ev(1), ev(2), ev(3), ev(4), ev(5), ev(6));
        case 'MapMarker':
          return {
            __marker: true,
            label: String(ev(0) ?? 'Stop'),
            lat: num(ev(1)),
            lng: num(ev(2)),
            category: ev(3) ? String(ev(3)) : '',
            icon: ev(4) ? String(ev(4)) : '',
          };
        case 'Map':
          return renderMap(ev(0), ev(1) !== false, bindingVar(args[2]), ev(3), baseCtx);
        case 'SearchImage':
          return renderSearchVisual(ev(0), ev(1), ev(2));
        case 'Image': {
          const src = String(ev(0) ?? '');
          const alt = String(ev(1) ?? '');
          if (!/^https:\/\//i.test(src) && !src.startsWith('data:image/')) {
            return renderSearchVisual(alt || 'Preview', ev(2), ev(3));
          }
          const img = el('img', 'oui-image');
          img.src = src;
          img.alt = alt;
          const r = resolveRadius(ev(3));
          if (r) img.style.borderRadius = r;
          return img;
        }
        case 'Flashcard': {
          const card = el('button', 'oui-flashcard');
          card.type = 'button';
          let flipped = false;
          const front = ev(0), back = ev(1), hint = ev(2);
          const paint = () => {
            card.replaceChildren();
            card.classList.toggle('is-flipped', flipped);
            card.append(
              el('span', 'oui-caption', flipped ? '答案 / 背面' : (hint ? String(hint) : '轻点翻面')),
              el('div', 'oui-flashcard-body')
            );
            card.lastChild.append(toDom(flipped ? back : front));
          };
          card.onclick = () => {
            flipped = !flipped;
            paint();
          };
          paint();
          return card;
        }
        case 'Celebration': {
          if (Boolean(ev(0)) && !container.dataset.celebrated) {
            container.dataset.celebrated = '1';
            window.celebrateBear?.('celebrate', '');
          }
          return document.createTextNode('');
        }
        case 'Svg': {
          const svg = svgEl('svg', {
            viewBox: String(ev(1) || '0 0 240 120'),
            role: 'img',
            'aria-label': String(ev(2) || 'Diagram'),
            class: 'oui-drawing',
          });
          const w = resolveLength(ev(3)), h = resolveLength(ev(4));
          if (w) svg.style.width = w;
          if (h) svg.style.height = h;
          const shapes = ev(0);
          for (const s of Array.isArray(shapes) ? shapes : [shapes]) {
            if (s instanceof SVGElement) svg.append(s);
          }
          return svg;
        }
        case 'G': {
          const g = svgEl('g', { transform: ev(1) || '', opacity: ev(2) ?? '' });
          const shapes = ev(0);
          for (const s of Array.isArray(shapes) ? shapes : [shapes]) {
            if (s instanceof SVGElement) g.append(s);
          }
          return g;
        }
        case 'Circle':
          return svgEl('circle', {
            cx: num(ev(0)),
            cy: num(ev(1)),
            r: num(ev(2)),
            fill: resolveColor(ev(3)) || (ev(4) ? 'none' : '#1D1D1F'),
            stroke: resolveColor(ev(4)),
            'stroke-width': ev(5) ?? '',
            opacity: ev(6) ?? '',
          });
        case 'Ellipse':
          return svgEl('ellipse', {
            cx: num(ev(0)),
            cy: num(ev(1)),
            rx: num(ev(2)),
            ry: num(ev(3)),
            fill: resolveColor(ev(4)) || (ev(5) ? 'none' : '#1D1D1F'),
            stroke: resolveColor(ev(5)),
            'stroke-width': ev(6) ?? '',
            opacity: ev(7) ?? '',
          });
        case 'Rect':
          return svgEl('rect', {
            x: num(ev(0)),
            y: num(ev(1)),
            width: num(ev(2)),
            height: num(ev(3)),
            fill: resolveColor(ev(4)) || (ev(5) ? 'none' : '#1D1D1F'),
            stroke: resolveColor(ev(5)),
            'stroke-width': ev(6) ?? '',
            opacity: ev(7) ?? '',
            rx: ev(8) ?? '',
          });
        case 'Line':
          return svgEl('line', {
            x1: num(ev(0)),
            y1: num(ev(1)),
            x2: num(ev(2)),
            y2: num(ev(3)),
            stroke: resolveColor(ev(4)) || '#1D1D1F',
            'stroke-width': ev(5) ?? 2,
            opacity: ev(6) ?? '',
          });
        case 'Path':
          return svgEl('path', {
            d: String(ev(0) || ''),
            fill: resolveColor(ev(1)) || 'none',
            stroke: resolveColor(ev(2)) || (ev(1) ? '' : '#1D1D1F'),
            'stroke-width': ev(3) ?? '',
            opacity: ev(4) ?? '',
          });
        case 'Polyline':
        case 'Polygon':
          return svgEl(name.toLowerCase(), {
            points: String(ev(0) || ''),
            fill: resolveColor(ev(1)) || (name === 'Polygon' && !ev(2) ? '#1D1D1F' : 'none'),
            stroke: resolveColor(ev(2)),
            'stroke-width': ev(3) ?? '',
            opacity: ev(4) ?? '',
          });
        case 'SvgText': {
          const t = svgEl('text', {
            x: num(ev(0) !== undefined ? ev(1) : 0),
            y: num(ev(2)),
            'font-size': ev(3) ?? 12,
            fill: resolveColor(ev(4)) || '#1D1D1F',
            'text-anchor': ev(5) || 'start',
            'font-weight': ev(6) === 'semibold' ? '600' : ev(6) === 'medium' ? '500' : '400',
          });
          t.textContent = String(ev(0) ?? '');
          return t;
        }
        default: {
          const fallback = el('div', 'oui-col');
          if (args.length) fallback.append(toDom(ev(0)));
          return fallback;
        }
      }
    }

    for (const [k, expr] of ast.stateDecls.entries()) {
      const val = evalNode(expr);
      state[k] = val;
      initialState[k] = structuredCloneSafe(val);
    }

    function rerender() {
      const activeEl = document.activeElement;
      const focusKey = activeEl?.dataset?.ouiFocus;
      const selStart = focusKey && typeof activeEl.selectionStart === 'number' ? activeEl.selectionStart : null;
      const sliderVar = activeEl?.closest?.('[data-oui-var]')?.dataset?.ouiVar;

      const rootAst = ast.defs.get('root');
      if (!rootAst) return;
      const built = toDom(evalNode(rootAst));
      container.replaceChildren(built);

      if (focusKey) {
        const nextInp = container.querySelector(`[data-oui-focus="${CSS.escape(focusKey)}"]`);
        if (nextInp) {
          nextInp.focus({ preventScroll: true });
          if (selStart !== null) {
            try { nextInp.setSelectionRange(selStart, selStart); } catch {}
          }
        }
      } else if (sliderVar) {
        const nextSlider = container.querySelector(`[data-oui-var="${CSS.escape(sliderVar)}"] input[type="range"]`);
        nextSlider?.focus({ preventScroll: true });
      }
    }

    rerender();
    return container;
  }

  window.renderIntelligentUi = renderIntelligentUi;
})();
