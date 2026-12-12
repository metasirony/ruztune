// Interactive HSV Color Wheel + Brightness Slider (opens on HEX pill click)

export function hexToRgb(hex) {
  const c = (hex || "#A3E635").replace("#", "");
  if (c.length !== 6) return { r: 163, g: 230, b: 53 };
  return {
    r: parseInt(c.slice(0, 2), 16),
    g: parseInt(c.slice(2, 4), 16),
    b: parseInt(c.slice(4, 6), 16),
  };
}

export function rgbToHex(r, g, b) {
  const toHex = (n) => Math.max(0, Math.min(255, Math.round(n))).toString(16).padStart(2, "0");
  return `#${toHex(r)}${toHex(g)}${toHex(b)}`.toUpperCase();
}

export function rgbToHsv(r, g, b) {
  r /= 255; g /= 255; b /= 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const d = max - min;
  let h = 0;
  if (d !== 0) {
    if (max === r) h = ((g - b) / d) % 6;
    else if (max === g) h = (b - r) / d + 2;
    else h = (r - g) / d + 4;
    h *= 60;
    if (h < 0) h += 360;
  }
  return { h, s: max === 0 ? 0 : d / max, v: max };
}

export function hsvToRgb(h, s, v) {
  const c = v * s;
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
  const m = v - c;
  let r1 = 0, g1 = 0, b1 = 0;
  if (h < 60) [r1, g1, b1] = [c, x, 0];
  else if (h < 120) [r1, g1, b1] = [x, c, 0];
  else if (h < 180) [r1, g1, b1] = [0, c, x];
  else if (h < 240) [r1, g1, b1] = [0, x, c];
  else if (h < 300) [r1, g1, b1] = [x, 0, c];
  else [r1, g1, b1] = [c, 0, x];
  return {
    r: Math.round((r1 + m) * 255),
    g: Math.round((g1 + m) * 255),
    b: Math.round((b1 + m) * 255),
  };
}

export function getContrastOnAccent(hex) {
  const { r, g, b } = hexToRgb(hex);
  const lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
  return lum > 0.55 ? "#0A0B0D" : "#FFFFFF";
}

function getColorName(h, s, v) {
  if (v < 0.14) return "Obsidian";
  if (s < 0.12) return v > 0.85 ? "Snow" : v > 0.45 ? "Silver" : "Graphite";
  const isLight = s < 0.48 && v > 0.72;
  if (h < 15 || h >= 345) return isLight ? "Blush" : "Crimson";
  if (h < 35) return isLight ? "Peach" : "Coral";
  if (h < 52) return isLight ? "Cream" : "Amber";
  if (h < 70) return isLight ? "Lemon" : "Gold";
  if (h < 105) return isLight ? "Soft Lime" : "Lime";
  if (h < 150) return isLight ? "Mint" : "Emerald";
  if (h < 178) return isLight ? "Seafoam" : "Teal";
  if (h < 205) return isLight ? "Ice" : "Cyan";
  if (h < 230) return isLight ? "Sky" : "Azure";
  if (h < 258) return isLight ? "Periwinkle" : "Cobalt";
  if (h < 288) return isLight ? "Lavender" : "Violet";
  if (h < 322) return isLight ? "Orchid" : "Magenta";
  return isLight ? "Rose" : "Hot Pink";
}

function drawWheelCanvas(canvas) {
  const size = 448;
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext("2d");
  const radius = size / 2;
  const img = ctx.createImageData(size, size);
  const data = img.data;

  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const dx = x - radius;
      const dy = y - radius;
      const dist = Math.sqrt(dx * dx + dy * dy);
      const idx = (y * size + x) * 4;
      if (dist <= radius) {
        const sat = Math.min(1, dist / radius);
        let angle = (Math.atan2(dy, dx) * 180) / Math.PI;
        if (angle < 0) angle += 360;
        const hue = angle % 360;
        const { r, g, b } = hsvToRgb(hue, sat, 1);
        data[idx] = r;
        data[idx + 1] = g;
        data[idx + 2] = b;
        const alpha = dist > radius - 1.5 ? Math.max(0, (radius - dist) / 1.5) * 255 : 255;
        data[idx + 3] = Math.round(alpha);
      } else {
        data[idx + 3] = 0;
      }
    }
  }
  ctx.putImageData(img, 0, 0);
}

