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
  // 6 Static Themes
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
    const count = this.themeId === "cosmic-drift" ? 70 : this.themeId === "cyber-rain" ? 48 : 34;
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
