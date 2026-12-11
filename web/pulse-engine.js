// Real-time Web Audio API beat detector, adaptive album-art accent extractor,
// heartbeat waveform progress scrubber, expanding beat rings, and Pulse View visualizer.

const REDUCED_MOTION = window.matchMedia?.('(prefers-reduced-motion: reduce)')?.matches || false;

function hashString(str) {
    let h = 2166136261;
    for (let i = 0; i < str.length; ++i) {
        h ^= str.charCodeAt(i);
        h = Math.imul(h, 16777619);
    }
    return h >>> 0;
}

// Generates a deterministic heartbeat-shaped waveform profile per track ID.
function generateHeartbeatProfile(seedStr, barCount = 72) {
    let s = hashString(seedStr || 'pulseplay');
    const rand = () => {
        s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
        return s / 4294967295;
    };
    const bars = new Float32Array(barCount);
    for (let i = 0; i < barCount; ++i) {
        // Periodic heartbeat rhythm clusters + organic variation
        const cycle = i % 12;
        let base = 0.24 + rand() * 0.24;
        if (cycle === 3) base = 0.68 + rand() * 0.28;
        else if (cycle === 4) base = 0.45 + rand() * 0.2;
        else if (cycle === 5) base = 0.82 + rand() * 0.18;
        else if (cycle === 6) base = 0.36 + rand() * 0.18;
        bars[i] = Math.min(1, Math.max(0.14, base));
    }
    return bars;
}

export function attachTapRipple(root = document) {
    root.addEventListener('pointerdown', (ev) => {
        if (REDUCED_MOTION) return;
        const btn = ev.target.closest('.btn, .pill-btn, .sp-play-btn, .big-play-btn, .ob-genre-pill');
        if (!btn || btn.disabled) return;
        const rect = btn.getBoundingClientRect();
        const size = Math.max(rect.width, rect.height) * 0.65;
        const span = document.createElement('span');
        span.className = 'tap-ripple';
        span.style.width = `${size}px`;
        span.style.height = `${size}px`;
        span.style.left = `${ev.clientX - rect.left - size / 2}px`;
        span.style.top = `${ev.clientY - rect.top - size / 2}px`;
        btn.appendChild(span);
        setTimeout(() => span.remove(), 450);
    });
}

export async function extractAlbumAccentRgb(imageUrl) {
    if (!imageUrl) return null;
    try {
        const proxyUrl = imageUrl.startsWith('http')
            ? `/api/cover-proxy?url=${encodeURIComponent(imageUrl)}`
            : imageUrl;
        const img = new Image();
        img.crossOrigin = 'anonymous';
        await new Promise((resolve, reject) => {
            img.onload = resolve;
            img.onerror = reject;
            img.src = proxyUrl;
        });

        const canvas = document.createElement('canvas');
        canvas.width = 24;
        canvas.height = 24;
        const ctx = canvas.getContext('2d', { willReadFrequently: true });
        ctx.drawImage(img, 0, 0, 24, 24);
        const data = ctx.getImageData(0, 0, 24, 24).data;

        let bestR = 255, bestG = 61, bestB = 104, bestScore = -1;
        for (let i = 0; i < data.length; i += 4) {
            const r = data[i], g = data[i + 1], b = data[i + 2];
            const max = Math.max(r, g, b);
            const min = Math.min(r, g, b);
            const lum = (max + min) / 510;
            const sat = max === 0 ? 0 : (max - min) / max;
            // Favor vivid, punchy neon accents that read cleanly on near-black
            if (lum < 0.24 || lum > 0.85 || sat < 0.28) continue;
            const score = sat * 1.6 + (1 - Math.abs(lum - 0.56));
            if (score > bestScore) {
                bestScore = score;
                bestR = r;
                bestG = g;
                bestB = b;
            }
        }
        if (bestScore < 0) return null;
        return `${bestR}, ${bestG}, ${bestB}`;
    } catch {
        return null;
    }
}

export const EQ_FREQUENCIES = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

export const EQ_PRESETS = {
    flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    'bass-boost': [6, 5, 4, 2, 0, 0, 1, 2, 2.5, 2],
    vocal: [-2, -1, 0, 2, 4, 4.5, 3, 1.5, 0, -1],
    electronic: [5, 4, 2, 0, -1, 1.5, 3, 4, 4.5, 3.5],
    acoustic: [2, 1.5, 1, 0.5, 1.5, 1.5, 2, 2.5, 2, 1],
    'late-night': [-4, -2.5, -1, 1, 2, 1.5, 0, -1.5, -3, -4],
};

export class PulseEngine {
    constructor({ audioEl, audioEls, waveCanvas, waveScrubber, visualizerCanvas, playAnchors, onSeekRatio }) {
        this.audioEl = audioEl;
        this.audioEls = Array.isArray(audioEls) && audioEls.length > 0 ? audioEls.filter(Boolean) : [audioEl].filter(Boolean);
        this.connectedAudioEls = new WeakSet();
        this.waveCanvas = waveCanvas;
        this.waveScrubber = waveScrubber;
        this.visualizerCanvas = visualizerCanvas;
        this.playAnchors = playAnchors || [];
        this.onSeekRatio = onSeekRatio;

        this.ctx = null;
        this.analyser = null;
        this.gainNode = null;
        this.filters = [];
        this.eqEnabled = false;
        this.eqBands = new Array(EQ_FREQUENCIES.length).fill(0);
        this.freqData = null;
        this.energy = 0;
        this.prevBass = 0;
        this.lastBeatMs = 0;
        this.progress = 0;
        this.profile = generateHeartbeatProfile('default', 72);
        this.dragging = false;
        this.rafId = 0;
        this.loudnessNormEnabled = false;
        this.compressor = null;
        this.normGainNode = null;
        this.skipSegments = [];
        this.trackDurationSec = 0;
        this.cachedWaveWidth = 320;
        this.cachedThemeRgb = '255, 61, 104';
        this.cachedSecondary = '#22f0c4';
        this.lastThemeSampleMs = 0;
        this.lastBeatEnergyStr = '';
        this.lastBeatScaleStr = '';
        this.waveformDirty = true;
        this.waveResizeObserver = null;

        this.observeWaveCanvas();
        this.refreshThemeColors(true);
        this.bindScrubber();
        this.startLoop();
    }

    observeWaveCanvas() {
        const canvas = this.waveCanvas;
        if (!canvas) return;
        const measured = Math.round(canvas.clientWidth || 0);
        if (measured > 0) this.cachedWaveWidth = Math.max(120, measured);
        if (typeof ResizeObserver === 'function') {
            this.waveResizeObserver = new ResizeObserver((entries) => {
                for (const entry of entries) {
                    const width = Math.round(entry.contentRect?.width || 0);
                    if (width > 0 && width !== this.cachedWaveWidth) {
                        this.cachedWaveWidth = Math.max(120, width);
                        this.waveformDirty = true;
                    }
                }
            });
            this.waveResizeObserver.observe(canvas);
        }
    }

    refreshThemeColors(force = false) {
        const now = performance.now();
        if (!force && now - this.lastThemeSampleMs < 350) return;
        this.lastThemeSampleMs = now;
        const style = getComputedStyle(document.documentElement);
        const rgb = style.getPropertyValue('--dynamic-rgb').trim() || '255, 61, 104';
        const secondary = style.getPropertyValue('--secondary').trim() || '#22f0c4';
        if (rgb !== this.cachedThemeRgb || secondary !== this.cachedSecondary) {
            this.cachedThemeRgb = rgb;
            this.cachedSecondary = secondary;
            this.waveformDirty = true;
        }
    }

    attachAudioElement(el) {
        if (!el || !this.ctx || !this.filters.length || this.connectedAudioEls.has(el)) return;
        try {
            const source = this.ctx.createMediaElementSource(el);
            source.connect(this.filters[0]);
            this.connectedAudioEls.add(el);
        } catch {}
    }

    setActiveAudioEl(nextAudioEl) {
        if (!nextAudioEl) return;
        this.audioEl = nextAudioEl;
        if (!this.audioEls.includes(nextAudioEl)) {
            this.audioEls.push(nextAudioEl);
        }
        this.attachAudioElement(nextAudioEl);
    }

