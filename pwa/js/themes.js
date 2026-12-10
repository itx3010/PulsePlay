export const PULSE_THEMES = [
  // 6 Live Animated Themes
  {
    id: "cosmic-drift",
    name: "Cosmic Drift",
    subtitle: "Starfield & nebula drift",
    isLive: true,
    bgOuter: "#03050d",
    accent: "#8b7dff",
    secondary: "#38e8ff"
  },
  {
    id: "aurora-borealis",
    name: "Aurora Borealis",
    subtitle: "Northern light ribbons",
    isLive: true,
    bgOuter: "#030b10",
    accent: "#2ef2b8",
    secondary: "#a855f7"
  },
  {
    id: "cyber-rain",
    name: "Cyber Rain",
    subtitle: "Neon synthwave droplets",
    isLive: true,
    bgOuter: "#05040d",
    accent: "#00e5ff",
    secondary: "#ff2a85"
  },
  {
    id: "sakura-breeze",
    name: "Sakura Breeze",
    subtitle: "Drifting dusk petals",
    isLive: true,
    bgOuter: "#0d0710",
    accent: "#ff8fb8",
    secondary: "#ffd6a5"
  },
  {
    id: "solar-ember",
    name: "Solar Ember",
    subtitle: "Rising warm sparks",
    isLive: true,
    bgOuter: "#0e0604",
    accent: "#ff6a2b",
    secondary: "#ffc247"
  },
  {
    id: "abyssal-biolume",
    name: "Abyssal Biolume",
    subtitle: "Deep ocean glow orbs",
    isLive: true,
    bgOuter: "#020812",
    accent: "#24d8ff",
    secondary: "#8066ff"
  },
  {
    id: "velvet-synthwave",
    name: "Velvet Synthwave",
    subtitle: "Retro sunset grid & horizon glow",
    isLive: true,
    bgOuter: "#090414",
    accent: "#ff4fd8",
    secondary: "#ffb347"
  },
  {
    id: "emerald-matrix",
    name: "Emerald Matrix",
    subtitle: "Digital rain & cyber pulses",
    isLive: true,
    bgOuter: "#020b06",
    accent: "#00f59b",
    secondary: "#38f2ff"
  },
  {
    id: "crimson-eclipse",
    name: "Crimson Eclipse",
    subtitle: "Solar corona & orbiting embers",
    isLive: true,
    bgOuter: "#0d0306",
    accent: "#ff2e4c",
    secondary: "#ff944d"
  },
  {
    id: "glacial-prism",
    name: "Glacial Prism",
    subtitle: "Refracting ice shards & frost",
    isLive: true,
    bgOuter: "#030912",
    accent: "#6ee7ff",
    secondary: "#c4b5fd"
  },
  {
    id: "golden-mirage",
    name: "Golden Mirage",
    subtitle: "Desert dunes & shimmering heat",
    isLive: true,
    bgOuter: "#0e0904",
    accent: "#f5b942",
    secondary: "#ff7b54"
  },
  {
    id: "pulse-coral",
    name: "Pulse Coral",
    subtitle: "Signature studio coral",
    isLive: false,
    bgOuter: "#090a0f",
    accent: "#ff3d68",
    secondary: "#22f0c4"
  },
  {
    id: "acid-lime",
    name: "Acid Lime",
    subtitle: "High-voltage neon lime",
    isLive: false,
    bgOuter: "#080a09",
    accent: "#c6ff2e",
    secondary: "#22f0c4"
  },
  {
    id: "hot-magenta",
    name: "Hot Magenta",
    subtitle: "Velvet midnight pink",
    isLive: false,
    bgOuter: "#0b080e",
    accent: "#ff2e93",
    secondary: "#22f0c4"
  },
  {
    id: "obsidian-emerald",
    name: "Spotify Dark",
    subtitle: "Classic obsidian green",
    isLive: false,
    bgOuter: "#090a0c",
    accent: "#1ed760",
    secondary: "#22f0c4"
  },
  {
    id: "midnight-neon",
    name: "Midnight Mint",
    subtitle: "Deep indigo & mint",
    isLive: false,
    bgOuter: "#060a10",
    accent: "#22f0c4",
    secondary: "#ff3d68"
  },
  {
    id: "catppuccin-mocha",
    name: "Catppuccin Rose",
    subtitle: "Pastel rose & slate",
    isLive: false,
    bgOuter: "#11111b",
    accent: "#f38ba8",
    secondary: "#94e2d5"
  }
];

