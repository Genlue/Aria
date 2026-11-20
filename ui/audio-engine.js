/* Aria Web Audio + HTML5 Audio Engine + Windows SMTC (MediaSession) */
(() => {
  const EQ_FREQS = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
  const EQ_PRESETS = {
    flat:       [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    pop:        [-1, 2, 4, 4, 2, 0, -1, -1, 1, 2],
    rock:       [4, 3, 2, 0, -1, -1, 1, 3, 4, 4],
    jazz:       [3, 2, 1, 2, -1, -1, 0, 1, 2, 3],
    classical:  [4, 3, 2, 1, 0, 0, 0, 2, 3, 4],
    bass:       [6, 5, 4, 2, 1, 0, 0, 0, 0, 0],
    vocal:      [-2, -1, 0, 2, 4, 4, 3, 1, 0, -1],
    electronic: [4, 3, 1, 0, -1, 1, 2, 3, 4, 5],
  };

  const audio = new Audio();
  audio.crossOrigin = 'anonymous';
  audio.preload = 'auto';

  let ctx = null;
  let sourceNode = null;
  let eqNodes = [];
  let analyser = null;
  let gainNode = null;
  let freqData = null;
  let eqGains = new Array(10).fill(0);
  let graphInitialized = false;
  let currentVolume = 0.8;
  let currentMuted = false;
  let listeners = {};
  let lastTimeSent = 0;
  let switching = false;
  let loadSeq = 0;
  let seekGuardUntil = 0;
  let pendingSeekSec = null;

  audio.volume = currentVolume;

  function unlockAudioContext() {
    if (ctx && ctx.state === 'suspended') {
      ctx.resume().catch(() => {});
    }
  }
  document.addEventListener('pointerdown', unlockAudioContext, { capture: true, passive: true });
  document.addEventListener('keydown', unlockAudioContext, { capture: true, passive: true });

  function ensureAudioGraph() {
    if (graphInitialized) {
      if (ctx && ctx.state === 'suspended') {
        ctx.resume().catch(() => {});
      }
      return;
    }
    try {
      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      if (!AudioCtx) return;
      ctx = new AudioCtx();
      sourceNode = ctx.createMediaElementSource(audio);
      let prev = sourceNode;

      eqNodes = EQ_FREQS.map((freq, idx) => {
        const filter = ctx.createBiquadFilter();
        filter.type = idx === 0 ? 'lowshelf' : idx === EQ_FREQS.length - 1 ? 'highshelf' : 'peaking';
        filter.frequency.value = freq;
        filter.Q.value = 1.4;
        filter.gain.value = eqGains[idx] || 0;
        prev.connect(filter);
        prev = filter;
        return filter;
      });

      analyser = ctx.createAnalyser();
      analyser.fftSize = 256;
      analyser.smoothingTimeConstant = 0.78;
      freqData = new Uint8Array(analyser.frequencyBinCount);

      gainNode = ctx.createGain();
      gainNode.gain.value = 1.0;

      prev.connect(analyser);
      analyser.connect(gainNode);
      gainNode.connect(ctx.destination);
      graphInitialized = true;
    } catch (e) {
      console.warn('[AriaAudio] Web Audio init skipped:', e);
    }
  }

  function updateMediaSessionMetadata(meta) {
    if (!('mediaSession' in navigator)) return;
    try {
      const artwork = meta && meta.cover
        ? [{ src: meta.cover, sizes: '512x512', type: 'image/jpeg' }]
        : [];
      navigator.mediaSession.metadata = new MediaMetadata({
        title: (meta && meta.title) || 'Aria',
        artist: (meta && meta.artist) || '',
        album: (meta && meta.album) || '',
        artwork,
      });
    } catch (_) {}
  }

  function updateMediaSessionPosition() {
    if (!('mediaSession' in navigator) || typeof navigator.mediaSession.setPositionState !== 'function') return;
    const dur = Number.isFinite(audio.duration) && audio.duration > 0 ? audio.duration : 0;
    const pos = Number.isFinite(audio.currentTime) ? Math.min(audio.currentTime, dur) : 0;
    if (dur <= 0) return;
    try {
      navigator.mediaSession.setPositionState({
        duration: dur,
        playbackRate: audio.playbackRate || 1,
        position: pos,
      });
    } catch (_) {}
  }

  function installMediaSessionActions() {
    if (!('mediaSession' in navigator)) return;
    const bind = (action, fn) => {
      try { navigator.mediaSession.setActionHandler(action, fn); } catch (_) {}
    };
    bind('play', () => {
      if (listeners.onMediaAction) listeners.onMediaAction('play', 0);
      else window.AriaAudio.play();
    });
    bind('pause', () => {
      if (listeners.onMediaAction) listeners.onMediaAction('pause', 0);
      else window.AriaAudio.pause();
    });
    bind('previoustrack', () => {
      if (listeners.onMediaAction) listeners.onMediaAction('prev', 0);
    });
    bind('nexttrack', () => {
      if (listeners.onMediaAction) listeners.onMediaAction('next', 0);
    });
    bind('seekto', (details) => {
      if (details && typeof details.seekTime === 'number') {
        const ms = Math.round(details.seekTime * 1000);
        if (listeners.onMediaAction) listeners.onMediaAction('seek', ms);
        else window.AriaAudio.seek(ms);
      }
    });
  }

  installMediaSessionActions();

  audio.addEventListener('timeupdate', () => {
    if (switching || audio.seeking) return;
    const now = performance.now();
    if (now < seekGuardUntil) return;
    if (now - lastTimeSent < 180) return;
    lastTimeSent = now;
    const cur = Math.round((audio.currentTime || 0) * 1000);
    const dur = Number.isFinite(audio.duration) ? Math.round(audio.duration * 1000) : 0;
    updateMediaSessionPosition();
    if (listeners.onTimeUpdate) listeners.onTimeUpdate(cur, dur);
  });

  audio.addEventListener('loadedmetadata', () => {
    if (switching) return;
    if (pendingSeekSec !== null) {
      const target = Number.isFinite(audio.duration) && audio.duration > 0
        ? Math.min(pendingSeekSec, audio.duration)
        : pendingSeekSec;
      pendingSeekSec = null;
      try { audio.currentTime = target; } catch (_) {}
    }
    lastTimeSent = performance.now();
    const cur = Math.round((audio.currentTime || 0) * 1000);
    const dur = Number.isFinite(audio.duration) ? Math.round(audio.duration * 1000) : 0;
    updateMediaSessionPosition();
    if (listeners.onTimeUpdate) listeners.onTimeUpdate(cur, dur);
  });

  audio.addEventListener('durationchange', () => {
    if (switching) return;
    const dur = Number.isFinite(audio.duration) && audio.duration > 0
      ? Math.round(audio.duration * 1000)
      : 0;
    if (dur > 0) {
      const cur = Math.round((audio.currentTime || 0) * 1000);
      updateMediaSessionPosition();
      if (listeners.onTimeUpdate) listeners.onTimeUpdate(cur, dur);
    }
  });

  audio.addEventListener('seeked', () => {
    if (switching) return;
    seekGuardUntil = 0;
    lastTimeSent = performance.now();
    const cur = Math.round((audio.currentTime || 0) * 1000);
    const dur = Number.isFinite(audio.duration) ? Math.round(audio.duration * 1000) : 0;
    updateMediaSessionPosition();
    if (listeners.onTimeUpdate) listeners.onTimeUpdate(cur, dur);
  });

  audio.addEventListener('playing', () => {
    if (switching) return;
    if ('mediaSession' in navigator) {
      try { navigator.mediaSession.playbackState = 'playing'; } catch (_) {}
    }
    if (listeners.onPlaying) listeners.onPlaying();
  });

  audio.addEventListener('pause', () => {
    if (switching) return;
    if ('mediaSession' in navigator) {
      try { navigator.mediaSession.playbackState = 'paused'; } catch (_) {}
    }
    if (listeners.onPause) listeners.onPause();
  });

  audio.addEventListener('waiting', () => {
    if (switching) return;
    if (listeners.onLoading) listeners.onLoading();
  });

  audio.addEventListener('ended', () => {
    if (switching) return;
    if (listeners.onEnded) listeners.onEnded();
  });

  audio.addEventListener('error', () => {
    if (switching || !audio.getAttribute('src')) return;
    const err = audio.error;
    const msg = err
      ? `Audio error (${err.code}): ${err.message || 'failed to load stream'}`
      : 'Audio playback error';
    if (listeners.onError) listeners.onError(msg);
  });

  window.AriaAudio = {
    stop() {
      loadSeq += 1;
      switching = true;
      pendingSeekSec = null;
      seekGuardUntil = 0;
      lastTimeSent = 0;
      try { audio.pause(); } catch (_) {}
      audio.removeAttribute('src');
      try { audio.load(); } catch (_) {}
      if ('mediaSession' in navigator) {
        try { navigator.mediaSession.playbackState = 'none'; } catch (_) {}
      }
    },

    async loadAndPlay(url, metadata) {
      if (!url) throw new Error('Empty audio URL');
      const seq = ++loadSeq;
      ensureAudioGraph();
      switching = true;
      pendingSeekSec = null;
      seekGuardUntil = 0;
      lastTimeSent = 0;
      try { audio.pause(); } catch (_) {}
      if (listeners.onLoading) listeners.onLoading();
      updateMediaSessionMetadata(metadata);
      audio.src = url;
      audio.volume = currentVolume;
      audio.muted = currentMuted;
      audio.load();
      switching = false;
      try {
        await audio.play();
      } catch (err) {
        if (seq !== loadSeq || (err && err.name === 'AbortError')) {
          return;
        }
        throw err;
      }
    },

    async play() {
      ensureAudioGraph();
      if (audio.getAttribute('src')) {
        await audio.play();
      }
    },

    pause() {
      audio.pause();
    },

    seek(ms) {
      if (!Number.isFinite(ms) || switching || !audio.getAttribute('src')) return;
      const rawSec = Math.max(0, ms / 1000);
      const hasDur = Number.isFinite(audio.duration) && audio.duration > 0;
      const targetSec = hasDur ? Math.min(rawSec, audio.duration) : rawSec;
      const durMs = hasDur ? Math.round(audio.duration * 1000) : 0;
      if (audio.readyState === 0) {
        pendingSeekSec = targetSec;
        if (listeners.onTimeUpdate) listeners.onTimeUpdate(Math.round(targetSec * 1000), durMs);
        return;
      }
      pendingSeekSec = null;
      seekGuardUntil = performance.now() + 350;
      lastTimeSent = performance.now();
      audio.currentTime = targetSec;
      updateMediaSessionPosition();
      if (listeners.onTimeUpdate) listeners.onTimeUpdate(Math.round(targetSec * 1000), durMs);
    },

    setVolume(v) {
      const clamped = Math.max(0, Math.min(1, Number(v) || 0));
      currentVolume = clamped;
      audio.volume = clamped;
    },

    setMuted(muted) {
      currentMuted = Boolean(muted);
      audio.muted = currentMuted;
    },

    setEqBands(bands) {
      if (!Array.isArray(bands)) return;
      for (let i = 0; i < 10; i++) {
        const val = Math.max(-12, Math.min(12, Number(bands[i]) || 0));
        eqGains[i] = val;
        if (eqNodes[i]) {
          eqNodes[i].gain.value = val;
        }
      }
    },

    setEqPreset(name) {
      const preset = EQ_PRESETS[name] || EQ_PRESETS.flat;
      this.setEqBands(preset);
      return preset.slice();
    },

    getEqPresets() {
      return Object.keys(EQ_PRESETS);
    },

    getSpectrum(barCount = 32) {
      const count = Math.max(4, Math.min(64, barCount | 0));
      const out = new Array(count).fill(0);
      if (!analyser || !freqData || audio.paused) {
        return out;
      }
      analyser.getByteFrequencyData(freqData);
      const bins = freqData.length;
      for (let i = 0; i < count; i++) {
        // Log-like frequency mapping emphasizing musical fundamentals
        const startRatio = Math.pow(i / count, 1.35);
        const endRatio = Math.pow((i + 1) / count, 1.35);
        const lo = Math.min(bins - 1, Math.floor(startRatio * bins * 0.85));
        const hi = Math.max(lo + 1, Math.min(bins, Math.ceil(endRatio * bins * 0.85)));
        let sum = 0;
        for (let b = lo; b < hi; b++) sum += freqData[b];
        const avg = sum / Math.max(1, hi - lo);
        out[i] = Math.min(1, Math.max(0, avg / 255));
      }
      return out;
    },

    subscribe(callbacks) {
      listeners = callbacks || {};
    },

    getDebugState() {
      return {
        src: audio.src || '',
        readyState: audio.readyState,
        networkState: audio.networkState,
        paused: audio.paused,
        currentTime: audio.currentTime || 0,
        duration: Number.isFinite(audio.duration) ? audio.duration : 0,
        error: audio.error ? (audio.error.message || `MediaError(${audio.error.code})`) : null,
        audioCtxState: ctx ? ctx.state : null,
      };
    },
  };
})();