    ensureAudioGraph() {
        if (this.ctx) {
            if (this.ctx.state === 'suspended') {
                this.ctx.resume().catch(() => {});
            }
            for (const el of this.audioEls) {
                this.attachAudioElement(el);
            }
            return;
        }
        const AudioCtx = window.AudioContext || window.webkitAudioContext;
        if (!AudioCtx) return;
        try {
            this.ctx = new AudioCtx();
            this.filters = EQ_FREQUENCIES.map((freq, idx) => {
                const node = this.ctx.createBiquadFilter();
                if (idx === 0) node.type = 'lowshelf';
                else if (idx === EQ_FREQUENCIES.length - 1) node.type = 'highshelf';
                else {
                    node.type = 'peaking';
                    node.Q.value = 1.4;
                }
                node.frequency.value = freq;
                node.gain.value = 0;
                return node;
            });
            this.compressor = this.ctx.createDynamicsCompressor();
            this.normGainNode = this.ctx.createGain();
            this.normGainNode.gain.value = 1;
            this.gainNode = this.ctx.createGain();
            this.gainNode.gain.value = 1;
            this.analyser = this.ctx.createAnalyser();
            this.analyser.fftSize = 256;
            this.analyser.smoothingTimeConstant = 0.78;
            for (let i = 0; i < this.filters.length - 1; ++i) {
                this.filters[i].connect(this.filters[i + 1]);
            }
            const lastFilter = this.filters[this.filters.length - 1];
            lastFilter.connect(this.compressor);
            this.compressor.connect(this.normGainNode);
            this.normGainNode.connect(this.gainNode);
            this.gainNode.connect(this.analyser);
            this.analyser.connect(this.ctx.destination);
            this.freqData = new Uint8Array(this.analyser.frequencyBinCount);
            for (const el of this.audioEls) {
                this.attachAudioElement(el);
            }
            this.applyEqNodes(true);
            this.applyLoudnessNodes(true);
        } catch {
            this.analyser = null;
            this.compressor = null;
            this.normGainNode = null;
            this.gainNode = null;
            this.filters = [];
        }
    }

    applyLoudnessNodes(immediate = false) {
        if (!this.ctx || !this.compressor || !this.normGainNode) return;
        const now = this.ctx.currentTime;
        const on = this.loudnessNormEnabled;
        const threshold = on ? -18 : 0;
        const knee = on ? 16 : 0;
        const ratio = on ? 4 : 1;
        const makeup = on ? 1.22 : 1.0;
        if (immediate) {
            this.compressor.threshold.setValueAtTime(threshold, now);
            this.compressor.knee.setValueAtTime(knee, now);
            this.compressor.ratio.setValueAtTime(ratio, now);
            this.compressor.attack.setValueAtTime(0.006, now);
            this.compressor.release.setValueAtTime(0.18, now);
            this.normGainNode.gain.setValueAtTime(makeup, now);
        } else {
            this.compressor.threshold.setTargetAtTime(threshold, now, 0.03);
            this.compressor.knee.setTargetAtTime(knee, now, 0.03);
            this.compressor.ratio.setTargetAtTime(ratio, now, 0.03);
            this.compressor.attack.setTargetAtTime(0.006, now, 0.03);
            this.compressor.release.setTargetAtTime(0.18, now, 0.03);
            this.normGainNode.gain.setTargetAtTime(makeup, now, 0.03);
        }
    }

    setLoudnessNormalization(enabled) {
        this.loudnessNormEnabled = Boolean(enabled);
        this.applyLoudnessNodes(false);
    }

    setSkipSegments(segments, durationSec = 0) {
        this.skipSegments = Array.isArray(segments) ? segments : [];
        if (Number.isFinite(durationSec) && durationSec > 0) {
            this.trackDurationSec = durationSec;
        }
        this.drawWaveform();
    }

    applyEqNodes(immediate = false) {
        if (!this.ctx || this.filters.length !== EQ_FREQUENCIES.length) return;
        const now = this.ctx.currentTime;
        for (let i = 0; i < this.filters.length; ++i) {
            const target = this.eqEnabled ? this.eqBands[i] : 0;
            const param = this.filters[i].gain;
            if (immediate) {
                param.cancelScheduledValues(now);
                param.setValueAtTime(target, now);
            } else {
                param.setTargetAtTime(target, now, 0.018);
            }
        }
    }

    setEq(enabled, bands) {
        this.eqEnabled = Boolean(enabled);
        if (Array.isArray(bands) && bands.length === EQ_FREQUENCIES.length) {
            this.eqBands = bands.map((v) => {
                const n = Number(v);
                return Number.isFinite(n) ? Math.max(-12, Math.min(12, n)) : 0;
            });
        }
        this.applyEqNodes(false);
    }

    rampGain(targetGain, durationSec = 0) {
        const clamped = Math.max(0.0001, Math.min(1, Number(targetGain) || 0.0001));
        if (!this.ctx || !this.gainNode) return false;
        const now = this.ctx.currentTime;
        const param = this.gainNode.gain;
        param.cancelScheduledValues(now);
        param.setValueAtTime(Math.max(0.0001, param.value), now);
        if (durationSec > 0.02) {
            param.linearRampToValueAtTime(clamped, now + durationSec);
        } else {
            param.setValueAtTime(clamped, now);
        }
        return true;
    }

    resetGain(targetGain = 1) {
        if (!this.ctx || !this.gainNode) return;
        const now = this.ctx.currentTime;
        const param = this.gainNode.gain;
        param.cancelScheduledValues(now);
        param.setValueAtTime(Math.max(0.0001, Math.min(1, targetGain)), now);
    }

    setTrackSeed(seed) {
        this.profile = generateHeartbeatProfile(seed || 'pulseplay', 72);
        this.waveformDirty = true;
        this.drawWaveform();
    }

    setProgress(ratio) {
        if (!this.dragging) {
            const next = Math.max(0, Math.min(1, Number(ratio) || 0));
            if (Math.abs(next - this.progress) > 0.0005) {
                this.progress = next;
                this.waveformDirty = true;
            }
        }
    }

    spawnBeatRing() {
        if (REDUCED_MOTION) return;
        for (const anchor of this.playAnchors) {
            if (!anchor || anchor.offsetParent === null) continue;
            const ring = document.createElement('span');
            ring.className = 'beat-ring';
            anchor.appendChild(ring);
            setTimeout(() => ring.remove(), 650);
        }
    }

    bindScrubber() {
        if (!this.waveScrubber) return;
        const calcRatio = (clientX) => {
            const rect = this.waveScrubber.getBoundingClientRect();
            return rect.width > 0 ? Math.max(0, Math.min(1, (clientX - rect.left) / rect.width)) : 0;
        };

        this.waveScrubber.addEventListener('pointerdown', (ev) => {
            this.dragging = true;
            this.waveScrubber.setPointerCapture?.(ev.pointerId);
            this.progress = calcRatio(ev.clientX);
            this.drawWaveform();
        });

        this.waveScrubber.addEventListener('pointermove', (ev) => {
            if (!this.dragging) return;
            this.progress = calcRatio(ev.clientX);
            this.drawWaveform();
        });

        const finishSeek = (ev) => {
            if (!this.dragging) return;
            this.dragging = false;
            this.progress = calcRatio(ev.clientX);
            if (this.onSeekRatio) this.onSeekRatio(this.progress);
        };
        this.waveScrubber.addEventListener('pointerup', finishSeek);
        this.waveScrubber.addEventListener('pointercancel', finishSeek);

        this.waveScrubber.addEventListener('keydown', (ev) => {
            if (ev.key === 'ArrowRight') {
                this.progress = Math.min(1, this.progress + 0.05);
                this.onSeekRatio?.(this.progress);
            } else if (ev.key === 'ArrowLeft') {
                this.progress = Math.max(0, this.progress - 0.05);
                this.onSeekRatio?.(this.progress);
            }
        });
    }

    drawWaveform() {
        const canvas = this.waveCanvas;
        if (!canvas) return;
        this.waveformDirty = false;
        const dpr = Math.min(2, window.devicePixelRatio || 1);
        const w = Math.max(120, this.cachedWaveWidth || 320);
        const h = 24;
        if (canvas.width !== w * dpr || canvas.height !== h * dpr) {
            canvas.width = w * dpr;
            canvas.height = h * dpr;
        }
        const ctx = canvas.getContext('2d');
        ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
        ctx.clearRect(0, 0, w, h);

        const rgb = this.cachedThemeRgb;
        const secondary = this.cachedSecondary;

        const n = this.profile.length;
        const step = w / n;
        const barW = Math.max(2, step * 0.56);
        const midY = h / 2;
        const headIdx = Math.floor(this.progress * n);

        if (this.skipSegments.length > 0 && this.trackDurationSec > 0) {
            for (const seg of this.skipSegments) {
                const x0 = Math.max(0, Math.min(w, (seg.startSec / this.trackDurationSec) * w));
                const x1 = Math.max(x0 + 3, Math.min(w, (seg.endSec / this.trackDurationSec) * w));
                ctx.fillStyle =
                    seg.category === 'music_offtopic'
                        ? 'rgba(255, 166, 43, 0.36)'
                        : 'rgba(168, 85, 247, 0.34)';
                ctx.beginPath();
                ctx.roundRect(x0, 2, x1 - x0, h - 4, 3);
                ctx.fill();
            }
        }

        for (let i = 0; i < n; ++i) {
            const distFromHead = Math.abs(i - headIdx);
            const liveBoost = distFromHead <= 3 ? this.energy * (1 - distFromHead / 4) * 0.55 : 0;
            const amp = Math.min(1, this.profile[i] + liveBoost);
            const barH = Math.max(3, amp * (h - 4));
            const x = i * step + (step - barW) * 0.5;
            const y = midY - barH / 2;

            if (i < headIdx) {
                ctx.fillStyle = `rgba(${rgb}, 0.95)`;
            } else if (i === headIdx) {
                ctx.fillStyle = secondary;
            } else {
                ctx.fillStyle = 'rgba(255, 255, 255, 0.22)';
            }

            ctx.beginPath();
            ctx.roundRect(x, y, barW, barH, 2);
            ctx.fill();
        }
    }

