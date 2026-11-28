/* Aria LX Music Custom Source JS Execution Sandbox (window.lx / globalThis.lx compatibility layer) */
(() => {
  const EVENT_NAMES = {
    request: 'request',
    inited: 'inited',
    updateAlert: 'updateAlert',
  };

  /* ---- Pure JS UTF-8 / Hex / Base64 Buffer helpers ---- */
  const te = new TextEncoder();
  const td = new TextDecoder('utf-8', { fatal: false });

  function isByteArray(val) {
    if (!val || typeof val !== 'object') return false;
    if (val instanceof Uint8Array) return true;
    return ArrayBuffer.isView(val) && Object.prototype.toString.call(val) === '[object Uint8Array]';
  }

  function toUint8Array(val) {
    if (val instanceof Uint8Array) return val;
    if (isByteArray(val)) return new Uint8Array(val.buffer, val.byteOffset, val.byteLength);
    return new Uint8Array(val);
  }

  function wrapBuf(uint8) {
    const out = toUint8Array(uint8);
    if (!Object.prototype.hasOwnProperty.call(out, 'toString') || out.toString === Uint8Array.prototype.toString) {
      Object.defineProperty(out, 'toString', {
        value: function (fmt) {
          return fmt ? bufToString(this, fmt) : bufToString(this, 'utf8');
        },
        configurable: true,
      });
    }
    return out;
  }

  function bufFrom(data, encoding = 'utf8') {
    if (isByteArray(data)) return wrapBuf(new Uint8Array(toUint8Array(data)));
    if (Array.isArray(data)) return wrapBuf(new Uint8Array(data));
    if (typeof data !== 'string') return wrapBuf(te.encode(String(data ?? '')));
    const enc = String(encoding || 'utf8').toLowerCase();
    if (enc === 'hex') {
      const clean = data.replace(/[^0-9a-fA-F]/g, '');
      const out = new Uint8Array(Math.floor(clean.length / 2));
      for (let i = 0; i < out.length; i++) {
        out[i] = parseInt(clean.slice(i * 2, i * 2 + 2), 16);
      }
      return wrapBuf(out);
    }
    if (enc === 'base64') {
      const bin = atob(data);
      const out = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
      return wrapBuf(out);
    }
    if (enc === 'binary' || enc === 'latin1') {
      const out = new Uint8Array(data.length);
      for (let i = 0; i < data.length; i++) out[i] = data.charCodeAt(i) & 0xff;
      return wrapBuf(out);
    }
    return wrapBuf(te.encode(data));
  }

  function bufToString(buf, format = 'utf8') {
    const bytes = isByteArray(buf) ? toUint8Array(buf) : bufFrom(buf);
    const fmt = String(format || 'utf8').toLowerCase();
    if (fmt === 'hex') {
      let s = '';
      for (let i = 0; i < bytes.length; i++) {
        s += bytes[i].toString(16).padStart(2, '0');
      }
      return s;
    }
    if (fmt === 'base64') {
      let bin = '';
      for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
      return btoa(bin);
    }
    if (fmt === 'binary' || fmt === 'latin1') {
      let bin = '';
      for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
      return bin;
    }
    return td.decode(bytes);
  }

  /* ---- Pure JS RFC 1321 MD5 ---- */
  function md5(input) {
    const bytes = isByteArray(input) ? toUint8Array(input) : te.encode(String(input ?? ''));
    const len = bytes.length;
    const wordsLen = (((len + 8) >>> 6) + 1) << 4;
    const words = new Uint32Array(wordsLen);
    for (let i = 0; i < len; i++) {
      words[i >>> 2] |= bytes[i] << ((i % 4) * 8);
    }
    words[len >>> 2] |= 0x80 << ((len % 4) * 8);
    words[wordsLen - 2] = (len * 8) >>> 0;
    words[wordsLen - 1] = Math.floor((len * 8) / 0x100000000);

    const S = [
      7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
      5,  9, 14, 20, 5,  9, 14, 20, 5,  9, 14, 20, 5,  9, 14, 20,
      4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
      6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K = new Uint32Array(64);
    for (let i = 0; i < 64; i++) {
      K[i] = Math.floor(Math.abs(Math.sin(i + 1)) * 0x100000000) >>> 0;
    }

    let a0 = 0x67452301;
    let b0 = 0xefcdab89;
    let c0 = 0x98badcfe;
    let d0 = 0x10325476;

    for (let i = 0; i < wordsLen; i += 16) {
      let A = a0, B = b0, C = c0, D = d0;
      for (let j = 0; j < 64; j++) {
        let F, g;
        if (j < 16) {
          F = (B & C) | (~B & D);
          g = j;
        } else if (j < 32) {
          F = (D & B) | (~D & C);
          g = (5 * j + 1) % 16;
        } else if (j < 48) {
          F = B ^ C ^ D;
          g = (3 * j + 5) % 16;
        } else {
          F = C ^ (B | ~D);
          g = (7 * j) % 16;
        }
        const tmp = D;
        D = C;
        C = B;
        const sum = (A + F + K[j] + words[i + g]) >>> 0;
        const rot = S[j];
        B = (B + ((sum << rot) | (sum >>> (32 - rot)))) >>> 0;
        A = tmp;
      }
      a0 = (a0 + A) >>> 0;
      b0 = (b0 + B) >>> 0;
      c0 = (c0 + C) >>> 0;
      d0 = (d0 + D) >>> 0;
    }

    const out = new Uint8Array(16);
    [a0, b0, c0, d0].forEach((v, idx) => {
      out[idx * 4] = v & 0xff;
      out[idx * 4 + 1] = (v >>> 8) & 0xff;
      out[idx * 4 + 2] = (v >>> 16) & 0xff;
      out[idx * 4 + 3] = (v >>> 24) & 0xff;
    });
    return bufToString(out, 'hex');
  }

  /* ---- Pure JS AES-128/192/256 CBC & ECB (PKCS7) ---- */
  const SBOX = new Uint8Array([
    0x63,0x7c,0x77,0x7b,0xf2,0x6b,0x6f,0xc5,0x30,0x01,0x67,0x2b,0xfe,0xd7,0xab,0x76,
    0xca,0x82,0xc9,0x7d,0xfa,0x59,0x47,0xf0,0xad,0xd4,0xa2,0xaf,0x9c,0xa4,0x72,0xc0,
    0xb7,0xfd,0x93,0x26,0x36,0x3f,0xf7,0xcc,0x34,0xa5,0xe5,0xf1,0x71,0xd8,0x31,0x15,
    0x04,0xc7,0x23,0xc3,0x18,0x96,0x05,0x9a,0x07,0x12,0x80,0xe2,0xeb,0x27,0xb2,0x75,
    0x09,0x83,0x2c,0x1a,0x1b,0x6e,0x5a,0xa0,0x52,0x3b,0xd6,0xb3,0x29,0xe3,0x2f,0x84,
    0x53,0xd1,0x00,0xed,0x20,0xfc,0xb1,0x5b,0x6a,0xcb,0xbe,0x39,0x4a,0x4c,0x58,0xcf,
    0xd0,0xef,0xaa,0xfb,0x43,0x4d,0x33,0x85,0x45,0xf9,0x02,0x7f,0x50,0x3c,0x9f,0xa8,
    0x51,0xa3,0x40,0x8f,0x92,0x9d,0x38,0xf5,0xbc,0xb6,0xda,0x21,0x10,0xff,0xf3,0xd2,
    0xcd,0x0c,0x13,0xec,0x5f,0x97,0x44,0x17,0xc4,0xa7,0x7e,0x3d,0x64,0x5d,0x19,0x73,
    0x60,0x81,0x4f,0xdc,0x22,0x2a,0x90,0x88,0x46,0xee,0xb8,0x14,0xde,0x5e,0x0b,0xdb,
    0xe0,0x32,0x3a,0x0a,0x49,0x06,0x24,0x5c,0xc2,0xd3,0xac,0x62,0x91,0x95,0xe4,0x79,
    0xe7,0xc8,0x37,0x6d,0x8d,0xd5,0x4e,0xa9,0x6c,0x56,0xf4,0xea,0x65,0x7a,0xae,0x08,
    0xba,0x78,0x25,0x2e,0x1c,0xa6,0xb4,0xc6,0xe8,0xdd,0x74,0x1f,0x4b,0xbd,0x8b,0x8a,
    0x70,0x3e,0xb5,0x66,0x48,0x03,0xf6,0x0e,0x61,0x35,0x57,0xb9,0x86,0xc1,0x1d,0x9e,
    0xe1,0xf8,0x98,0x11,0x69,0xd9,0x8e,0x94,0x9b,0x1e,0x87,0xe9,0xce,0x55,0x28,0xdf,
    0x8c,0xa1,0x89,0x0d,0xbf,0xe6,0x42,0x68,0x41,0x99,0x2d,0x0f,0xb0,0x54,0xbb,0x16,
  ]);
  const RCON = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];

  function xtime(a) {
    return ((a << 1) ^ ((a & 0x80) ? 0x1b : 0)) & 0xff;
  }

  function expandKey(keyBytes) {
    const nk = keyBytes.length / 4;
    const nr = nk + 6;
    const w = new Uint8Array(16 * (nr + 1));
    w.set(keyBytes);
    for (let i = nk; i < 4 * (nr + 1); i++) {
      let t0 = w[(i - 1) * 4];
      let t1 = w[(i - 1) * 4 + 1];
      let t2 = w[(i - 1) * 4 + 2];
      let t3 = w[(i - 1) * 4 + 3];
      if (i % nk === 0) {
        const tmp = SBOX[t0];
        t0 = SBOX[t1] ^ RCON[i / nk - 1];
        t1 = SBOX[t2];
        t2 = SBOX[t3];
        t3 = tmp;
      } else if (nk > 6 && i % nk === 4) {
        t0 = SBOX[t0]; t1 = SBOX[t1]; t2 = SBOX[t2]; t3 = SBOX[t3];
      }
      w[i * 4]     = w[(i - nk) * 4]     ^ t0;
      w[i * 4 + 1] = w[(i - nk) * 4 + 1] ^ t1;
      w[i * 4 + 2] = w[(i - nk) * 4 + 2] ^ t2;
      w[i * 4 + 3] = w[(i - nk) * 4 + 3] ^ t3;
    }
    return { w, nr };
  }

  function aesBlock(block, w, nr) {
    const s = new Uint8Array(16);
    for (let i = 0; i < 16; i++) s[i] = block[i] ^ w[i];
    for (let round = 1; round <= nr; round++) {
      for (let i = 0; i < 16; i++) s[i] = SBOX[s[i]];
      let t = s[1]; s[1] = s[5]; s[5] = s[9]; s[9] = s[13]; s[13] = t;
      t = s[2]; s[2] = s[10]; s[10] = t; t = s[6]; s[6] = s[14]; s[14] = t;
      t = s[15]; s[15] = s[11]; s[11] = s[7]; s[7] = s[3]; s[3] = t;
      if (round < nr) {
        for (let c = 0; c < 4; c++) {
          const idx = c * 4;
          const a0 = s[idx], a1 = s[idx + 1], a2 = s[idx + 2], a3 = s[idx + 3];
          const u = a0 ^ a1 ^ a2 ^ a3;
          s[idx]     ^= u ^ xtime(a0 ^ a1);
          s[idx + 1] ^= u ^ xtime(a1 ^ a2);
          s[idx + 2] ^= u ^ xtime(a2 ^ a3);
          s[idx + 3] ^= u ^ xtime(a3 ^ a0);
        }
      }
      const off = round * 16;
      for (let i = 0; i < 16; i++) s[i] ^= w[off + i];
    }
    return s;
  }

  function aesEncrypt(buffer, mode, key, iv) {
    const data = bufFrom(buffer);
    const keyBytes = bufFrom(key);
    const padLen = 16 - (data.length % 16);
    const padded = new Uint8Array(data.length + padLen);
    padded.set(data);
    padded.fill(padLen, data.length);
    const { w, nr } = expandKey(keyBytes);
    const out = new Uint8Array(padded.length);
    const isEcb = String(mode || '').toLowerCase().includes('ecb');
    let prev = iv ? bufFrom(iv) : new Uint8Array(16);

    for (let off = 0; off < padded.length; off += 16) {
      const block = new Uint8Array(16);
      for (let i = 0; i < 16; i++) {
        block[i] = isEcb ? padded[off + i] : (padded[off + i] ^ prev[i]);
      }
      const enc = aesBlock(block, w, nr);
      out.set(enc, off);
      if (!isEcb) prev = enc;
    }
    return wrapBuf(out);
  }

  /* ---- Zlib via browser CompressionStream / DecompressionStream ---- */
  async function zlibTransform(buf, mode) {
    const bytes = bufFrom(buf);
    const StreamCtor = mode === 'inflate' ? window.DecompressionStream : window.CompressionStream;
    if (!StreamCtor) return wrapBuf(bytes);
    const cs = new StreamCtor('deflate');
    const writer = cs.writable.getWriter();
    writer.write(bytes);
    writer.close();
    const res = new Response(cs.readable);
    return wrapBuf(new Uint8Array(await res.arrayBuffer()));
  }

  function parseMeta(scriptText) {
    const meta = { name: '未命名音源', description: '', version: '1.0.0', author: '', homepage: '' };
    const blockMatch = scriptText.match(/\/\*[\s\S]*?\*\//);
    const header = blockMatch ? blockMatch[0] : scriptText.slice(0, 1500);
    for (const key of ['name', 'description', 'version', 'author', 'homepage']) {
      const m = header.match(new RegExp(`@${key}\\s+([^\\r\\n*]+)`, 'i'));
      if (m && m[1]) meta[key] = m[1].trim();
    }
    return meta;
  }

  function formatByteSize(bytes) {
    const n = Number(bytes);
    if (!Number.isFinite(n) || n <= 0) return '';
    if (n >= 1024 * 1024) return `${(n / (1024 * 1024)).toFixed(2)}MB`;
    if (n >= 1024) return `${(n / 1024).toFixed(1)}KB`;
    return `${n}B`;
  }

  function formatInterval(durationMs) {
    const ms = Number(durationMs) || 0;
    if (ms <= 0) return '';
    const mins = Math.floor(ms / 60000);
    const secs = Math.floor((ms % 60000) / 1000);
    return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
  }

  function normalizePlainObject(val) {
    if (!val || typeof val !== 'object') return {};
    if (val instanceof Map || Object.prototype.toString.call(val) === '[object Map]') {
      const out = {};
      val.forEach((v, k) => {
        out[String(k)] = (v && typeof v === 'object' && (v instanceof Map || Object.prototype.toString.call(v) === '[object Map]'))
          ? normalizePlainObject(v)
          : v;
      });
      return out;
    }
    return val;
  }

  /**
   * Build an LX Music v2 spec-compliant `musicInfo` object for `wy`, `tx`, `kg`, `kw`, `mg`.
   */
  function buildLxMusicInfo(source, track, quality) {
    const extra = normalizePlainObject(track && track.extra);
    const hash128 = String(extra.hash || (source === 'kg' ? track.id : '') || '').toLowerCase();
    const hash320 = String(extra['320hash'] || extra.hash320 || '').toLowerCase();
    const hashFlac = String(extra.sqhash || extra.hashFlac || '').toLowerCase();
    const hashHires = String(extra.highhash || extra.hashHires || '').toLowerCase();

    let targetHash = hash128;
    const qLower = String(quality || '320k').toLowerCase();
    if (qLower === 'flac24bit' || qLower === 'hires') {
      targetHash = hashHires || hashFlac || hash320 || hash128;
    } else if (qLower === 'flac') {
      targetHash = hashFlac || hash320 || hash128;
    } else if (qLower === '320k') {
      targetHash = hash320 || hash128;
    }

    const size128Str = formatByteSize(extra.size128);
    const size320Str = formatByteSize(extra.size320);
    const sizeFlacStr = formatByteSize(extra.sizeFlac);

    const qualities = Array.isArray(track.qualities) && track.qualities.length > 0
      ? track.qualities
      : ['128k', '320k'];

    const _types = {};
    const types = [];
    for (const q of qualities) {
      let qHash = '';
      let qSize = '';
      if (q === '128k') {
        qHash = hash128;
        qSize = size128Str;
      } else if (q === '320k') {
        qHash = hash320 || hash128;
        qSize = size320Str;
      } else if (q === 'flac') {
        qHash = hashFlac || hash320 || hash128;
        qSize = sizeFlacStr;
      } else if (q === 'flac24bit' || q === 'hires') {
        qHash = hashHires || hashFlac || hash320 || hash128;
      }
      const entry = qHash ? { size: qSize, hash: qHash } : { size: qSize };
      _types[q] = entry;
      types.push({ type: q, ...entry });
    }

    const songmid = String(
      extra.songmid || (source === 'kg' ? (extra.albumAudioId || extra.audioId || track.id) : track.id)
    );
    const songId = String(extra.songId || track.id);
    const strMediaMid = String(extra.mediaMid || extra.strMediaMid || songmid);
    const albumId = String(extra.albumMid || extra.albumId || '');
    const audioId = String(extra.audioId || '');
    const albumAudioId = String(extra.albumAudioId || '');
    // Only populate `hash` for Kugou (`kg`) or when an explicit hash exists in `extra`.
    // Setting `hash = track.id` on wy/tx/kw confuses scripts that check `musicInfo.hash ?? musicInfo.songmid`.
    const hashField = targetHash || (source === 'kg' ? String(track.id || '') : '');

    const info = {
      ...extra,
      id: track.id,
      songmid,
      songId,
      strMediaMid,
      media_mid: strMediaMid,
      albumId,
      albummid: albumId,
      album_id: albumId,
      audioId,
      audio_id: audioId,
      albumAudioId,
      album_audio_id: albumAudioId,
      name: track.name,
      singer: track.artist,
      albumName: track.album || '',
      img: track.coverUrl || '',
      interval: formatInterval(track.durationMs),
      duration: Math.round((Number(track.durationMs) || 0) / 1000),
      source,
      types,
      _types,
      meta: {
        songId: source === 'tx' ? songmid : (source === 'kg' ? (albumAudioId || audioId || track.id) : songId),
        rawSongId: songId,
        albumId,
        strMediaMid,
        albumName: track.album || '',
        picUrl: track.coverUrl || '',
        ...(hashField ? { hash: hashField } : {}),
        qualitys: types,
        _qualitys: _types,
        types,
        _types,
      },
    };
    if (hashField) {
      info.hash = hashField;
    } else {
      delete info.hash;
    }
    return info;
  }

  const runtimes = new Map();
  let androidHttpSeq = 0;
  const androidHttpCallbacks = new Map();

  window.__ariaAndroidHttpResolve = function (callId, respObj) {
    const cb = androidHttpCallbacks.get(callId);
    if (!cb) return;
    androidHttpCallbacks.delete(callId);
    cb.resolve(respObj);
  };

  function createSandboxIframe(sourceId) {
    const container = document.body || document.documentElement;
    if (!container) return { iframe: null, win: window };
    try {
      const iframe = document.createElement('iframe');
      iframe.style.display = 'none';
      iframe.setAttribute('aria-hidden', 'true');
      iframe.dataset.lxSandbox = String(sourceId || '');
      iframe.src = 'about:blank';
      container.appendChild(iframe);
      if (iframe.contentWindow) {
        return { iframe, win: iframe.contentWindow };
      }
      if (iframe.parentNode) iframe.parentNode.removeChild(iframe);
    } catch (e) {
      console.warn('[LX sandbox] iframe creation failed, falling back to main realm:', e);
    }
    return { iframe: null, win: window };
  }

  function destroySandbox(rt) {
    if (rt && rt.iframe && rt.iframe.parentNode) {
      try { rt.iframe.parentNode.removeChild(rt.iframe); } catch (_) {}
    }
  }

  function getTargetRuntime(sourceId) {
    if (sourceId) {
      const rt = runtimes.get(sourceId);
      return rt && rt.ok ? rt : null;
    }
    for (const rt of runtimes.values()) {
      if (rt && rt.ok) return rt;
    }
    return null;
  }

  async function invokeHttpProxy(url, options) {
    const opts = options || {};
    const method = (opts.method || 'GET').toUpperCase();
    const headers = opts.headers ? { ...opts.headers } : {};
    let bodyStr = null;

    const formObj = opts.form || opts.formData;
    if (formObj && typeof formObj === 'object') {
      bodyStr = new URLSearchParams(formObj).toString();
      if (!headers['Content-Type'] && !headers['content-type']) {
        headers['Content-Type'] = 'application/x-www-form-urlencoded';
      }
    } else if (opts.json && typeof opts.json === 'object') {
      bodyStr = JSON.stringify(opts.json);
      if (!headers['Content-Type'] && !headers['content-type']) {
        headers['Content-Type'] = 'application/json';
      }
    } else if (opts.body !== undefined && opts.body !== null) {
      if (typeof opts.body === 'string') {
        bodyStr = opts.body;
      } else if (isByteArray(opts.body)) {
        bodyStr = bufToString(opts.body, 'utf8');
      } else {
        bodyStr = JSON.stringify(opts.body);
        if (!headers['Content-Type'] && !headers['content-type']) {
          headers['Content-Type'] = 'application/json';
        }
      }
    }

    if (window.AriaAndroidBridge && typeof window.AriaAndroidBridge.httpProxyRequestAsync === 'function') {
      const resp = await new Promise((resolve, reject) => {
        const callId = 'http_' + (++androidHttpSeq) + '_' + Date.now();
        androidHttpCallbacks.set(callId, { resolve, reject });
        window.AriaAndroidBridge.httpProxyRequestAsync(
          callId,
          JSON.stringify({
            url,
            method,
            headers,
            body: bodyStr,
            timeoutMs: opts.timeout || 15000,
          })
        );
      });
      if (resp && resp.error) {
        throw new Error(resp.error);
      }
      let parsedBody = resp.body;
      let rawText = typeof resp.body === 'string' ? resp.body : '';
      let rawBytes = null;
      if (resp.isBase64 && typeof resp.body === 'string') {
        rawBytes = bufFrom(resp.body, 'base64');
      }
      const respHeaders = { ...(resp.headers || {}) };
      if (Array.isArray(resp.setCookies) && resp.setCookies.length > 0) {
        respHeaders['set-cookie'] = resp.setCookies;
      }
      const ct = respHeaders['content-type'] || respHeaders['Content-Type'] || '';
      if (
        !resp.isBase64 &&
        typeof parsedBody === 'string' &&
        (opts.json === true || ct.includes('json') || parsedBody.trim().startsWith('{') || parsedBody.trim().startsWith('['))
      ) {
        try { parsedBody = JSON.parse(parsedBody); } catch (_) {}
      }
      return {
        statusCode: resp.status ?? resp.statusCode ?? 200,
        statusMessage: '',
        headers: respHeaders,
        bytes: rawBytes,
        raw: rawText,
        body: parsedBody,
      };
    }

    const tauri = window.__TAURI__;
    if (tauri && tauri.core && typeof tauri.core.invoke === 'function') {
      const resp = await tauri.core.invoke('http_proxy_request', {
        req: {
          url,
          method,
          headers,
          body: bodyStr,
          timeoutMs: opts.timeout || 15000,
        },
      });
      let parsedBody = resp.body;
      let rawText = typeof resp.body === 'string' ? resp.body : '';
      let rawBytes = null;
      if (resp.isBase64 && typeof resp.body === 'string') {
        rawBytes = bufFrom(resp.body, 'base64');
      }
      const respHeaders = { ...(resp.headers || {}) };
      if (Array.isArray(resp.setCookies) && resp.setCookies.length > 0) {
        respHeaders['set-cookie'] = resp.setCookies;
      }
      const ct = respHeaders['content-type'] || respHeaders['Content-Type'] || '';
      if (
        !resp.isBase64 &&
        typeof parsedBody === 'string' &&
        (opts.json === true || ct.includes('json') || parsedBody.trim().startsWith('{') || parsedBody.trim().startsWith('['))
      ) {
        try { parsedBody = JSON.parse(parsedBody); } catch (_) {}
      }
      return {
        statusCode: resp.status ?? resp.statusCode ?? 200,
        statusMessage: '',
        headers: respHeaders,
        bytes: rawBytes,
        raw: rawText,
        body: parsedBody,
      };
    }

    // Browser preview fallback
    const fetchResp = await fetch(url, {
      method,
      headers,
      body: method === 'GET' || method === 'HEAD' ? undefined : bodyStr,
    });
    const text = await fetchResp.text();
    let parsedBody = text;
    try { parsedBody = JSON.parse(text); } catch (_) {}
    const outHeaders = {};
    fetchResp.headers.forEach((v, k) => { outHeaders[k] = v; });
    return {
      statusCode: fetchResp.status,
      headers: outHeaders,
      body: parsedBody,
    };
  }

  window.AriaLxRuntime = {
    async loadScript(id, scriptText) {
      this.unloadAll();
      return await this.loadSource(id, scriptText);
    },

    async loadSource(id, scriptText) {
      this.unloadSource(id);
      const meta = parseMeta(scriptText);
      const handlers = {};
      let resolveInit;
      let initResolved = false;
      let updateAlert = null;
      const sandbox = createSandboxIframe(id);
      const sandboxWin = sandbox.win;

      const runtimeEntry = {
        id,
        info: meta,
        sources: {},
        handlers,
        ok: false,
        updateAlert: null,
        iframe: sandbox.iframe,
        disposed: false,
      };

      const initPromise = new Promise((resolve) => {
        resolveInit = (payload) => {
          if (!initResolved) {
            initResolved = true;
            resolve(payload);
          }
        };
      });

      const lx = {
        EVENT_NAMES,
        version: '2.0.0',
        env: 'desktop',
        currentScriptInfo: { ...meta, rawScript: scriptText },
        utils: {
          crypto: {
            md5,
            aesEncrypt,
            rsaEncrypt: () => '',
            randomBytes: (size) => {
              const arr = new Uint8Array(Math.max(1, size | 0));
              crypto.getRandomValues(arr);
              return wrapBuf(arr);
            },
          },
          buffer: {
            from: bufFrom,
            bufToString,
          },
          zlib: {
            inflate: (b) => zlibTransform(b, 'inflate'),
            deflate: (b) => zlibTransform(b, 'deflate'),
          },
        },
        on(eventName, handler) {
          handlers[eventName] = handler;
          return Promise.resolve();
        },
        send(eventName, data) {
          if (runtimeEntry.disposed) return Promise.resolve();
          if (eventName === EVENT_NAMES.inited) {
            const payload = data || {};
            if (payload.sources) {
              runtimeEntry.sources = payload.sources;
              runtimeEntry.ok = Boolean(
                typeof handlers[EVENT_NAMES.request] === 'function' &&
                Object.keys(payload.sources).length > 0
              );
            }
            resolveInit({ ok: true, data: payload });
          } else if (eventName === EVENT_NAMES.updateAlert) {
            const alertObj = {
              log: String((data && data.log) || ''),
              updateUrl: String((data && data.updateUrl) || ''),
            };
            updateAlert = alertObj;
            runtimeEntry.updateAlert = alertObj;
            console.info(`[LX updateAlert:${id}]`, alertObj);
          }
          return Promise.resolve();
        },
        request(url, options, callback) {
          let cb = callback;
          let opts = options;
          if (typeof options === 'function') {
            cb = options;
            opts = {};
          }
          let cancelled = false;
          invokeHttpProxy(url, opts)
            .then((resp) => {
              if (!cancelled && !runtimeEntry.disposed && typeof cb === 'function') {
                try { cb(null, resp, resp.body); } catch (cbErr) { console.warn('[LX request cb error]', cbErr); }
              }
            })
            .catch((err) => {
              if (!cancelled && !runtimeEntry.disposed && typeof cb === 'function') {
                try { cb(err instanceof Error ? err : new Error(String(err)), null, null); } catch (cbErr) { console.warn('[LX request err cb error]', cbErr); }
              }
            });
          return () => { cancelled = true; };
        },
      };

      const isMainWindow = sandboxWin === window;
      const prevLx = isMainWindow ? window.lx : undefined;
      sandboxWin.lx = lx;
      try {
        // Do NOT force "use strict": real LX Music runs scripts in a non-strict VM context,
        // and many third-party scripts assign undeclared variables (e.g. `checksum = 0`).
        const FnCtor = sandboxWin.Function || Function;
        const runner = new FnCtor('lx', 'globalThis', scriptText);
        runner(lx, sandboxWin);
      } catch (err) {
        if (isMainWindow) {
          if (prevLx === undefined) delete window.lx;
          else window.lx = prevLx;
        }
        runtimeEntry.disposed = true;
        destroySandbox(runtimeEntry);
        return {
          id,
          info: meta,
          sources: {},
          ok: false,
          error: err && err.message ? err.message : String(err),
          updateAlert,
        };
      }

      const timeoutPromise = new Promise((resolve) =>
        setTimeout(() => resolve({ ok: false, timedOut: true, data: { sources: {} } }), 15000)
      );
      const initResult = await Promise.race([initPromise, timeoutPromise]);
      const sources = (initResult.data && initResult.data.sources) || {};
      const hasRequestHandler = typeof handlers[EVENT_NAMES.request] === 'function';
      const hasSources = Object.keys(sources).length > 0;
      const ok = Boolean(initResult.ok && hasRequestHandler && hasSources);

      let error = null;
      if (!ok) {
        if (updateAlert && updateAlert.log) {
          error = `音源脚本提示更新：${updateAlert.log}`;
        } else if (!hasRequestHandler) {
          error = '脚本未注册 lx.on("request", ...) 处理器（可能已停服或需要更新）';
        } else if (initResult.timedOut) {
          error = '脚本初始化超时，未返回支持平台列表（音源服务端可能不可达）';
        } else {
          error = '脚本未声明任何可用音乐平台';
        }
      }

      runtimeEntry.sources = sources;
      runtimeEntry.ok = ok;
      runtimeEntry.updateAlert = updateAlert;

      if (ok) {
        runtimes.set(id, runtimeEntry);
      } else {
        if (isMainWindow) {
          if (prevLx === undefined) delete window.lx;
          else window.lx = prevLx;
        }
        runtimeEntry.disposed = true;
        destroySandbox(runtimeEntry);
      }

      return {
        id,
        info: meta,
        sources,
        ok,
        error,
        updateAlert,
      };
    },

    getSources(sourceId) {
      const rt = getTargetRuntime(sourceId);
      return rt ? rt.sources : {};
    },

    getInfo(sourceId) {
      const rt = getTargetRuntime(sourceId);
      return rt ? rt.info : null;
    },

    getLoadedIds() {
      return Array.from(runtimes.keys());
    },

    async requestMusicUrl(source, track, quality = '320k', sourceId = null) {
      const rt = getTargetRuntime(sourceId);
      if (!rt || !rt.handlers[EVENT_NAMES.request]) {
        throw new Error(sourceId ? `LX custom source '${sourceId}' is not loaded` : 'No active LX custom source loaded');
      }
      const handler = rt.handlers[EVENT_NAMES.request];

      // Determine ordered candidate quality tiers (auto-downgrade if higher quality fails or isn't supported)
      const qLower = String(quality || '320k').toLowerCase();
      let candidateQualities = ['320k', '192k', '128k'];
      if (qLower === 'flac24bit' || qLower === 'hires') {
        candidateQualities = ['flac24bit', 'hires', 'flac', '320k', '192k', '128k'];
      } else if (qLower === 'flac') {
        candidateQualities = ['flac', '320k', '192k', '128k'];
      } else if (qLower === '128k') {
        candidateQualities = ['128k'];
      }

      const srcConfig = rt.sources && rt.sources[source];
      const declaredQualities = srcConfig && Array.isArray(srcConfig.qualitys) && srcConfig.qualitys.length > 0
        ? srcConfig.qualitys
        : null;
      if (declaredQualities) {
        const filtered = candidateQualities.filter((q) => declaredQualities.includes(q));
        if (filtered.length > 0) {
          candidateQualities = filtered;
        }
      } else {
        // Without declared list, avoid requesting non-standard 'hires' or '192k' unless explicitly asked
        candidateQualities = candidateQualities.filter((q) => q !== 'hires' && q !== '192k');
      }

      let lastErr = null;
      for (const q of candidateQualities) {
        const musicInfo = buildLxMusicInfo(source, track, q);
        try {
          const callPromise = Promise.resolve(
            handler({
              source,
              action: 'musicUrl',
              info: { type: q, musicInfo },
            })
          );
          const timeoutPromise = new Promise((_, reject) =>
            setTimeout(() => reject(new Error('LX source request timeout')), 15000)
          );
          const res = await Promise.race([callPromise, timeoutPromise]);
          const url = typeof res === 'string'
            ? res.trim()
            : (res && typeof res.url === 'string' ? res.url.trim() : '');
          if (url.startsWith('http://') || url.startsWith('https://')) {
            return { url, quality: q };
          }
          lastErr = new Error('LX source returned invalid musicUrl');
        } catch (err) {
          lastErr = err;
        }
      }

      throw lastErr || new Error('LX source returned invalid musicUrl');
    },

    async requestLyric(source, track, sourceId = null) {
      const rt = getTargetRuntime(sourceId);
      if (!rt || !rt.handlers[EVENT_NAMES.request]) {
        throw new Error(sourceId ? `LX custom source '${sourceId}' is not loaded` : 'No active LX custom source loaded');
      }
      const handler = rt.handlers[EVENT_NAMES.request];
      const musicInfo = buildLxMusicInfo(source, track, '128k');
      const res = await Promise.race([
        Promise.resolve(
          handler({
            source,
            action: 'lyric',
            info: {
              type: 'lyric',
              musicInfo,
            },
          })
        ),
        new Promise((_, reject) => setTimeout(() => reject(new Error('LX lyric timeout')), 8000)),
      ]);
      if (!res || typeof res !== 'object') return null;
      const lyric = typeof res.lyric === 'string'
        ? res.lyric
        : (typeof res.lrc === 'string' ? res.lrc : '');
      const rawT = typeof res.tlyric === 'string'
        ? res.tlyric
        : (typeof res.tlrc === 'string' ? res.tlrc : '');
      const rawR = typeof res.rlyric === 'string'
        ? res.rlyric
        : (typeof res.rlrc === 'string' ? res.rlrc : '');
      return {
        lyric,
        tlyric: rawT.trim() ? rawT : null,
        rlyric: rawR.trim() ? rawR : null,
      };
    },

    unloadSource(id) {
      const existing = runtimes.get(id);
      if (existing) {
        existing.disposed = true;
        destroySandbox(existing);
        runtimes.delete(id);
      }
    },

    unloadAll() {
      for (const rt of runtimes.values()) {
        rt.disposed = true;
        destroySandbox(rt);
      }
      runtimes.clear();
      if (typeof window !== 'undefined' && 'lx' in window) {
        try { delete window.lx; } catch (_) { window.lx = undefined; }
      }
    },

    unload() {
      this.unloadAll();
    },
  };
})();
