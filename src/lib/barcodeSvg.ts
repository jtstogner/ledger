// Pure-TypeScript Code 128B scannable SVG barcode generator.
// Supports printable ASCII 32 (' ') through 126 ('~'), Start Code B (104),
// modulo-103 checksum, stop pattern (106), quiet zones, and optional label.
// Zero external dependencies.

export interface Code128Options {
  heightPx?: number;
  moduleWidth?: number;
  showText?: boolean;
}

// Standard ISO/IEC 15417 Code 128 bar/space width patterns (symbols 0..106).
// Symbols 0..105 each have 6 alternating bar/space widths summing to 11 modules.
// Symbol 106 (Stop) has 7 alternating bar/space widths summing to 13 modules.
const CODE128_PATTERNS: readonly string[] = [
  "212222", "222122", "222221", "121223", "121322", "131222", "122213", "122312", "132212", "221213", // 0-9
  "221312", "231212", "112232", "122132", "122231", "113222", "123122", "123221", "223211", "221132", // 10-19
  "221231", "213212", "223112", "312131", "311222", "321122", "321221", "312212", "322112", "322211", // 20-29
  "212123", "212321", "232121", "111323", "131123", "131321", "112313", "132113", "132311", "211313", // 30-39
  "231113", "231311", "112133", "112331", "132131", "113123", "113321", "133121", "313121", "211331", // 40-49
  "231131", "213113", "213311", "213131", "311123", "311321", "331121", "312113", "312311", "332111", // 50-59
  "314111", "221411", "431111", "111224", "111422", "121124", "121421", "141122", "141221", "112214", // 60-69
  "112412", "122114", "122411", "142112", "142211", "241211", "221114", "413111", "241112", "134111", // 70-79
  "111242", "121142", "121241", "114212", "124112", "124211", "411212", "421112", "421211", "212141", // 80-89
  "214121", "412121", "111143", "111341", "131141", "114113", "114311", "411113", "411311", "113141", // 90-99
  "114131", "311141", "411131", "211412", "211214", "211232", "2331112",                              // 100-106
];

const START_CODE_B = 104;
const STOP_CODE = 106;
const QUIET_ZONE_MODULES = 10;

function escapeXml(raw: string): string {
  return raw
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&apos;");
}

function encodeCode128BValues(value: string): number[] {
  if (!value || value.length === 0) {
    throw new Error("Barcode value must be a non-empty string.");
  }
  const codes: number[] = [START_CODE_B];
  let checksum = START_CODE_B;
  for (let i = 0; i < value.length; i++) {
    const charCode = value.charCodeAt(i);
    if (charCode < 32 || charCode > 126) {
      throw new Error(
        `Invalid character for Code 128B at position ${i} (code ${charCode}). Only printable ASCII (32–126) is supported.`
      );
    }
    const code = charCode - 32;
    codes.push(code);
    checksum += (i + 1) * code;
  }
  codes.push(checksum % 103);
  codes.push(STOP_CODE);
  return codes;
}

/**
 * Generates a scannable Code 128B SVG string with quiet zones, checksum,
 * stop pattern, and optional XML-escaped human-readable label.
 */
export function generateCode128Svg(
  value: string,
  options: Code128Options = {}
): string {
  const heightPx =
    options.heightPx && Number.isFinite(options.heightPx) && options.heightPx > 0
      ? Math.round(options.heightPx)
      : 64;
  const moduleWidth =
    options.moduleWidth &&
    Number.isFinite(options.moduleWidth) &&
    options.moduleWidth > 0
      ? options.moduleWidth
      : 2;
  const showText = options.showText !== false;

  const codes = encodeCode128BValues(value);
  const bars: { x: number; w: number }[] = [];
  let cursor = QUIET_ZONE_MODULES;

  for (const code of codes) {
    const pattern = CODE128_PATTERNS[code];
    for (let i = 0; i < pattern.length; i++) {
      const width = pattern.charCodeAt(i) - 48;
      if (i % 2 === 0) {
        bars.push({ x: cursor, w: width });
      }
      cursor += width;
    }
  }

  const totalModules = cursor + QUIET_ZONE_MODULES;
  const svgWidth = Math.round(totalModules * moduleWidth);
  const textBandHeight = showText ? 18 : 0;
  const topPad = 4;
  const bottomPad = 4;
  const svgHeight = topPad + heightPx + textBandHeight + bottomPad;

  const rects = bars
    .map(
      (b) =>
        `<rect x="${(b.x * moduleWidth).toFixed(2)}" y="${topPad}" width="${(
          b.w * moduleWidth
        ).toFixed(2)}" height="${heightPx}" fill="#000000"/>`
    )
    .join("");

  const escapedLabel = escapeXml(value);
  const textEl = showText
    ? `<text x="${(svgWidth / 2).toFixed(1)}" y="${
        topPad + heightPx + 14
      }" text-anchor="middle" font-family="ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace" font-size="12" fill="#000000">${escapedLabel}</text>`
    : "";

  return `<svg xmlns="http://www.w3.org/2000/svg" width="${svgWidth}" height="${svgHeight}" viewBox="0 0 ${svgWidth} ${svgHeight}" role="img" aria-label="${escapedLabel}"><rect width="${svgWidth}" height="${svgHeight}" fill="#ffffff"/>${rects}${textEl}</svg>`;
}

/**
 * Generates a base64 SVG data URL suitable for use in `<img src="..." />`
 * without requiring `dangerouslySetInnerHTML`.
 */
export function generateCode128DataUrl(
  value: string,
  options: Code128Options = {}
): string {
  const svg = generateCode128Svg(value, options);
  const bytes = new TextEncoder().encode(svg);
  let binary = "";
  for (let i = 0; i < bytes.length; i++) {
    binary += String.fromCharCode(bytes[i]);
  }
  return `data:image/svg+xml;base64,${btoa(binary)}`;
}