    drawFullVisualizer() {
        const canvas = this.visualizerCanvas;
        if (!canvas || canvas.closest('.hidden')) return;
        const ctx = canvas.getContext('2d');
        const w = canvas.width;
        const h = canvas.height;
        ctx.clearRect(0, 0, w, h);

        const rgb = this.cachedThemeRgb;
        const secondary = this.cachedSecondary;

        const bars = 48;
        const gap = 4;
        const bw = (w - gap * (bars - 1)) / bars;
        for (let i = 0; i < bars; ++i) {
            const raw = this.freqData ? (this.freqData[i + 1] || 0) / 255 : 0;
            const val = this.audioEl.paused ? 0.08 : Math.max(0.1, raw);
            const bh = val * (h - 6);
            const x = i * (bw + gap);
            const y = h - bh;

            const grad = ctx.createLinearGradient(0, y, 0, h);
            grad.addColorStop(0, secondary);
            grad.addColorStop(1, `rgba(${rgb}, 0.92)`);
            ctx.fillStyle = grad;
            ctx.beginPath();
            ctx.roundRect(x, y, bw, bh, 3);
            ctx.fill();
        }
    }

    startLoop() {
        const tick = (now) => {
            this.refreshThemeColors(false);
            const playing = Boolean(this.audioEl && !this.audioEl.paused);
            if (playing && this.analyser && this.freqData) {
                this.analyser.getByteFrequencyData(this.freqData);
                let bassSum = 0;
                for (let i = 1; i <= 7; ++i) bassSum += this.freqData[i];
                const bass = bassSum / (7 * 255);
                this.energy = this.energy * 0.72 + bass * 0.28;

                if (bass > 0.56 && bass - this.prevBass > 0.075 && now - this.lastBeatMs > 230) {
                    this.lastBeatMs = now;
                    this.spawnBeatRing();
                }
                this.prevBass = bass;
            } else {
                this.energy *= 0.88;
                if (this.energy < 0.002) this.energy = 0;
                this.prevBass = 0;
            }

            const root = document.documentElement;
            const clamped = Math.min(1, Math.max(0, this.energy));
            const energyStr = clamped.toFixed(2);
            const scaleStr = REDUCED_MOTION ? '1' : (1 + clamped * 0.032).toFixed(3);
            if (energyStr !== this.lastBeatEnergyStr) {
                this.lastBeatEnergyStr = energyStr;
                root.style.setProperty('--beat-energy', energyStr);
            }
            if (scaleStr !== this.lastBeatScaleStr) {
                this.lastBeatScaleStr = scaleStr;
                root.style.setProperty('--beat-scale', scaleStr);
            }

            if (playing || clamped > 0 || this.waveformDirty) {
                this.drawWaveform();
            }
            if (this.visualizerCanvas && !this.visualizerCanvas.closest('.hidden')) {
                this.drawFullVisualizer();
            }
            this.rafId = requestAnimationFrame(tick);
        };
        this.rafId = requestAnimationFrame(tick);
    }
}

const LIVE_THEMES = new Set([
    'cosmic-drift',
    'aurora-borealis',
    'cyber-rain',
    'sakura-breeze',
    'solar-ember',
    'abyssal-biolume',
    'velvet-synthwave',
    'emerald-matrix',
    'crimson-eclipse',
    'glacial-prism',
    'golden-mirage',
]);

export class ThemeBackdrop {
    constructor(canvas, getEnergy = () => 0) {
        this.canvas = canvas;
        this.getEnergy = getEnergy;
        this.mode = null;
        this.rafId = 0;
        this.width = 0;
        this.height = 0;
        this.dpr = 1;
        this.lastTime = 0;

        this.stars = [];
        this.asteroids = [];
        this.meteors = [];
        this.sparks = [];
        this.drops = [];
        this.bokeh = [];
        this.petals = [];
        this.embers = [];
        this.jellies = [];
        this.motes = [];
        this.columns = [];
        this.shards = [];
        this.orbiters = [];
        this.flashAlpha = 0;
        this.nextMeteorIn = 1.4;
        this.nextAsteroidIn = 0.8;

        this.onResize = () => {
            if (!this.mode) return;
            this.resize();
            this.seedScene(this.mode);
        };
        this.onVisibility = () => {
            if (!this.mode) return;
            if (document.hidden) {
                this.stopLoop();
            } else {
                this.lastTime = performance.now();
                this.startLoop();
            }
        };
    }

    setTheme(themeId) {
        const nextMode = LIVE_THEMES.has(themeId) ? themeId : null;
        if (nextMode === this.mode) return;
        const wasActive = Boolean(this.mode);
        this.mode = nextMode;
        if (!this.canvas) return;

        if (nextMode) {
            this.canvas.classList.remove('hidden');
            this.resize();
            this.seedScene(nextMode);
            if (!wasActive) {
                window.addEventListener('resize', this.onResize);
                document.addEventListener('visibilitychange', this.onVisibility);
            }
            this.lastTime = performance.now();
            if (REDUCED_MOTION) {
                this.stopLoop();
                this.render(0, this.lastTime * 0.001);
            } else {
                this.startLoop();
            }
        } else {
            this.stopLoop();
            if (wasActive) {
                window.removeEventListener('resize', this.onResize);
                document.removeEventListener('visibilitychange', this.onVisibility);
            }
            this.canvas.classList.add('hidden');
            const ctx = this.canvas.getContext('2d');
            if (ctx) ctx.clearRect(0, 0, this.canvas.width, this.canvas.height);
        }
    }

    resize() {
        this.dpr = Math.min(window.devicePixelRatio || 1, 2);
        this.width = Math.max(320, window.innerWidth);
        this.height = Math.max(240, window.innerHeight);
        this.canvas.width = Math.floor(this.width * this.dpr);
        this.canvas.height = Math.floor(this.height * this.dpr);
    }