export const LIVE_THEMES = PULSE_THEMES.filter((t) => t.isLive);
export const STATIC_THEMES = PULSE_THEMES.filter((t) => !t.isLive);

export function getThemeById(id) {
  return PULSE_THEMES.find((t) => t.id === id) || PULSE_THEMES[0];
}

export function generateHeartbeatWaveform(seed, barCount = 72) {
  let hash = 0x811c9dc5;
  const str = String(seed || "pulseplay");
  for (let i = 0; i < str.length; i++) {
    hash ^= str.charCodeAt(i);
    hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  const bars = [];
  for (let i = 0; i < barCount; i++) {
    hash ^= (i + 1) * 2654435761;
    hash = Math.imul(hash ^ (hash >>> 15), 0x85ebca6b) >>> 0;
    const raw = (hash & 0xffff) / 65535;
    // Gentle musical envelope (quieter intro/outro, fuller mid-chorus)
    const pos = i / Math.max(1, barCount - 1);
    const envelope = 0.55 + 0.45 * Math.sin(pos * Math.PI);
    const beatPulse = i % 6 === 0 ? 0.16 : i % 3 === 0 ? 0.08 : 0;
    const val = Math.min(1.0, Math.max(0.16, 0.2 + raw * 0.68 * envelope + beatPulse));
    bars.push(Number(val.toFixed(3)));
  }
  return bars;
}

export class LiveBackdropRenderer {
  constructor(canvas) {
    this.canvas = canvas;
    this.ctx = canvas ? canvas.getContext("2d") : null;
    this.themeId = "cosmic-drift";
    this.enabled = true;
    this.rafId = null;
    this.particles = [];
    this.width = 0;
    this.height = 0;
    this.dpr = 1;
    this.beatEnergy = 0;
    this._onResize = () => this.resize();
    this._onVisibility = () => this._syncLoop();
    if (typeof window !== "undefined") {
      window.addEventListener("resize", this._onResize, { passive: true });
      document.addEventListener("visibilitychange", this._onVisibility);
      this.resize();
    }
  }

  setConfig(themeId, motionEnabled) {
    const theme = getThemeById(themeId);
    const changed = this.themeId !== theme.id;
    this.themeId = theme.id;
    this.enabled = Boolean(motionEnabled && theme.isLive);
    if (changed) this._seedParticles();
    if (this.canvas) {
      this.canvas.classList.toggle("hidden", !this.enabled);
    }
    this._syncLoop();
  }

  setBeatEnergy(energy) {
    this.beatEnergy = Math.max(0, Math.min(1, Number(energy) || 0));
  }

  resize() {
    if (!this.canvas || typeof window === "undefined") return;
    this.dpr = Math.min(window.devicePixelRatio || 1, 2);
    this.width = window.innerWidth;
    this.height = window.innerHeight;
    this.canvas.width = Math.floor(this.width * this.dpr);
    this.canvas.height = Math.floor(this.height * this.dpr);
    this._seedParticles();
  }

  _seedParticles() {
    const count =
      this.themeId === "cosmic-drift" ? 70
      : this.themeId === "cyber-rain" || this.themeId === "emerald-matrix" ? 48
      : this.themeId === "velvet-synthwave" || this.themeId === "golden-mirage" ? 44
      : 34;
    this.particles = [];
    for (let i = 0; i < count; i++) {
      this.particles.push({
        x: Math.random(),
        y: Math.random(),
        r: 0.8 + Math.random() * 2.4,
        vx: (Math.random() - 0.5) * 0.0004,
        vy: 0.0003 + Math.random() * 0.0014,
        phase: Math.random() * Math.PI * 2,
        hueShift: Math.random()
      });
    }
  }

  _syncLoop() {
    if (typeof window === "undefined" || !this.ctx) return;
    const reduced = window.matchMedia?.("(prefers-reduced-motion: reduce)")?.matches;
    const shouldRun = this.enabled && !reduced && !document.hidden;
    if (shouldRun && !this.rafId) {
      const step = (ts) => {
        if (!this.enabled || document.hidden) {
          this.rafId = null;
          return;
        }
        this._draw(ts * 0.001);
        this.rafId = requestAnimationFrame(step);
      };
      this.rafId = requestAnimationFrame(step);
    } else if (!shouldRun && this.rafId) {
      cancelAnimationFrame(this.rafId);
      this.rafId = null;
      this.ctx.clearRect(0, 0, this.canvas.width, this.canvas.height);
    }
  }

  _draw(t) {
    const ctx = this.ctx;
    if (!ctx) return;
    const w = this.width;
    const h = this.height;
    ctx.save();
    ctx.scale(this.dpr, this.dpr);
    ctx.clearRect(0, 0, w, h);

    const pulse = 1 + this.beatEnergy * 0.22;

    if (this.themeId === "cosmic-drift") {
      this._orb(ctx, w * (0.25 + 0.08 * Math.sin(t * 0.2)), h * 0.2, 220 * pulse, "rgba(139,125,255,0.22)");
      this._orb(ctx, w * (0.78 + 0.06 * Math.cos(t * 0.17)), h * 0.72, 240 * pulse, "rgba(56,232,255,0.16)");
      for (const p of this.particles) {
        p.y -= p.vy * 0.25;
        if (p.y < -0.02) p.y = 1.02;
        const alpha = 0.25 + 0.65 * (0.5 + 0.5 * Math.sin(t * 2.1 + p.phase));
        ctx.fillStyle = `rgba(232,240,255,${alpha.toFixed(2)})`;
        ctx.beginPath();
        ctx.arc(p.x * w, p.y * h, p.r, 0, Math.PI * 2);
        ctx.fill();
      }
    } else if (this.themeId === "aurora-borealis") {
      for (let i = 0; i < 3; i++) {
        ctx.beginPath();
        const baseY = h * (0.2 + i * 0.15);
        ctx.moveTo(0, baseY);
        for (let x = 0; x <= w; x += 28) {
          const y = baseY + Math.sin(x * 0.008 + t * (0.45 + i * 0.15) + i) * (36 * pulse);
          ctx.lineTo(x, y);
        }
        ctx.lineTo(w, 0);
        ctx.lineTo(0, 0);
        ctx.closePath();
        const grad = ctx.createLinearGradient(0, baseY - 110, 0, baseY + 90);
        grad.addColorStop(0, "rgba(0,0,0,0)");
        grad.addColorStop(0.5, i % 2 === 0 ? "rgba(46,242,184,0.16)" : "rgba(168,85,247,0.14)");
        grad.addColorStop(1, "rgba(0,0,0,0)");
        ctx.fillStyle = grad;
        ctx.fill();
      }
    } else if (this.themeId === "cyber-rain") {
      this._orb(ctx, w * 0.5, h * 0.12, 260 * pulse, "rgba(255,42,133,0.16)");
      ctx.lineWidth = 1.4;
      for (const p of this.particles) {
        p.y += p.vy * 1.9;
        if (p.y > 1.08) { p.y = -0.08; p.x = Math.random(); }
        const len = 18 + p.r * 10;
        const grad = ctx.createLinearGradient(p.x * w, p.y * h - len, p.x * w, p.y * h);
        const color = p.hueShift > 0.35 ? "0,229,255" : "255,42,133";
        grad.addColorStop(0, `rgba(${color},0)`);
        grad.addColorStop(1, `rgba(${color},0.55)`);
        ctx.strokeStyle = grad;
        ctx.beginPath();
        ctx.moveTo(p.x * w, p.y * h - len);
        ctx.lineTo(p.x * w, p.y * h);
        ctx.stroke();
      }
    } else if (this.themeId === "sakura-breeze") {
      this._orb(ctx, w * 0.72, h * 0.2, 240 * pulse, "rgba(255,143,184,0.18)");
      for (const p of this.particles) {
        p.y += p.vy * 0.7;
        p.x += Math.sin(t * 0.9 + p.phase) * 0.0007 + 0.0003;
        if (p.y > 1.05) { p.y = -0.05; p.x = Math.random(); }
        if (p.x > 1.05) p.x = -0.05;
        ctx.save();
        ctx.translate(p.x * w, p.y * h);
        ctx.rotate(t * 0.8 + p.phase);
        ctx.fillStyle = p.hueShift > 0.4 ? "rgba(255,143,184,0.45)" : "rgba(255,214,165,0.38)";
        ctx.beginPath();
        ctx.ellipse(0, 0, p.r * 2.6, p.r * 1.3, 0, 0, Math.PI * 2);
        ctx.fill();
        ctx.restore();
      }
    } else if (this.themeId === "solar-ember") {
      this._orb(ctx, w * 0.5, h * 0.95, 290 * pulse, "rgba(255,106,43,0.22)");
      for (const p of this.particles) {
        p.y -= p.vy * 1.1;
        p.x += Math.sin(t * 1.6 + p.phase) * 0.0006;
        if (p.y < -0.04) { p.y = 1.04; p.x = Math.random(); }
        const alpha = Math.max(0.1, Math.min(0.85, p.y));
        ctx.fillStyle = p.hueShift > 0.5
          ? `rgba(255,194,71,${alpha.toFixed(2)})`
          : `rgba(255,106,43,${alpha.toFixed(2)})`;
        ctx.beginPath();
        ctx.arc(p.x * w, p.y * h, p.r * 1.15, 0, Math.PI * 2);
        ctx.fill();
      }
    } else if (this.themeId === "abyssal-biolume") {
      this._orb(ctx, w * 0.3, h * 0.25, 250 * pulse, "rgba(36,216,255,0.16)");
      this._orb(ctx, w * 0.75, h * 0.75, 260 * pulse, "rgba(128,102,255,0.16)");
      for (const p of this.particles) {
        p.y -= p.vy * 0.35;
        p.x += Math.cos(t * 0.7 + p.phase) * 0.0004;
        if (p.y < -0.05) { p.y = 1.05; p.x = Math.random(); }
        const glow = 8 + p.r * 5 * pulse;
        const color = p.hueShift > 0.45 ? "rgba(36,216,255,0.22)" : "rgba(128,102,255,0.2)";
        this._orb(ctx, p.x * w, p.y * h, glow, color);
      }
    } else if (this.themeId === "velvet-synthwave") {
      const horizonY = h * 0.56;
      const sunRadius = Math.min(w, h) * 0.2 * pulse;
      this._orb(ctx, w * 0.5, horizonY - sunRadius * 0.25, sunRadius * 2.4, "rgba(255,79,216,0.22)");
      this._orb(ctx, w * 0.5, horizonY, sunRadius * 1.9, "rgba(255,179,71,0.16)");
      for (const p of this.particles) {
        const sy = p.y * horizonY * 0.92;
        const alpha = 0.2 + 0.55 * (0.5 + 0.5 * Math.sin(t * 2.2 + p.phase));
        ctx.fillStyle = `rgba(255,220,248,${alpha.toFixed(2)})`;
        ctx.beginPath();
        ctx.arc(p.x * w, sy, p.r * 0.65, 0, Math.PI * 2);
        ctx.fill();
      }
      ctx.save();
      ctx.beginPath();
      ctx.arc(w * 0.5, horizonY - sunRadius * 0.25, sunRadius, 0, Math.PI * 2);
      ctx.clip();
      const sunGrad = ctx.createLinearGradient(0, horizonY - sunRadius * 1.25, 0, horizonY + sunRadius * 0.75);
      sunGrad.addColorStop(0, "rgba(255,199,95,0.85)");
      sunGrad.addColorStop(0.55, "rgba(255,79,216,0.78)");
      sunGrad.addColorStop(1, "rgba(140,36,255,0.45)");
      ctx.fillStyle = sunGrad;
      ctx.fillRect(w * 0.5 - sunRadius, horizonY - sunRadius * 1.25, sunRadius * 2, sunRadius * 2);
      ctx.fillStyle = "#090414";
      for (let s = 0; s < 6; s++) {
        const sliceY = horizonY - sunRadius * 0.05 + s * (sunRadius * 0.13);
        ctx.fillRect(w * 0.5 - sunRadius, sliceY, sunRadius * 2, 2 + s * 1.5);
      }
      ctx.restore();
      ctx.strokeStyle = `rgba(255,79,216,${(0.24 + this.beatEnergy * 0.2).toFixed(2)})`;
      ctx.lineWidth = 1.1;
      for (let i = -8; i <= 8; i++) {
        const topX = w * 0.5 + i * (w * 0.045);
        const botX = w * 0.5 + i * (w * 0.22);
        ctx.beginPath();
        ctx.moveTo(topX, horizonY);
        ctx.lineTo(botX, h);
        ctx.stroke();
      }
      for (let j = 0; j < 10; j++) {
        const frac = ((j / 10) + t * 0.22) % 1;
        const y = horizonY + frac * frac * (h - horizonY);
        ctx.strokeStyle = `rgba(255,179,71,${(0.08 + frac * 0.28).toFixed(2)})`;
        ctx.beginPath();
        ctx.moveTo(0, y);
        ctx.lineTo(w, y);
        ctx.stroke();
      }
    } else if (this.themeId === "emerald-matrix") {
      this._orb(ctx, w * 0.5, h * 0.16, 260 * pulse, "rgba(0,245,155,0.14)");
      this._orb(ctx, w * 0.8, h * 0.82, 220 * pulse, "rgba(56,242,255,0.1)");
      const colCount = Math.max(14, Math.floor(w / 28));
      for (let i = 0; i < this.particles.length; i++) {
        const p = this.particles[i];
        p.y += p.vy * (1.5 + this.beatEnergy * 0.9);
        if (p.y > 1.2) {
          p.y = -0.18;
          p.x = (Math.floor(Math.random() * colCount) + 0.5) / colCount;
        }
        const x = p.x * w;
        const headY = p.y * h;
        const trailLen = 36 + p.r * 22 * pulse;
        const grad = ctx.createLinearGradient(x, headY - trailLen, x, headY);
        const rgb = p.hueShift > 0.22 ? "0,245,155" : "56,242,255";
        grad.addColorStop(0, `rgba(${rgb},0)`);
        grad.addColorStop(0.75, `rgba(${rgb},0.34)`);
        grad.addColorStop(1, `rgba(${rgb},0.78)`);
        ctx.strokeStyle = grad;
        ctx.lineWidth = 2.2;
        ctx.beginPath();
        ctx.moveTo(x, headY - trailLen);
        ctx.lineTo(x, headY);
        ctx.stroke();
        ctx.fillStyle = "rgba(218,255,238,0.85)";
        ctx.fillRect(x - 1.6, headY - 2, 3.2, 4);
      }
    } else if (this.themeId === "crimson-eclipse") {
      const cx = w * 0.5;
      const cy = h * 0.36;
      const discR = Math.min(w, h) * 0.15;
      this._orb(ctx, cx, cy, discR * 3.1 * pulse, "rgba(255,46,76,0.28)");
      this._orb(ctx, cx, cy, discR * 2.1 * pulse, "rgba(255,148,77,0.22)");
      for (let ring = 0; ring < 3; ring++) {
        const r = discR * (1.06 + ring * 0.24) * (1 + this.beatEnergy * (0.14 + ring * 0.05));
        ctx.strokeStyle = ring === 0
          ? "rgba(255,148,77,0.52)"
          : `rgba(255,46,76,${(0.32 - ring * 0.09).toFixed(2)})`;
        ctx.lineWidth = ring === 0 ? 2.4 : 1.3;
        ctx.beginPath();
        ctx.arc(cx, cy, r, t * (0.4 + ring * 0.25) + ring, t * (0.4 + ring * 0.25) + ring + Math.PI * 1.55);
        ctx.stroke();
      }
      ctx.fillStyle = "#0d0306";
      ctx.beginPath();
      ctx.arc(cx, cy, discR, 0, Math.PI * 2);
      ctx.fill();
      for (const p of this.particles) {
        const angle = p.phase + t * (0.35 + p.vy * 320);
        const orbitR = discR * (1.2 + p.x * 2.1) * (1 + this.beatEnergy * 0.1);
        const px = cx + Math.cos(angle) * orbitR;
        const py = cy + Math.sin(angle) * orbitR * 0.72;
        const alpha = 0.35 + 0.55 * (0.5 + 0.5 * Math.sin(t * 2.6 + p.phase));
        ctx.fillStyle = p.hueShift > 0.45
          ? `rgba(255,46,76,${alpha.toFixed(2)})`
          : `rgba(255,148,77,${alpha.toFixed(2)})`;
        ctx.beginPath();
        ctx.arc(px, py, p.r * 1.05, 0, Math.PI * 2);
        ctx.fill();
      }
    } else if (this.themeId === "glacial-prism") {
      this._orb(ctx, w * 0.24, h * 0.22, 260 * pulse, "rgba(110,231,255,0.18)");
      this._orb(ctx, w * 0.78, h * 0.74, 260 * pulse, "rgba(196,181,253,0.16)");
      for (let b = 0; b < 3; b++) {
        const bx = w * (0.15 + b * 0.35) + Math.sin(t * 0.35 + b) * 32;
        const grad = ctx.createLinearGradient(bx - 60, 0, bx + 120, h);
        grad.addColorStop(0, "rgba(110,231,255,0)");
        grad.addColorStop(0.5, b % 2 === 0 ? "rgba(110,231,255,0.09)" : "rgba(196,181,253,0.09)");
        grad.addColorStop(1, "rgba(196,181,253,0)");
        ctx.fillStyle = grad;
        ctx.beginPath();
        ctx.moveTo(bx - 42, 0);
        ctx.lineTo(bx + 42, 0);
        ctx.lineTo(bx + 150, h);
        ctx.lineTo(bx + 66, h);
        ctx.closePath();
        ctx.fill();
      }
      for (const p of this.particles) {
        p.y -= p.vy * 0.45;
        p.x += Math.sin(t * 0.6 + p.phase) * 0.0003;
        if (p.y < -0.06) { p.y = 1.06; p.x = Math.random(); }
        const sz = (5 + p.r * 3.8) * (1 + this.beatEnergy * 0.14);
        ctx.save();
        ctx.translate(p.x * w, p.y * h);
        ctx.rotate(t * 0.35 + p.phase);
        ctx.fillStyle = p.hueShift > 0.45 ? "rgba(110,231,255,0.22)" : "rgba(196,181,253,0.22)";
        ctx.strokeStyle = p.hueShift > 0.45 ? "rgba(165,243,255,0.52)" : "rgba(221,214,254,0.48)";
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(0, -sz);
        ctx.lineTo(sz * 0.62, 0);
        ctx.lineTo(0, sz);
        ctx.lineTo(-sz * 0.62, 0);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
        ctx.restore();
      }
    } else if (this.themeId === "golden-mirage") {
      this._orb(ctx, w * 0.5, h * 0.24, 290 * pulse, "rgba(245,185,66,0.2)");
      this._orb(ctx, w * 0.72, h * 0.42, 230 * pulse, "rgba(255,123,84,0.14)");
      for (let d = 0; d < 3; d++) {
        const baseY = h * (0.64 + d * 0.11);
        ctx.beginPath();
        ctx.moveTo(0, h);
        for (let x = 0; x <= w; x += 24) {
          const wave = Math.sin(x * (0.006 + d * 0.002) + t * (0.45 + d * 0.15) + d * 1.4) * (20 + d * 8) * pulse;
          ctx.lineTo(x, baseY + wave);
        }
        ctx.lineTo(w, h);
        ctx.closePath();
        const duneGrad = ctx.createLinearGradient(0, baseY - 30, 0, h);
        duneGrad.addColorStop(0, d === 0 ? "rgba(245,185,66,0.22)" : d === 1 ? "rgba(255,123,84,0.18)" : "rgba(245,185,66,0.14)");
        duneGrad.addColorStop(1, "rgba(14,9,4,0.08)");
        ctx.fillStyle = duneGrad;
        ctx.fill();
      }
      for (const p of this.particles) {
        p.y -= p.vy * 0.65;
        p.x += Math.sin(t * 1.2 + p.phase) * 0.0005;
        if (p.y < -0.04) { p.y = 1.04; p.x = Math.random(); }
        const alpha = 0.25 + 0.55 * (0.5 + 0.5 * Math.sin(t * 2.4 + p.phase));
        ctx.fillStyle = p.hueShift > 0.4
          ? `rgba(255,209,107,${alpha.toFixed(2)})`
          : `rgba(255,123,84,${alpha.toFixed(2)})`;
        ctx.beginPath();
        ctx.arc(p.x * w, p.y * h, p.r * 0.95, 0, Math.PI * 2);
        ctx.fill();
      }
    }
    ctx.restore();
  }

  _orb(ctx, x, y, radius, color) {
    const grad = ctx.createRadialGradient(x, y, 0, x, y, radius);
    grad.addColorStop(0, color);
    grad.addColorStop(1, "rgba(0,0,0,0)");
    ctx.fillStyle = grad;
    ctx.beginPath();
    ctx.arc(x, y, radius, 0, Math.PI * 2);
    ctx.fill();
  }
}
