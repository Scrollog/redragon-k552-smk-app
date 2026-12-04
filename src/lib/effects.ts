// What the LEDs show in each effect, worked out as the firmware does (`indicators.c`).
import type { Key } from "./bindings/Key";
import type { Lights } from "./bindings/Lights";

// tables of the firmware build (`led_geometry.h`)
const RADIAL = [
  [255, 223, 207, 175, 143, 111, 95, 79, 79, 79, 95, 111, 143, 175, 207, 223, 255],
  [255, 223, 191, 159, 127, 95, 79, 47, 47, 47, 79, 95, 127, 159, 191, 223, 255],
  [255, 223, 191, 159, 127, 95, 63, 31, 15, 31, 63, 95, 127, 159, 191, 223, 255],
  [255, 223, 191, 159, 127, 95, 63, 31, 15, 31, 63, 95, 127, 159, 191, 223, 255],
  [255, 223, 191, 159, 127, 95, 79, 47, 47, 47, 79, 223, 127, 159, 191, 223, 255],
  [255, 223, 207, 175, 143, 111, 95, 79, 79, 79, 95, 111, 143, 175, 207, 223, 255],
];
const COL_HUE = [0, 15, 30, 45, 60, 75, 90, 105, 120, 135, 150, 165, 180, 195, 210, 225, 240];
const ROW_HUE = [0, 42, 85, 128, 170, 213];

export const PER_KEY = 4;
/** Effects that move. The reaction to key presses only moves when a key is pressed. */
export const MOVING = [0, 1, 2, 5, 6];
const OFF = "#3A3A3A";

const hex = (r: number, g: number, b: number) => "#" + [r, g, b].map((v) => Math.round(v).toString(16).padStart(2, "0")).join("").toUpperCase();

function rainbow(h: number): string {
  h &= 255;
  if (h < 85) return hex(255 - h * 3, 0, h * 3);
  if (h < 170) return hex(0, (h - 85) * 3, 255 - (h - 85) * 3);
  return hex((h - 170) * 3, 255 - (h - 170) * 3, 0);
}

// 0 -> 254 -> 0 while v goes from 0 to 255
const triangle = (v: number) => ((v & 255) < 128 ? (v & 255) * 2 : (255 - (v & 255)) * 2);

function level(effect: number, phase: number, col: number): number {
  if (effect === 5) return triangle(phase);
  if (effect === 6) {
    const l = triangle(phase - COL_HUE[col]);
    return l < 128 ? 0 : (l - 128) * 2;
  }
  return 40; // reaction: dark until a key is pressed; a little light shows its color
}

/** The color of each key at this moment of the effect. */
export function effectColors(layout: Key[], lights: Lights, perKey: Record<string, string>, phase: number): Record<string, string> {
  const color = (k: Key): string => {
    if (!lights.on) return OFF;
    const { row, col } = k.cells[0];
    switch (lights.effect) {
      case 0:
        return rainbow(RADIAL[row][col] + phase);
      case 1:
        return rainbow(COL_HUE[col] + phase);
      case 2:
        return rainbow(ROW_HUE[row] + phase);
      case 3:
        return lights.color;
      case PER_KEY:
        return perKey[k.id];
      default: {
        const n = parseInt(lights.color.slice(1), 16);
        const l = level(lights.effect, phase, col) / 255;
        return hex(((n >> 16) & 255) * l, ((n >> 8) & 255) * l, (n & 255) * l);
      }
    }
  };
  return Object.fromEntries(layout.map((k) => [k.id, color(k)]));
}