    seedScene(mode) {
        this.stars = [];
        this.asteroids = [];
        this.meteors = [];
        this.sparks = [];
        this.drops = [];
        this.bokeh = [];
        this.petals = [];
        this.embers = [];
        this.jellies = [];
        this.motes = [];
        this.columns = [];
        this.shards = [];
        this.orbiters = [];
        this.flashAlpha = 0;

        if (mode === 'cosmic-drift') {
            this.seedStars(190, true);
            for (let i = 0; i < 3; i++) this.spawnAsteroid(true);
            this.spawnMeteor();
        } else if (mode === 'aurora-borealis') {
            this.seedStars(140, false);
            for (let i = 0; i < 42; i++) {
                this.motes.push({
                    x: Math.random() * this.width,
                    y: Math.random() * this.height,
                    r: 0.8 + Math.random() * 1.8,
                    vx: (Math.random() - 0.5) * 14,
                    vy: -6 - Math.random() * 14,
                    phase: Math.random() * Math.PI * 2,
                    color: Math.random() < 0.6 ? '110, 255, 224' : '196, 148, 255',
                });
            }
        } else if (mode === 'cyber-rain') {
            const bokehColors = ['0, 229, 255', '255, 42, 133', '132, 94, 247'];
            for (let i = 0; i < 16; i++) {
                this.bokeh.push({
                    x: Math.random() * this.width,
                    y: Math.random() * this.height,
                    r: 28 + Math.random() * 68,
                    vx: (Math.random() - 0.5) * 12,
                    vy: (Math.random() - 0.5) * 8,
                    phase: Math.random() * Math.PI * 2,
                    color: bokehColors[i % bokehColors.length],
                });
            }
            const dropCount = Math.min(180, Math.max(95, Math.floor(this.width / 8)));
            for (let i = 0; i < dropCount; i++) {
                const depth = Math.random();
                const speed = 420 + depth * 520;
                this.drops.push({
                    x: Math.random() * (this.width + 200),
                    y: Math.random() * this.height,
                    len: 16 + depth * 36,
                    vx: -speed * 0.22,
                    vy: speed,
                    alpha: 0.14 + depth * 0.42,
                    width: 0.7 + depth * 1.1,
                    color: Math.random() < 0.72 ? '0, 229, 255' : '255, 42, 133',
                });
            }
        } else if (mode === 'sakura-breeze') {
            this.seedStars(55, false);
            for (let i = 0; i < 48; i++) {
                const depth = Math.random();
                this.petals.push({
                    x: Math.random() * this.width,
                    y: Math.random() * this.height,
                    size: 4.5 + depth * 6.5,
                    vx: -24 - depth * 42,
                    vy: 18 + depth * 36,
                    rot: Math.random() * Math.PI * 2,
                    vrot: (Math.random() - 0.5) * 2.2,
                    flip: Math.random() * Math.PI * 2,
                    vflip: 1.4 + Math.random() * 2.4,
                    swayPhase: Math.random() * Math.PI * 2,
                    alpha: 0.35 + depth * 0.55,
                    pink: Math.random() < 0.68 ? '255, 166, 201' : '255, 214, 232',
                });
            }
            for (let i = 0; i < 24; i++) {
                this.motes.push({
                    x: Math.random() * this.width,
                    y: Math.random() * this.height,
                    r: 1.5 + Math.random() * 2.2,
                    vx: (Math.random() - 0.5) * 18,
                    vy: -8 - Math.random() * 14,
                    phase: Math.random() * Math.PI * 2,
                    color: '255, 220, 152',
                });
            }
        } else if (mode === 'solar-ember') {
            for (let i = 0; i < 95; i++) {
                const depth = Math.random();
                this.embers.push({
                    x: Math.random() * this.width,
                    y: Math.random() * this.height,
                    r: 1.0 + depth * 2.6,
                    vy: -(24 + depth * 64),
                    vx: (Math.random() - 0.5) * 22,
                    phase: Math.random() * Math.PI * 2,
                    sway: 12 + Math.random() * 28,
                    hot: Math.random(),
                });
            }
        } else if (mode === 'abyssal-biolume') {
            for (let i = 0; i < 7; i++) {
                const scale = 0.55 + Math.random() * 0.85;
                this.jellies.push({
                    x: Math.random() * this.width,
                    y: Math.random() * this.height,
                    scale,
                    vy: -(8 + Math.random() * 14),
                    vx: (Math.random() - 0.5) * 10,
                    phase: Math.random() * Math.PI * 2,
                    color: Math.random() < 0.6 ? '36, 216, 255' : '138, 114, 255',
                });
            }
            for (let i = 0; i < 85; i++) {
                this.motes.push({
                    x: Math.random() * this.width,
                    y: Math.random() * this.height,
                    r: 0.9 + Math.random() * 2.0,
                    vx: (Math.random() - 0.5) * 12,
                    vy: -(5 + Math.random() * 16),
                    phase: Math.random() * Math.PI * 2,
                    color: Math.random() < 0.65 ? '86, 232, 255' : '168, 146, 255',
                });
            }
        } else if (mode === 'velvet-synthwave') {
            this.seedStars(110, false);
        } else if (mode === 'emerald-matrix') {
            const colCount = Math.min(72, Math.max(24, Math.floor(this.width / 22)));
            const colW = this.width / colCount;
            for (let i = 0; i < colCount; i++) {
                this.columns.push({
                    x: (i + 0.5) * colW,
                    y: Math.random() * this.height,
                    speed: 140 + Math.random() * 280,
                    len: 90 + Math.random() * 190,
                    phase: Math.random() * Math.PI * 2,
                    cyan: Math.random() < 0.22,
                });
            }
        } else if (mode === 'crimson-eclipse') {
            this.seedStars(70, false);
            for (let i = 0; i < 64; i++) {
                this.orbiters.push({
                    angle: Math.random() * Math.PI * 2,
                    orbitFrac: 1.15 + Math.random() * 2.4,
                    speed: (0.18 + Math.random() * 0.55) * (Math.random() < 0.5 ? 1 : -1),
                    r: 1.1 + Math.random() * 2.4,
                    phase: Math.random() * Math.PI * 2,
                    amber: Math.random() < 0.45,
                });
            }
        } else if (mode === 'glacial-prism') {
            for (let i = 0; i < 38; i++) {
                const depth = Math.random();
                this.shards.push({
                    x: Math.random() * this.width,
                    y: Math.random() * this.height,
                    size: 7 + depth * 15,
                    vx: (Math.random() - 0.5) * 14,
                    vy: -(10 + depth * 26),
                    rot: Math.random() * Math.PI * 2,
                    vrot: (Math.random() - 0.5) * 0.9,
                    phase: Math.random() * Math.PI * 2,
                    alpha: 0.16 + depth * 0.28,
                    lavender: Math.random() < 0.42,
                });
            }
            for (let i = 0; i < 56; i++) {
                this.motes.push({
                    x: Math.random() * this.width,
                    y: Math.random() * this.height,
                    r: 0.8 + Math.random() * 1.8,
                    vx: (Math.random() - 0.5) * 10,
                    vy: -(6 + Math.random() * 14),
                    phase: Math.random() * Math.PI * 2,
                    color: Math.random() < 0.6 ? '110, 231, 255' : '196, 181, 253',
                });
            }
        } else if (mode === 'golden-mirage') {
            for (let i = 0; i < 78; i++) {
                this.motes.push({
                    x: Math.random() * this.width,
                    y: Math.random() * this.height,
                    r: 0.9 + Math.random() * 2.2,
                    vx: (Math.random() - 0.5) * 16,
                    vy: -(10 + Math.random() * 24),
                    phase: Math.random() * Math.PI * 2,
                    color: Math.random() < 0.65 ? '255, 209, 107' : '255, 123, 84',
                });
            }
        }
    }

    seedStars(maxCount, drift) {
        const count = Math.min(maxCount, Math.max(60, Math.floor((this.width * this.height) / 7600)));
        const tints = ['255,255,255', '196,218,255', '172,240,255', '224,204,255', '255,232,196'];
        this.stars = [];
        for (let i = 0; i < count; i++) {
            const depth = Math.random();
            const speed = drift ? 4 + depth * 22 : 0.8 + depth * 2.4;
            this.stars.push({
                x: Math.random() * this.width,
                y: Math.random() * this.height,
                r: 0.6 + depth * 1.5,
                vx: drift ? -speed * 0.32 : -speed * 0.2,
                vy: drift ? speed * 0.52 : 0,
                alpha: 0.26 + depth * 0.65,
                phase: Math.random() * Math.PI * 2,
                twinkleSpeed: 0.9 + Math.random() * 2.4,
                tint: tints[i % tints.length],
                depth,
            });
        }
    }

    spawnAsteroid(randomY = false) {
        const fromTop = randomY ? true : Math.random() < 0.72;
        const x = fromTop ? Math.random() * (this.width * 1.15) : this.width + 40;
        const y = randomY
            ? Math.random() * (this.height * 0.75)
            : (fromTop ? -36 - Math.random() * 60 : Math.random() * (this.height * 0.55));
        const radius = 5.5 + Math.random() * 9.5;
        const speed = 58 + Math.random() * 78;
        const angle = (118 + Math.random() * 22) * (Math.PI / 180);
        const verts = [];
        const sides = 7 + Math.floor(Math.random() * 4);
        for (let i = 0; i < sides; i++) {
            const a = (i / sides) * Math.PI * 2;
            const jitter = 0.72 + Math.random() * 0.42;
            verts.push({ x: Math.cos(a) * radius * jitter, y: Math.sin(a) * radius * jitter });
        }
        const hot = Math.random() < 0.55;
        this.asteroids.push({
            x, y,
            vx: Math.cos(angle) * speed,
            vy: Math.sin(angle) * speed,
            radius,
            rot: Math.random() * Math.PI * 2,
            vrot: (Math.random() - 0.5) * 2.4,
            verts,
            glowColor: hot ? '255, 138, 76' : '116, 198, 255',
            trailLen: 55 + radius * 7,
            sparkTimer: 0,
        });
    }

    spawnMeteor() {
        const x = this.width * (0.2 + Math.random() * 0.95);
        const y = -20 - Math.random() * 80;
        const speed = 420 + Math.random() * 340;
        const angle = (122 + Math.random() * 16) * (Math.PI / 180);
        const colors = ['156, 232, 255', '196, 178, 255', '255, 224, 176'];
        this.meteors.push({
            x, y,
            vx: Math.cos(angle) * speed,
            vy: Math.sin(angle) * speed,
            len: 95 + Math.random() * 110,
            life: 0,
            maxLife: 0.9 + Math.random() * 0.8,
            color: colors[Math.floor(Math.random() * colors.length)],
        });
    }

    startLoop() {
        if (this.rafId) return;
        const frame = (now) => {
            if (!this.mode || document.hidden) {
                this.rafId = 0;
                return;
            }
            const dt = Math.min(0.05, Math.max(0.001, (now - this.lastTime) / 1000));
            this.lastTime = now;
            this.render(dt, now * 0.001);
            this.rafId = requestAnimationFrame(frame);
        };
        this.rafId = requestAnimationFrame(frame);
    }

    stopLoop() {
        if (this.rafId) {
            cancelAnimationFrame(this.rafId);
            this.rafId = 0;
        }
    }

    drawStars(ctx, dt, t, energy, speedBoost) {
        const w = this.width;
        const h = this.height;
        for (let i = 0; i < this.stars.length; i++) {
            const s = this.stars[i];
            if (dt > 0) {
                s.x += s.vx * dt * speedBoost;
                s.y += s.vy * dt * speedBoost;
                if (s.x < -4) s.x = w + 4;
                if (s.y > h + 4) {
                    s.y = -4;
                    s.x = Math.random() * w;
                }
            }
            const twinkle = 0.62 + 0.38 * Math.sin(t * s.twinkleSpeed + s.phase);
            const alpha = Math.min(1, s.alpha * twinkle + energy * 0.14 * s.depth);
            ctx.fillStyle = `rgba(${s.tint}, ${alpha.toFixed(3)})`;
            ctx.beginPath();
            ctx.arc(s.x, s.y, s.r, 0, Math.PI * 2);
            ctx.fill();
            if (s.r > 1.75) {
                ctx.fillStyle = `rgba(${s.tint}, ${(alpha * 0.22).toFixed(3)})`;
                ctx.beginPath();
                ctx.arc(s.x, s.y, s.r * 2.8, 0, Math.PI * 2);
                ctx.fill();
            }
        }
    }