export function mountColorWheel({ initialHex, onChange, onCommit }) {
  const stage = document.getElementById("wheelStage");
  const canvas = document.getElementById("wheelCanvas");
  const cursor = document.getElementById("wheelCursor");
  const tooltip = document.getElementById("wheelTooltip");
  const brightTrack = document.getElementById("brightnessTrack");
  const brightThumb = document.getElementById("brightnessThumb");
  const hexIn = document.getElementById("wheelHexInput");
  if (!stage || !canvas || !brightTrack) return null;

  drawWheelCanvas(canvas);
  const rgb0 = hexToRgb(initialHex);
  let hsv = rgbToHsv(rgb0.r, rgb0.g, rgb0.b);

  const syncVisuals = (notify = false) => {
    const radius = 112;
    const angleRad = (hsv.h * Math.PI) / 180;
    const cx = radius + Math.cos(angleRad) * hsv.s * radius;
    const cy = radius + Math.sin(angleRad) * hsv.s * radius;

    if (cursor) { cursor.style.left = `${cx}px`; cursor.style.top = `${cy}px`; }
    if (tooltip) {
      tooltip.style.left = `${Math.max(46, Math.min(178, cx))}px`;
      tooltip.style.top = `${Math.max(38, cy)}px`;
      tooltip.textContent = getColorName(hsv.h, hsv.s, hsv.v);
    }

    const pure = hsvToRgb(hsv.h, hsv.s, 1);
    brightTrack.style.background = `linear-gradient(90deg, #000000 0%, ${rgbToHex(pure.r, pure.g, pure.b)} 100%)`;
    if (brightThumb) brightThumb.style.left = `${hsv.v * 100}%`;

    const finalRgb = hsvToRgb(hsv.h, hsv.s, hsv.v);
    const finalHex = rgbToHex(finalRgb.r, finalRgb.g, finalRgb.b);
    if (hexIn && document.activeElement !== hexIn) hexIn.value = finalHex;
    if (notify && onChange) onChange(finalHex);
    return finalHex;
  };

  syncVisuals(false);

  const pickWheel = (clientX, clientY) => {
    const rect = stage.getBoundingClientRect();
    const r = rect.width / 2;
    const dx = clientX - (rect.left + r);
    const dy = clientY - (rect.top + r);
    const dist = Math.min(r, Math.sqrt(dx * dx + dy * dy));
    let angle = (Math.atan2(dy, dx) * 180) / Math.PI;
    if (angle < 0) angle += 360;
    hsv.h = angle % 360;
    hsv.s = dist / r;
    if (hsv.v < 0.14) hsv.v = 0.9;
    syncVisuals(true);
  };

  stage.addEventListener("pointerdown", (e) => {
    stage.setPointerCapture(e.pointerId);
    pickWheel(e.clientX, e.clientY);
    const onMove = (ev) => pickWheel(ev.clientX, ev.clientY);
    const onUp = () => {
      stage.removeEventListener("pointermove", onMove);
      stage.removeEventListener("pointerup", onUp);
      if (onCommit) onCommit(syncVisuals(false));
    };
    stage.addEventListener("pointermove", onMove);
    stage.addEventListener("pointerup", onUp);
  });

  const pickBright = (clientX) => {
    const rect = brightTrack.getBoundingClientRect();
    hsv.v = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
    syncVisuals(true);
  };

  brightTrack.addEventListener("pointerdown", (e) => {
    brightTrack.setPointerCapture(e.pointerId);
    pickBright(e.clientX);
    const onMove = (ev) => pickBright(ev.clientX);
    const onUp = () => {
      brightTrack.removeEventListener("pointermove", onMove);
      brightTrack.removeEventListener("pointerup", onUp);
      if (onCommit) onCommit(syncVisuals(false));
    };
    brightTrack.addEventListener("pointermove", onMove);
    brightTrack.addEventListener("pointerup", onUp);
  });

  if (hexIn) {
    hexIn.addEventListener("input", () => {
      let val = hexIn.value.trim();
      if (!val.startsWith("#")) val = "#" + val;
      if (/^#[0-9A-Fa-f]{6}$/.test(val)) {
        const rgb = hexToRgb(val);
        hsv = rgbToHsv(rgb.r, rgb.g, rgb.b);
        const hex = syncVisuals(true);
        if (onCommit) onCommit(hex);
      }
    });
  }

  return {
    setHex(hex) {
      const rgb = hexToRgb(hex);
      hsv = rgbToHsv(rgb.r, rgb.g, rgb.b);
      syncVisuals(false);
    },
  };
}