    drawMotes(ctx, dt, t, energy) {
        const w = this.width;
        const h = this.height;
        for (let i = 0; i < this.motes.length; i++) {
            const m = this.motes[i];
            if (dt > 0) {
                m.x += (m.vx + Math.sin(t * 0.9 + m.phase) * 10) * dt;
                m.y += m.vy * dt * (1 + energy * 0.45);
                if (m.y < -12) {
                    m.y = h + 12;
                    m.x = Math.random() * w;
                }
                if (m.x < -12) m.x = w + 12;
                if (m.x > w + 12) m.x = -12;
            }
            const pulse = 0.45 + 0.55 * Math.sin(t * 2.2 + m.phase);
            const alpha = Math.min(1, (0.35 + energy * 0.25) * pulse);
            const glow = ctx.createRadialGradient(m.x, m.y, 0, m.x, m.y, m.r * 3.8);
            glow.addColorStop(0, `rgba(${m.color}, ${alpha.toFixed(3)})`);
            glow.addColorStop(1, `rgba(${m.color}, 0)`);
            ctx.fillStyle = glow;
            ctx.beginPath();
            ctx.arc(m.x, m.y, m.r * 3.8, 0, Math.PI * 2);
            ctx.fill();
        }
    }

    renderCosmic(ctx, dt, t, energy) {
        const h = this.height;
        this.drawStars(ctx, dt, t, energy, 1 + energy * 0.65);

        if (dt > 0) {
            this.nextMeteorIn -= dt;
            if (this.nextMeteorIn <= 0 && this.meteors.length < 3) {
                this.spawnMeteor();
                this.nextMeteorIn = 2.2 + Math.random() * 3.8;
            }
        }
        for (let i = this.meteors.length - 1; i >= 0; i--) {
            const m = this.meteors[i];
            m.life += dt;
            m.x += m.vx * dt;
            m.y += m.vy * dt;
            const prog = m.life / m.maxLife;
            if (prog >= 1 || m.x < -200 || m.y > h + 200) {
                this.meteors.splice(i, 1);
                continue;
            }
            const fade = Math.sin(prog * Math.PI);
            const mag = Math.hypot(m.vx, m.vy) || 1;
            const tx = m.x - (m.vx / mag) * m.len;
            const ty = m.y - (m.vy / mag) * m.len;
            const grad = ctx.createLinearGradient(m.x, m.y, tx, ty);
            grad.addColorStop(0, `rgba(255, 255, 255, ${(0.95 * fade).toFixed(3)})`);
            grad.addColorStop(0.28, `rgba(${m.color}, ${(0.65 * fade).toFixed(3)})`);
            grad.addColorStop(1, `rgba(${m.color}, 0)`);
            ctx.strokeStyle = grad;
            ctx.lineWidth = 2.1;
            ctx.lineCap = 'round';
            ctx.beginPath();
            ctx.moveTo(m.x, m.y);
            ctx.lineTo(tx, ty);
            ctx.stroke();
            ctx.fillStyle = `rgba(255, 255, 255, ${(0.95 * fade).toFixed(3)})`;
            ctx.beginPath();
            ctx.arc(m.x, m.y, 2.2, 0, Math.PI * 2);
            ctx.fill();
        }

        if (dt > 0) {
            this.nextAsteroidIn -= dt;
            if (this.nextAsteroidIn <= 0 && this.asteroids.length < 6) {
                this.spawnAsteroid(false);
                this.nextAsteroidIn = 1.6 + Math.random() * 2.6;
            }
        }
        for (let i = this.asteroids.length - 1; i >= 0; i--) {
            const a = this.asteroids[i];
            a.x += a.vx * dt * (1 + energy * 0.25);
            a.y += a.vy * dt * (1 + energy * 0.25);
            a.rot += a.vrot * dt;
            if (a.x < -160 || a.y > h + 160) {
                this.asteroids.splice(i, 1);
                continue;
            }
            if (dt > 0) {
                a.sparkTimer -= dt;
                if (a.sparkTimer <= 0 && this.sparks.length < 48) {
                    a.sparkTimer = 0.08 + Math.random() * 0.1;
                    this.sparks.push({
                        x: a.x + (Math.random() - 0.5) * a.radius,
                        y: a.y + (Math.random() - 0.5) * a.radius,
                        vx: -a.vx * 0.18 + (Math.random() - 0.5) * 24,
                        vy: -a.vy * 0.18 + (Math.random() - 0.5) * 24,
                        r: 1 + Math.random() * 1.6,
                        life: 0,
                        maxLife: 0.45 + Math.random() * 0.45,
                        color: a.glowColor,
                    });
                }
            }
            const mag = Math.hypot(a.vx, a.vy) || 1;
            const tailX = a.x - (a.vx / mag) * a.trailLen;
            const tailY = a.y - (a.vy / mag) * a.trailLen;
            const tGrad = ctx.createLinearGradient(a.x, a.y, tailX, tailY);
            tGrad.addColorStop(0, `rgba(${a.glowColor}, 0.38)`);
            tGrad.addColorStop(0.5, `rgba(${a.glowColor}, 0.12)`);
            tGrad.addColorStop(1, `rgba(${a.glowColor}, 0)`);
            ctx.strokeStyle = tGrad;
            ctx.lineWidth = a.radius * 1.15;
            ctx.lineCap = 'round';
            ctx.beginPath();
            ctx.moveTo(a.x, a.y);
            ctx.lineTo(tailX, tailY);
            ctx.stroke();

            ctx.save();
            ctx.translate(a.x, a.y);
            ctx.rotate(a.rot);
            ctx.beginPath();
            for (let v = 0; v < a.verts.length; v++) {
                const pt = a.verts[v];
                if (v === 0) ctx.moveTo(pt.x, pt.y);
                else ctx.lineTo(pt.x, pt.y);
            }
            ctx.closePath();
            const rockGrad = ctx.createRadialGradient(-a.radius * 0.3, -a.radius * 0.3, 1, 0, 0, a.radius * 1.25);
            rockGrad.addColorStop(0, '#7884a8');
            rockGrad.addColorStop(0.55, '#333b56');
            rockGrad.addColorStop(1, '#141828');
            ctx.fillStyle = rockGrad;
            ctx.fill();
            ctx.strokeStyle = `rgba(${a.glowColor}, 0.55)`;
            ctx.lineWidth = 1.2;
            ctx.stroke();
            ctx.restore();
        }

        for (let i = this.sparks.length - 1; i >= 0; i--) {
            const sp = this.sparks[i];
            sp.life += dt;
            sp.x += sp.vx * dt;
            sp.y += sp.vy * dt;
            if (sp.life >= sp.maxLife) {
                this.sparks.splice(i, 1);
                continue;
            }
            const alpha = (1 - sp.life / sp.maxLife) * 0.72;
            ctx.fillStyle = `rgba(${sp.color}, ${alpha.toFixed(3)})`;
            ctx.beginPath();
            ctx.arc(sp.x, sp.y, sp.r, 0, Math.PI * 2);
            ctx.fill();
        }
    }

    renderAurora(ctx, dt, t, energy) {
        const w = this.width;
        const h = this.height;
        this.drawStars(ctx, dt, t, energy, 1);

        const bands = [
            { yBase: h * 0.24, amp: 52, freq: 0.0032, speed: 0.42, c1: '46, 242, 184', c2: '34, 211, 238', height: h * 0.36, alpha: 0.2 },
            { yBase: h * 0.34, amp: 68, freq: 0.0024, speed: -0.34, c1: '56, 232, 255', c2: '168, 85, 247', height: h * 0.4, alpha: 0.17 },
            { yBase: h * 0.18, amp: 38, freq: 0.0044, speed: 0.58, c1: '168, 85, 247', c2: '236, 72, 153', height: h * 0.28, alpha: 0.14 },
        ];

        ctx.save();
        ctx.globalCompositeOperation = 'lighter';
        for (let b = 0; b < bands.length; b++) {
            const band = bands[b];
            const boost = 1 + energy * 0.55;
            const grad = ctx.createLinearGradient(0, band.yBase - 80, 0, band.yBase + band.height);
            grad.addColorStop(0, `rgba(${band.c1}, 0)`);
            grad.addColorStop(0.32, `rgba(${band.c1}, ${(band.alpha * boost).toFixed(3)})`);
            grad.addColorStop(0.68, `rgba(${band.c2}, ${(band.alpha * 0.7 * boost).toFixed(3)})`);
            grad.addColorStop(1, `rgba(${band.c2}, 0)`);

            ctx.fillStyle = grad;
            ctx.beginPath();
            const step = 36;
            for (let x = 0; x <= w + step; x += step) {
                const wave =
                    Math.sin(x * band.freq + t * band.speed + b * 1.7) * band.amp +
                    Math.cos(x * band.freq * 1.9 - t * band.speed * 0.7) * (band.amp * 0.38);
                const y = band.yBase + wave;
                if (x === 0) ctx.moveTo(x, y);
                else ctx.lineTo(x, y);
            }
            ctx.lineTo(w + step, band.yBase + band.height);
            ctx.lineTo(0, band.yBase + band.height);
            ctx.closePath();
            ctx.fill();
        }
        ctx.restore();

        this.drawMotes(ctx, dt, t, energy);
    }

    renderCyberRain(ctx, dt, t, energy) {
        const w = this.width;
        const h = this.height;

        // Soft drifting neon city bokeh
        for (let i = 0; i < this.bokeh.length; i++) {
            const bk = this.bokeh[i];
            if (dt > 0) {
                bk.x += bk.vx * dt;
                bk.y += bk.vy * dt;
                if (bk.x < -bk.r) bk.x = w + bk.r;
                if (bk.x > w + bk.r) bk.x = -bk.r;
                if (bk.y < -bk.r) bk.y = h + bk.r;
                if (bk.y > h + bk.r) bk.y = -bk.r;
            }
            const pulse = 0.055 + 0.03 * Math.sin(t * 1.1 + bk.phase) + energy * 0.035;
            const g = ctx.createRadialGradient(bk.x, bk.y, 0, bk.x, bk.y, bk.r);
            g.addColorStop(0, `rgba(${bk.color}, ${pulse.toFixed(3)})`);
            g.addColorStop(1, `rgba(${bk.color}, 0)`);
            ctx.fillStyle = g;
            ctx.beginPath();
            ctx.arc(bk.x, bk.y, bk.r, 0, Math.PI * 2);
            ctx.fill();
        }

        // Occasional subtle neon lightning shimmer on bass spikes
        if (energy > 0.62 && Math.random() < 0.06) {
            this.flashAlpha = Math.max(this.flashAlpha, 0.12);
        }
        if (this.flashAlpha > 0.002) {
            ctx.fillStyle = `rgba(120, 228, 255, ${this.flashAlpha.toFixed(3)})`;
            ctx.fillRect(0, 0, w, h);
            this.flashAlpha *= Math.pow(0.06, dt);
        }

        // Angled neon rain streaks
        const speedMul = 1 + energy * 0.45;
        ctx.lineCap = 'round';
        for (let i = 0; i < this.drops.length; i++) {
            const d = this.drops[i];
            if (dt > 0) {
                d.x += d.vx * dt * speedMul;
                d.y += d.vy * dt * speedMul;
                if (d.y > h + d.len || d.x < -60) {
                    d.y = -d.len - Math.random() * 140;
                    d.x = Math.random() * (w + 220);
                }
            }
            const mag = Math.hypot(d.vx, d.vy) || 1;
            const tx = d.x - (d.vx / mag) * d.len;
            const ty = d.y - (d.vy / mag) * d.len;
            const grad = ctx.createLinearGradient(d.x, d.y, tx, ty);
            grad.addColorStop(0, `rgba(${d.color}, ${Math.min(0.85, d.alpha + energy * 0.2).toFixed(3)})`);
            grad.addColorStop(1, `rgba(${d.color}, 0)`);
            ctx.strokeStyle = grad;
            ctx.lineWidth = d.width;
            ctx.beginPath();
            ctx.moveTo(d.x, d.y);
            ctx.lineTo(tx, ty);
            ctx.stroke();
        }
    }

    renderSakura(ctx, dt, t, energy) {
        const w = this.width;
        const h = this.height;
        this.drawStars(ctx, dt, t, energy, 0.6);

        // Soft moon halo in upper-right sky
        const mx = w * 0.82;
        const my = h * 0.16;
        const halo = ctx.createRadialGradient(mx, my, 8, mx, my, 150);
        halo.addColorStop(0, 'rgba(255, 232, 206, 0.22)');
        halo.addColorStop(0.35, 'rgba(255, 178, 210, 0.08)');
        halo.addColorStop(1, 'rgba(255, 143, 184, 0)');
        ctx.fillStyle = halo;
        ctx.beginPath();
        ctx.arc(mx, my, 150, 0, Math.PI * 2);
        ctx.fill();

        // Swirling cherry blossom petals
        const windBoost = 1 + energy * 0.4;
        for (let i = 0; i < this.petals.length; i++) {
            const p = this.petals[i];
            if (dt > 0) {
                const gust = Math.sin(t * 0.8 + p.swayPhase) * 24;
                p.x += (p.vx + gust) * dt * windBoost;
                p.y += p.vy * dt * windBoost;
                p.rot += p.vrot * dt;
                p.flip += p.vflip * dt;
                if (p.y > h + 24 || p.x < -40) {
                    p.y = -20 - Math.random() * 80;
                    p.x = Math.random() * (w + 180);
                }
            }
            const scaleY = 0.35 + Math.abs(Math.cos(p.flip)) * 0.65;
            ctx.save();
            ctx.translate(p.x, p.y);
            ctx.rotate(p.rot);
            ctx.scale(1, scaleY);
            ctx.fillStyle = `rgba(${p.pink}, ${p.alpha.toFixed(3)})`;
            ctx.beginPath();
            ctx.moveTo(0, -p.size);
            ctx.bezierCurveTo(p.size * 0.85, -p.size * 0.55, p.size * 0.75, p.size * 0.65, 0, p.size);
            ctx.bezierCurveTo(-p.size * 0.75, p.size * 0.65, -p.size * 0.85, -p.size * 0.55, 0, -p.size);
            ctx.fill();
            ctx.restore();
        }

        // Warm fireflies
        this.drawMotes(ctx, dt, t, energy);
    }

    renderSolarEmber(ctx, dt, t, energy) {
        const w = this.width;
        const h = this.height;

        // Bottom furnace heat glow
        const furnace = ctx.createLinearGradient(0, h, 0, h * 0.45);
        furnace.addColorStop(0, `rgba(255, 92, 32, ${(0.22 + energy * 0.16).toFixed(3)})`);
        furnace.addColorStop(0.45, `rgba(255, 148, 48, ${(0.07 + energy * 0.06).toFixed(3)})`);
        furnace.addColorStop(1, 'rgba(255, 106, 43, 0)');
        ctx.fillStyle = furnace;
        ctx.fillRect(0, h * 0.45, w, h * 0.55);

        const riseBoost = 1 + energy * 0.85;
        for (let i = 0; i < this.embers.length; i++) {
            const e = this.embers[i];
            if (dt > 0) {
                e.y += e.vy * dt * riseBoost;
                e.x += (e.vx + Math.sin(t * 1.8 + e.phase) * e.sway) * dt;
                if (e.y < -20) {
                    e.y = h + 10 + Math.random() * 60;
                    e.x = Math.random() * w;
                }
                if (e.x < -20) e.x = w + 20;
                if (e.x > w + 20) e.x = -20;
            }
            const lifeFade = Math.max(0, Math.min(1, (e.y / h) * 1.15));
            const flicker = 0.65 + 0.35 * Math.sin(t * 7.5 + e.phase);
            const alpha = Math.min(1, (0.35 + lifeFade * 0.65) * flicker);
            const color = e.hot > 0.45 ? '255, 186, 74' : '255, 96, 42';

            const glow = ctx.createRadialGradient(e.x, e.y, 0, e.x, e.y, e.r * 3.8);
            glow.addColorStop(0, `rgba(255, 240, 200, ${alpha.toFixed(3)})`);
            glow.addColorStop(0.35, `rgba(${color}, ${(alpha * 0.7).toFixed(3)})`);
            glow.addColorStop(1, `rgba(${color}, 0)`);
            ctx.fillStyle = glow;
            ctx.beginPath();
            ctx.arc(e.x, e.y, e.r * 3.8, 0, Math.PI * 2);
            ctx.fill();
        }
    }

    renderAbyssal(ctx, dt, t, energy) {
        const w = this.width;
        const h = this.height;

        // Swaying underwater light rays from above
        ctx.save();
        ctx.globalCompositeOperation = 'lighter';
        for (let i = 0; i < 5; i++) {
            const baseX = w * (0.14 + i * 0.18) + Math.sin(t * 0.32 + i * 1.3) * 48;
            const spread = 80 + i * 18;
            const rayGrad = ctx.createLinearGradient(baseX, 0, baseX + 120, h * 0.85);
            rayGrad.addColorStop(0, `rgba(64, 224, 255, ${(0.08 + energy * 0.05).toFixed(3)})`);
            rayGrad.addColorStop(1, 'rgba(36, 216, 255, 0)');
            ctx.fillStyle = rayGrad;
            ctx.beginPath();
            ctx.moveTo(baseX - spread * 0.45, 0);
            ctx.lineTo(baseX + spread * 0.45, 0);
            ctx.lineTo(baseX + spread * 1.5, h * 0.9);
            ctx.lineTo(baseX - spread * 0.2, h * 0.9);
            ctx.closePath();
            ctx.fill();
        }
        ctx.restore();

        // Pulsing translucent bioluminescent jellyfish
        for (let i = 0; i < this.jellies.length; i++) {
            const j = this.jellies[i];
            const pulse = Math.sin(t * 1.9 + j.phase);
            if (dt > 0) {
                j.y += (j.vy * (0.75 + Math.max(0, pulse) * 0.65)) * dt * (1 + energy * 0.35);
                j.x += (j.vx + Math.sin(t * 0.6 + j.phase) * 9) * dt;
                if (j.y < -90) {
                    j.y = h + 90;
                    j.x = Math.random() * w;
                }
                if (j.x < -70) j.x = w + 70;
                if (j.x > w + 70) j.x = -70;
            }

            const rx = (22 + pulse * 3.5) * j.scale;
            const ry = (15 - pulse * 2.2) * j.scale;
            const glowAlpha = 0.24 + (pulse * 0.5 + 0.5) * 0.14 + energy * 0.14;

            ctx.save();
            ctx.translate(j.x, j.y);

            // Trailing tentacles
            ctx.strokeStyle = `rgba(${j.color}, ${(glowAlpha * 0.65).toFixed(3)})`;
            ctx.lineWidth = 1.2 * j.scale;
            for (let k = -2; k <= 2; k++) {
                const ox = k * rx * 0.32;
                ctx.beginPath();
                ctx.moveTo(ox, 2);
                const sway1 = Math.sin(t * 2.4 + j.phase + k) * 9 * j.scale;
                const sway2 = Math.cos(t * 1.9 + j.phase + k * 0.7) * 13 * j.scale;
                ctx.bezierCurveTo(ox + sway1, 18 * j.scale, ox - sway2, 34 * j.scale, ox + sway2 * 0.7, 52 * j.scale);
                ctx.stroke();
            }

            // Translucent bell dome
            const bellGrad = ctx.createRadialGradient(0, -ry * 0.35, 2, 0, 0, rx * 1.3);
            bellGrad.addColorStop(0, `rgba(220, 250, 255, ${(glowAlpha * 1.3).toFixed(3)})`);
            bellGrad.addColorStop(0.55, `rgba(${j.color}, ${glowAlpha.toFixed(3)})`);
            bellGrad.addColorStop(1, `rgba(${j.color}, 0.04)`);
            ctx.fillStyle = bellGrad;
            ctx.beginPath();
            ctx.ellipse(0, 0, rx, ry, 0, Math.PI, 0, false);
            ctx.quadraticCurveTo(0, ry * 0.35, -rx, 0);
            ctx.fill();
            ctx.restore();
        }

        this.drawMotes(ctx, dt, t, energy);
    }

    renderVelvetSynthwave(ctx, dt, t, energy) {
        const w = this.width;
        const h = this.height;
        const horizonY = h * 0.56;
        const pulse = 1 + energy * 0.24;

        ctx.save();
        ctx.beginPath();
        ctx.rect(0, 0, w, horizonY);
        ctx.clip();
        this.drawStars(ctx, dt, t, energy, 0.4);
        ctx.restore();

        const sunR = Math.min(w, h) * 0.2 * pulse;
        const sunY = horizonY - sunR * 0.22;
        const glow = ctx.createRadialGradient(w * 0.5, sunY, sunR * 0.2, w * 0.5, sunY, sunR * 2.5);
        glow.addColorStop(0, `rgba(255, 179, 71, ${(0.28 + energy * 0.14).toFixed(3)})`);
        glow.addColorStop(0.45, `rgba(255, 79, 216, ${(0.22 + energy * 0.12).toFixed(3)})`);
        glow.addColorStop(1, 'rgba(9, 4, 20, 0)');
        ctx.fillStyle = glow;
        ctx.beginPath();
        ctx.arc(w * 0.5, sunY, sunR * 2.5, 0, Math.PI * 2);
        ctx.fill();

        ctx.save();
        ctx.beginPath();
        ctx.arc(w * 0.5, sunY, sunR, 0, Math.PI * 2);
        ctx.clip();
        const sunGrad = ctx.createLinearGradient(0, sunY - sunR, 0, sunY + sunR);
        sunGrad.addColorStop(0, 'rgba(255, 208, 102, 0.92)');
        sunGrad.addColorStop(0.55, 'rgba(255, 79, 216, 0.84)');
        sunGrad.addColorStop(1, 'rgba(130, 32, 240, 0.5)');
        ctx.fillStyle = sunGrad;
        ctx.fillRect(w * 0.5 - sunR, sunY - sunR, sunR * 2, sunR * 2);
        ctx.fillStyle = '#090414';
        for (let s = 0; s < 6; s++) {
            const sliceY = sunY + sunR * (0.04 + s * 0.14);
            ctx.fillRect(w * 0.5 - sunR, sliceY, sunR * 2, 2.2 + s * 1.9);
        }
        ctx.restore();

        const haze = ctx.createLinearGradient(0, horizonY - 24, 0, horizonY + 34);
        haze.addColorStop(0, 'rgba(255, 79, 216, 0)');
        haze.addColorStop(0.5, `rgba(255, 79, 216, ${(0.26 + energy * 0.2).toFixed(3)})`);
        haze.addColorStop(1, 'rgba(255, 79, 216, 0)');
        ctx.fillStyle = haze;
        ctx.fillRect(0, horizonY - 24, w, 58);

        ctx.lineWidth = 1.15;
        ctx.strokeStyle = `rgba(255, 79, 216, ${(0.24 + energy * 0.22).toFixed(3)})`;
        for (let i = -10; i <= 10; i++) {
            const topX = w * 0.5 + i * (w * 0.04);
            const botX = w * 0.5 + i * (w * 0.22);
            ctx.beginPath();
            ctx.moveTo(topX, horizonY);
            ctx.lineTo(botX, h);
            ctx.stroke();
        }
        for (let j = 0; j < 12; j++) {
            const frac = ((j / 12) + t * (0.22 + energy * 0.08)) % 1;
            const y = horizonY + frac * frac * (h - horizonY);
            ctx.strokeStyle = `rgba(255, 179, 71, ${(0.08 + frac * (0.28 + energy * 0.14)).toFixed(3)})`;
            ctx.beginPath();
            ctx.moveTo(0, y);
            ctx.lineTo(w, y);
            ctx.stroke();
        }
    }

    renderEmeraldMatrix(ctx, dt, t, energy) {
        const w = this.width;
        const h = this.height;
        const speedMul = 1 + energy * 0.75;

        const topGlow = ctx.createLinearGradient(0, 0, 0, h * 0.35);
        topGlow.addColorStop(0, `rgba(0, 245, 155, ${(0.12 + energy * 0.09).toFixed(3)})`);
        topGlow.addColorStop(1, 'rgba(0, 245, 155, 0)');
        ctx.fillStyle = topGlow;
        ctx.fillRect(0, 0, w, h * 0.35);

        for (let i = 0; i < this.columns.length; i++) {
            const c = this.columns[i];
            if (dt > 0) {
                c.y += c.speed * dt * speedMul;
                if (c.y - c.len > h) {
                    c.y = -20 - Math.random() * 140;
                    c.speed = 140 + Math.random() * 280;
                    c.len = 90 + Math.random() * 190;
                }
            }
            const rgb = c.cyan ? '56, 242, 255' : '0, 245, 155';
            const grad = ctx.createLinearGradient(c.x, c.y - c.len, c.x, c.y);
            grad.addColorStop(0, `rgba(${rgb}, 0)`);
            grad.addColorStop(0.7, `rgba(${rgb}, ${(0.28 + energy * 0.16).toFixed(3)})`);
            grad.addColorStop(1, `rgba(${rgb}, ${(0.76 + energy * 0.18).toFixed(3)})`);
            ctx.strokeStyle = grad;
            ctx.lineWidth = 2.4;
            ctx.beginPath();
            ctx.moveTo(c.x, c.y - c.len);
            ctx.lineTo(c.x, c.y);
            ctx.stroke();

            const segCount = 7;
            const segStep = c.len / segCount;
            for (let s = 1; s < segCount; s++) {
                const sy = c.y - s * segStep;
                const blink = 0.45 + 0.55 * Math.sin(t * 7.0 + c.phase + s * 1.9);
                const alpha = (1 - s / segCount) * 0.5 * blink;
                ctx.fillStyle = `rgba(${rgb}, ${alpha.toFixed(3)})`;
                ctx.fillRect(c.x - 2.2, sy, 4.4, 2.2);
            }

            ctx.fillStyle = 'rgba(225, 255, 242, 0.9)';
            ctx.fillRect(c.x - 2.4, c.y - 2.5, 4.8, 5);
        }
    }

    renderCrimsonEclipse(ctx, dt, t, energy) {
        const w = this.width;
        const h = this.height;
        const cx = w * 0.5;
        const cy = h * 0.38;
        const discR = Math.min(w, h) * 0.145;
        const pulse = 1 + energy * 0.22;

        this.drawStars(ctx, dt, t, energy, 0.35);

        const outer = ctx.createRadialGradient(cx, cy, discR * 0.85, cx, cy, discR * 3.4 * pulse);
        outer.addColorStop(0, `rgba(255, 148, 77, ${(0.42 + energy * 0.22).toFixed(3)})`);
        outer.addColorStop(0.28, `rgba(255, 46, 76, ${(0.3 + energy * 0.16).toFixed(3)})`);
        outer.addColorStop(1, 'rgba(13, 3, 6, 0)');
        ctx.fillStyle = outer;
        ctx.beginPath();
        ctx.arc(cx, cy, discR * 3.4 * pulse, 0, Math.PI * 2);
        ctx.fill();

        for (let ring = 0; ring < 3; ring++) {
            const r = discR * (1.06 + ring * 0.26) * (1 + energy * (0.14 + ring * 0.05));
            const start = t * (0.35 + ring * 0.24) + ring * 2.1;
            ctx.strokeStyle = ring === 0
                ? `rgba(255, 148, 77, ${(0.58 + energy * 0.24).toFixed(3)})`
                : `rgba(255, 46, 76, ${(0.34 - ring * 0.08 + energy * 0.14).toFixed(3)})`;
            ctx.lineWidth = ring === 0 ? 2.6 : 1.5;
            ctx.beginPath();
            ctx.arc(cx, cy, r, start, start + Math.PI * 1.48);
            ctx.stroke();
        }

        ctx.fillStyle = '#0d0306';
        ctx.beginPath();
        ctx.arc(cx, cy, discR, 0, Math.PI * 2);
        ctx.fill();

        for (let i = 0; i < this.orbiters.length; i++) {
            const o = this.orbiters[i];
            if (dt > 0) {
                o.angle += o.speed * dt * (1 + energy * 0.85);
            }
            const orbitR = discR * o.orbitFrac * (1 + energy * 0.1);
            const px = cx + Math.cos(o.angle) * orbitR;
            const py = cy + Math.sin(o.angle) * orbitR * 0.72;
            const flicker = 0.45 + 0.55 * Math.sin(t * 3.2 + o.phase);
            const rgb = o.amber ? '255, 148, 77' : '255, 46, 76';
            const glow = ctx.createRadialGradient(px, py, 0, px, py, o.r * 3.4);
            glow.addColorStop(0, `rgba(255, 232, 216, ${(0.85 * flicker).toFixed(3)})`);
            glow.addColorStop(0.4, `rgba(${rgb}, ${(0.58 * flicker).toFixed(3)})`);
            glow.addColorStop(1, `rgba(${rgb}, 0)`);
            ctx.fillStyle = glow;
            ctx.beginPath();
            ctx.arc(px, py, o.r * 3.4, 0, Math.PI * 2);
            ctx.fill();
        }
    }

    renderGlacialPrism(ctx, dt, t, energy) {
        const w = this.width;
        const h = this.height;

        ctx.save();
        ctx.globalCompositeOperation = 'lighter';
        for (let b = 0; b < 4; b++) {
            const bx = w * (0.12 + b * 0.26) + Math.sin(t * 0.34 + b * 1.5) * 44;
            const beamW = 72 + b * 16;
            const rgb = b % 2 === 0 ? '110, 231, 255' : '196, 181, 253';
            const grad = ctx.createLinearGradient(bx, 0, bx + 160, h);
            grad.addColorStop(0, `rgba(${rgb}, ${(0.09 + energy * 0.06).toFixed(3)})`);
            grad.addColorStop(0.55, `rgba(${rgb}, ${(0.04 + energy * 0.04).toFixed(3)})`);
            grad.addColorStop(1, `rgba(${rgb}, 0)`);
            ctx.fillStyle = grad;
            ctx.beginPath();
            ctx.moveTo(bx - beamW * 0.5, 0);
            ctx.lineTo(bx + beamW * 0.5, 0);
            ctx.lineTo(bx + beamW * 2.1, h);
            ctx.lineTo(bx + beamW * 0.7, h);
            ctx.closePath();
            ctx.fill();
        }
        ctx.restore();

        for (let i = 0; i < this.shards.length; i++) {
            const sh = this.shards[i];
            if (dt > 0) {
                sh.x += (sh.vx + Math.sin(t * 0.7 + sh.phase) * 9) * dt;
                sh.y += sh.vy * dt * (1 + energy * 0.45);
                sh.rot += sh.vrot * dt;
                if (sh.y < -30) {
                    sh.y = h + 30;
                    sh.x = Math.random() * w;
                }
                if (sh.x < -30) sh.x = w + 30;
                if (sh.x > w + 30) sh.x = -30;
            }
            const sz = sh.size * (1 + energy * 0.14);
            const rgb = sh.lavender ? '196, 181, 253' : '110, 231, 255';
            ctx.save();
            ctx.translate(sh.x, sh.y);
            ctx.rotate(sh.rot);
            ctx.fillStyle = `rgba(${rgb}, ${sh.alpha.toFixed(3)})`;
            ctx.strokeStyle = `rgba(${rgb}, ${Math.min(0.85, sh.alpha + 0.34).toFixed(3)})`;
            ctx.lineWidth = 1.1;
            ctx.beginPath();
            ctx.moveTo(0, -sz);
            ctx.lineTo(sz * 0.58, 0);
            ctx.lineTo(0, sz);
            ctx.lineTo(-sz * 0.58, 0);
            ctx.closePath();
            ctx.fill();
            ctx.stroke();
            ctx.restore();
        }

        this.drawMotes(ctx, dt, t, energy);
    }

    renderGoldenMirage(ctx, dt, t, energy) {
        const w = this.width;
        const h = this.height;
        const pulse = 1 + energy * 0.22;

        const sunX = w * 0.52;
        const sunY = h * 0.24;
        const sunGlow = ctx.createRadialGradient(sunX, sunY, 12, sunX, sunY, Math.min(w, h) * 0.45 * pulse);
        sunGlow.addColorStop(0, `rgba(255, 224, 138, ${(0.24 + energy * 0.12).toFixed(3)})`);
        sunGlow.addColorStop(0.45, `rgba(245, 185, 66, ${(0.12 + energy * 0.08).toFixed(3)})`);
        sunGlow.addColorStop(1, 'rgba(14, 9, 4, 0)');
        ctx.fillStyle = sunGlow;
        ctx.beginPath();
        ctx.arc(sunX, sunY, Math.min(w, h) * 0.45 * pulse, 0, Math.PI * 2);
        ctx.fill();

        const dunes = [
            { yFrac: 0.62, amp: 24, freq: 0.0042, speed: 0.35, c1: '245, 185, 66', alpha: 0.2 },
            { yFrac: 0.72, amp: 30, freq: 0.0056, speed: -0.28, c1: '255, 123, 84', alpha: 0.18 },
            { yFrac: 0.83, amp: 22, freq: 0.0068, speed: 0.44, c1: '255, 209, 107', alpha: 0.15 },
        ];
        for (let d = 0; d < dunes.length; d++) {
            const dune = dunes[d];
            const baseY = h * dune.yFrac;
            ctx.beginPath();
            ctx.moveTo(0, h);
            for (let x = 0; x <= w + 28; x += 28) {
                const wave =
                    Math.sin(x * dune.freq + t * dune.speed + d * 1.6) * dune.amp * pulse +
                    Math.cos(x * dune.freq * 1.8 - t * dune.speed * 0.6) * (dune.amp * 0.35);
                ctx.lineTo(x, baseY + wave);
            }
            ctx.lineTo(w + 28, h);
            ctx.closePath();
            const grad = ctx.createLinearGradient(0, baseY - 36, 0, h);
            grad.addColorStop(0, `rgba(${dune.c1}, ${(dune.alpha + energy * 0.08).toFixed(3)})`);
            grad.addColorStop(1, 'rgba(14, 9, 4, 0.06)');
            ctx.fillStyle = grad;
            ctx.fill();
        }

        this.drawMotes(ctx, dt, t, energy);
    }

    render(dt, t) {
        const ctx = this.canvas.getContext('2d');
        if (!ctx || !this.mode) return;

        const w = this.width;
        const h = this.height;
        const energy = Math.min(1, Math.max(0, Number(this.getEnergy()) || 0));

        ctx.save();
        ctx.scale(this.dpr, this.dpr);
        ctx.clearRect(0, 0, w, h);

        switch (this.mode) {
            case 'cosmic-drift':
                this.renderCosmic(ctx, dt, t, energy);
                break;
            case 'aurora-borealis':
                this.renderAurora(ctx, dt, t, energy);
                break;
            case 'cyber-rain':
                this.renderCyberRain(ctx, dt, t, energy);
                break;
            case 'sakura-breeze':
                this.renderSakura(ctx, dt, t, energy);
                break;
            case 'solar-ember':
                this.renderSolarEmber(ctx, dt, t, energy);
                break;
            case 'abyssal-biolume':
                this.renderAbyssal(ctx, dt, t, energy);
                break;
            case 'velvet-synthwave':
                this.renderVelvetSynthwave(ctx, dt, t, energy);
                break;
            case 'emerald-matrix':
                this.renderEmeraldMatrix(ctx, dt, t, energy);
                break;
            case 'crimson-eclipse':
                this.renderCrimsonEclipse(ctx, dt, t, energy);
                break;
            case 'glacial-prism':
                this.renderGlacialPrism(ctx, dt, t, energy);
                break;
            case 'golden-mirage':
                this.renderGoldenMirage(ctx, dt, t, energy);
                break;
            default:
                break;
        }

        ctx.restore();
    }
}
