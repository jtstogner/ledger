// Pure-TypeScript QR Code SVG generator (Byte mode, ECC Level L, Versions 1–6).
// Zero external dependencies. Supports UTF-8 payloads up to 134 bytes.

interface QrVersionSpec {
  version: number;
  size: number;
  dataCodewords: number;
  eccPerBlock: number;
  numBlocks: number;
  alignCoord: number | null;
  remainderBits: number;
}

// ISO/IEC 18004 Table 7 & Table 9 — ECC Level L, Versions 1–6
const VERSION_SPECS: QrVersionSpec[] = [
  { version: 1, size: 21, dataCodewords: 19, eccPerBlock: 7, numBlocks: 1, alignCoord: null, remainderBits: 0 },
  { version: 2, size: 25, dataCodewords: 34, eccPerBlock: 10, numBlocks: 1, alignCoord: 18, remainderBits: 7 },
  { version: 3, size: 29, dataCodewords: 55, eccPerBlock: 15, numBlocks: 1, alignCoord: 22, remainderBits: 7 },
  { version: 4, size: 33, dataCodewords: 80, eccPerBlock: 20, numBlocks: 1, alignCoord: 26, remainderBits: 7 },
  { version: 5, size: 37, dataCodewords: 108, eccPerBlock: 26, numBlocks: 1, alignCoord: 30, remainderBits: 7 },
  { version: 6, size: 41, dataCodewords: 136, eccPerBlock: 18, numBlocks: 2, alignCoord: 34, remainderBits: 7 },
];

const QUIET_ZONE = 4;

// ── GF(256) arithmetic (primitive polynomial x^8 + x^4 + x^3 + x^2 + 1 = 0x11d) ──

const GF_EXP = new Uint8Array(512);
const GF_LOG = new Uint8Array(256);

(() => {
  let x = 1;
  for (let i = 0; i < 255; i++) {
    GF_EXP[i] = x;
    GF_LOG[x] = i;
    x <<= 1;
    if (x & 0x100) {
      x ^= 0x11d;
    }
  }
  for (let i = 255; i < 512; i++) {
    GF_EXP[i] = GF_EXP[i - 255];
  }
})();

function gfMul(a: number, b: number): number {
  if (a === 0 || b === 0) return 0;
  return GF_EXP[GF_LOG[a] + GF_LOG[b]];
}

function polyMul(p: Uint8Array, q: Uint8Array): Uint8Array {
  const res = new Uint8Array(p.length + q.length - 1);
  for (let i = 0; i < p.length; i++) {
    if (p[i] === 0) continue;
    for (let j = 0; j < q.length; j++) {
      res[i + j] ^= gfMul(p[i], q[j]);
    }
  }
  return res;
}

function rsGeneratorPoly(degree: number): Uint8Array {
  let gen = new Uint8Array([1]);
  for (let i = 0; i < degree; i++) {
    gen = polyMul(gen, new Uint8Array([1, GF_EXP[i]])) as Uint8Array<ArrayBuffer>;
  }
  return gen;
}

function rsComputeEcc(data: Uint8Array, eccLen: number): Uint8Array {
  const gen = rsGeneratorPoly(eccLen);
  const buf = new Uint8Array(data.length + eccLen);
  buf.set(data, 0);
  for (let i = 0; i < data.length; i++) {
    const factor = buf[i];
    if (factor !== 0) {
      for (let j = 0; j < gen.length; j++) {
        buf[i + j] ^= gfMul(gen[j], factor);
      }
    }
  }
  return buf.slice(data.length);
}

// ── Bit buffer & encoding ──

function utf8Bytes(text: string): Uint8Array {
  return new TextEncoder().encode(text);
}

function selectVersion(byteLen: number): QrVersionSpec {
  for (const spec of VERSION_SPECS) {
    // Byte mode header = 4-bit mode (0100) + 8-bit length (versions 1–9) = 12 bits = 1.5 bytes -> max byteLen = dataCodewords - 2
    if (byteLen <= spec.dataCodewords - 2) {
      return spec;
    }
  }
  throw new Error(
    `QR payload too long (${byteLen} bytes). Maximum supported length is 134 bytes (QR Version 6, ECC Level L).`
  );
}

function encodeDataCodewords(payload: Uint8Array, spec: QrVersionSpec): Uint8Array {
  const bits: number[] = [];
  const pushBits = (val: number, len: number) => {
    for (let i = len - 1; i >= 0; i--) {
      bits.push((val >>> i) & 1);
    }
  };

  // Mode: Byte (0100)
  pushBits(0b0100, 4);
  // Character count indicator (8 bits for versions 1–9)
  pushBits(payload.length, 8);
  // Payload bytes
  for (let i = 0; i < payload.length; i++) {
    pushBits(payload[i], 8);
  }

  // Terminator (up to 4 zero bits)
  const capacityBits = spec.dataCodewords * 8;
  const termLen = Math.min(4, capacityBits - bits.length);
  pushBits(0, termLen);

  // Pad to byte boundary
  while (bits.length % 8 !== 0) {
    bits.push(0);
  }

  const out = new Uint8Array(spec.dataCodewords);
  const dataByteCount = bits.length / 8;
  for (let i = 0; i < dataByteCount; i++) {
    let b = 0;
    for (let j = 0; j < 8; j++) {
      b = (b << 1) | bits[i * 8 + j];
    }
    out[i] = b;
  }

  // Pad codewords alternating 0xEC, 0x11
  const padBytes = [0xec, 0x11];
  for (let i = dataByteCount; i < spec.dataCodewords; i++) {
    out[i] = padBytes[(i - dataByteCount) % 2];
  }

  return out;
}

function interleaveBlocks(data: Uint8Array, spec: QrVersionSpec): number[] {
  const blockDataLen = spec.dataCodewords / spec.numBlocks;
  const dataBlocks: Uint8Array[] = [];
  const eccBlocks: Uint8Array[] = [];

  for (let b = 0; b < spec.numBlocks; b++) {
    const start = b * blockDataLen;
    const chunk = data.slice(start, start + blockDataLen);
    dataBlocks.push(chunk);
    eccBlocks.push(rsComputeEcc(chunk, spec.eccPerBlock));
  }

  const bits: number[] = [];
  const pushByte = (byte: number) => {
    for (let i = 7; i >= 0; i--) {
      bits.push((byte >>> i) & 1);
    }
  };

  for (let i = 0; i < blockDataLen; i++) {
    for (let b = 0; b < spec.numBlocks; b++) {
      pushByte(dataBlocks[b][i]);
    }
  }
  for (let i = 0; i < spec.eccPerBlock; i++) {
    for (let b = 0; b < spec.numBlocks; b++) {
      pushByte(eccBlocks[b][i]);
    }
  }
  for (let i = 0; i < spec.remainderBits; i++) {
    bits.push(0);
  }

  return bits;
}

// ── Matrix construction ──

function makeMatrix(size: number): Int8Array[] {
  return Array.from({ length: size }, () => new Int8Array(size));
}

function makeBoolMatrix(size: number): Uint8Array[] {
  return Array.from({ length: size }, () => new Uint8Array(size));
}

function setFuncModule(
  modules: Int8Array[],
  isFunc: Uint8Array[],
  r: number,
  c: number,
  dark: boolean
) {
  modules[r][c] = dark ? 1 : 0;
  isFunc[r][c] = 1;
}

function drawFinderWithSeparator(
  modules: Int8Array[],
  isFunc: Uint8Array[],
  topR: number,
  leftC: number
) {
  const size = modules.length;
  for (let dr = -1; dr <= 7; dr++) {
    for (let dc = -1; dc <= 7; dc++) {
      const r = topR + dr;
      const c = leftC + dc;
      if (r < 0 || r >= size || c < 0 || c >= size) continue;
      const inOuter = dr >= 0 && dr <= 6 && dc >= 0 && dc <= 6;
      let dark = false;
      if (inOuter) {
        const edge = dr === 0 || dr === 6 || dc === 0 || dc === 6;
        const center = dr >= 2 && dr <= 4 && dc >= 2 && dc <= 4;
        dark = edge || center;
      }
      setFuncModule(modules, isFunc, r, c, dark);
    }
  }
}

function drawAlignmentPattern(
  modules: Int8Array[],
  isFunc: Uint8Array[],
  centerR: number,
  centerC: number
) {
  for (let dr = -2; dr <= 2; dr++) {
    for (let dc = -2; dc <= 2; dc++) {
      const dark = Math.max(Math.abs(dr), Math.abs(dc)) !== 1;
      setFuncModule(modules, isFunc, centerR + dr, centerC + dc, dark);
    }
  }
}

function computeFormatBits(mask: number): number {
  // ECC Level L = 0b01
  const data = (0b01 << 3) | (mask & 0b111);
  let rem = data << 10;
  const poly = 0b10100110111; // 0x537
  for (let bit = 14; bit >= 10; bit--) {
    if ((rem >>> bit) & 1) {
      rem ^= poly << (bit - 10);
    }
  }
  return ((data << 10) | rem) ^ 0x5412;
}

function drawFormatInfo(
  modules: Int8Array[],
  isFunc: Uint8Array[],
  mask: number
) {
  const size = modules.length;
  const bits = computeFormatBits(mask);
  const getBit = (i: number) => ((bits >>> i) & 1) === 1;

  // Top-left copy (MSB bit 14 down to LSB bit 0)
  for (let i = 0; i <= 5; i++) setFuncModule(modules, isFunc, 8, i, getBit(14 - i));
  setFuncModule(modules, isFunc, 8, 7, getBit(8));
  setFuncModule(modules, isFunc, 8, 8, getBit(7));
  setFuncModule(modules, isFunc, 7, 8, getBit(6));
  for (let i = 9; i <= 14; i++) setFuncModule(modules, isFunc, 14 - i, 8, getBit(14 - i));

  // Bottom-left (bits 14..8) & top-right (bits 7..0)
  for (let i = 0; i <= 6; i++) setFuncModule(modules, isFunc, size - 1 - i, 8, getBit(14 - i));
  for (let i = 0; i <= 7; i++) setFuncModule(modules, isFunc, 8, size - 8 + i, getBit(7 - i));

  // Dark module (always dark at (4*v + 9, 8) = (size - 8, 8))
  setFuncModule(modules, isFunc, size - 8, 8, true);
}

function maskBit(mask: number, r: number, c: number): boolean {
  switch (mask) {
    case 0:
      return (r + c) % 2 === 0;
    case 1:
      return r % 2 === 0;
    case 2:
      return c % 3 === 0;
    case 3:
      return (r + c) % 3 === 0;
    case 4:
      return (Math.floor(r / 2) + Math.floor(c / 3)) % 2 === 0;
    case 5:
      return ((r * c) % 2) + ((r * c) % 3) === 0;
    case 6:
      return (((r * c) % 2) + ((r * c) % 3)) % 2 === 0;
    case 7:
    default:
      return (((r + c) % 2) + ((r * c) % 3)) % 2 === 0;
  }
}

function buildMatrixWithMask(
  spec: QrVersionSpec,
  codewordBits: number[],
  mask: number
): Int8Array[] {
  const size = spec.size;
  const modules = makeMatrix(size);
  const isFunc = makeBoolMatrix(size);

  // Finder patterns & separators
  drawFinderWithSeparator(modules, isFunc, 0, 0);
  drawFinderWithSeparator(modules, isFunc, 0, size - 7);
  drawFinderWithSeparator(modules, isFunc, size - 7, 0);

  // Timing patterns
  for (let i = 8; i < size - 8; i++) {
    const dark = i % 2 === 0;
    setFuncModule(modules, isFunc, 6, i, dark);
    setFuncModule(modules, isFunc, i, 6, dark);
  }

  // Alignment pattern (Versions 2–6 have a single non-overlapping pattern at (alignCoord, alignCoord))
  if (spec.alignCoord !== null) {
    drawAlignmentPattern(modules, isFunc, spec.alignCoord, spec.alignCoord);
  }

  // Reserve & write format info + dark module
  drawFormatInfo(modules, isFunc, mask);

  // Place data & ECC bits in zig-zag order from bottom-right
  let bitIdx = 0;
  let upward = true;
  for (let right = size - 1; right >= 1; right -= 2) {
    if (right === 6) right = 5; // skip vertical timing column
    for (let vert = 0; vert < size; vert++) {
      const r = upward ? size - 1 - vert : vert;
      for (let j = 0; j < 2; j++) {
        const c = right - j;
        if (!isFunc[r][c]) {
          const bit = bitIdx < codewordBits.length ? codewordBits[bitIdx] === 1 : false;
          bitIdx++;
          const inverted = maskBit(mask, r, c);
          modules[r][c] = bit !== inverted ? 1 : 0;
        }
      }
    }
    upward = !upward;
  }

  return modules;
}

// ── Penalty scoring (ISO/IEC 18004 Section 7.8.3.1) ──

function computePenalty(modules: Int8Array[]): number {
  const n = modules.length;
  let penalty = 0;

  // N1: 5+ consecutive modules of same color in row or col
  const scoreRuns = (getCell: (i: number) => number) => {
    let runColor = getCell(0);
    let runLen = 1;
    for (let i = 1; i < n; i++) {
      const color = getCell(i);
      if (color === runColor) {
        runLen++;
      } else {
        if (runLen >= 5) penalty += 3 + (runLen - 5);
        runColor = color;
        runLen = 1;
      }
    }
    if (runLen >= 5) penalty += 3 + (runLen - 5);
  };

  for (let r = 0; r < n; r++) scoreRuns((c) => modules[r][c]);
  for (let c = 0; c < n; c++) scoreRuns((r) => modules[r][c]);

  // N2: 2x2 blocks of same color
  for (let r = 0; r < n - 1; r++) {
    for (let c = 0; c < n - 1; c++) {
      const v = modules[r][c];
      if (
        v === modules[r][c + 1] &&
        v === modules[r + 1][c] &&
        v === modules[r + 1][c + 1]
      ) {
        penalty += 3;
      }
    }
  }

  // N3: finder-like 1:1:3:1:1 patterns with 4 light modules on either side
  const checkPattern = (getCell: (i: number) => number) => {
    for (let i = 0; i <= n - 11; i++) {
      const b0 = getCell(i);
      const b1 = getCell(i + 1);
      const b2 = getCell(i + 2);
      const b3 = getCell(i + 3);
      const b4 = getCell(i + 4);
      const b5 = getCell(i + 5);
      const b6 = getCell(i + 6);
      const b7 = getCell(i + 7);
      const b8 = getCell(i + 8);
      const b9 = getCell(i + 9);
      const b10 = getCell(i + 10);

      const patA =
        b0 === 1 && b1 === 0 && b2 === 1 && b3 === 1 && b4 === 1 &&
        b5 === 0 && b6 === 1 && b7 === 0 && b8 === 0 && b9 === 0 && b10 === 0;
      const patB =
        b0 === 0 && b1 === 0 && b2 === 0 && b3 === 0 && b4 === 1 &&
        b5 === 0 && b6 === 1 && b7 === 1 && b8 === 1 && b9 === 0 && b10 === 1;
      if (patA || patB) penalty += 40;
    }
  };

  for (let r = 0; r < n; r++) checkPattern((c) => modules[r][c]);
  for (let c = 0; c < n; c++) checkPattern((r) => modules[r][c]);

  // N4: balance of dark vs light modules
  let darkCount = 0;
  for (let r = 0; r < n; r++) {
    for (let c = 0; c < n; c++) {
      darkCount += modules[r][c];
    }
  }
  const pct = (darkCount * 100) / (n * n);
  const prevMult5 = Math.floor(pct / 5) * 5;
  const nextMult5 = Math.ceil(pct / 5) * 5;
  penalty += Math.min(Math.abs(prevMult5 - 50) / 5, Math.abs(nextMult5 - 50) / 5) * 10;

  return penalty;
}

function encodeQrMatrix(text: string): Int8Array[] {
  const trimmed = String(text ?? "");
  if (!trimmed.trim()) {
    throw new Error("QR code text must be non-empty.");
  }
  const payload = utf8Bytes(trimmed);
  const spec = selectVersion(payload.length);
  const dataCodewords = encodeDataCodewords(payload, spec);
  const codewordBits = interleaveBlocks(dataCodewords, spec);

  let bestMatrix: Int8Array[] | null = null;
  let bestPenalty = Number.POSITIVE_INFINITY;

  for (let mask = 0; mask < 8; mask++) {
    const candidate = buildMatrixWithMask(spec, codewordBits, mask);
    const penalty = computePenalty(candidate);
    if (penalty < bestPenalty) {
      bestPenalty = penalty;
      bestMatrix = candidate;
    }
  }

  return bestMatrix!;
}

function escapeXmlAttr(value: string): string {
  return String(value ?? "")
    .replace(/&/g, "&amp;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&apos;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;");
}

/**
 * Generates a scannable standalone SVG QR code string (Byte mode, ECC Level L, Versions 1–6).
 */
export function generateQrSvg(text: string, sizePx = 144): string {
  const matrix = encodeQrMatrix(text);
  const modCount = matrix.length;
  const totalMods = modCount + QUIET_ZONE * 2;
  const px = Math.max(48, Math.round(sizePx || 144));

  const pathParts: string[] = [];
  for (let r = 0; r < modCount; r++) {
    let c = 0;
    while (c < modCount) {
      if (matrix[r][c] === 1) {
        const start = c;
        while (c < modCount && matrix[r][c] === 1) c++;
        const len = c - start;
        pathParts.push(`M${start + QUIET_ZONE},${r + QUIET_ZONE}h${len}v1h-${len}z`);
      } else {
        c++;
      }
    }
  }

  const label = escapeXmlAttr(`QR code: ${text.slice(0, 80)}`);
  return [
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${totalMods} ${totalMods}" width="${px}" height="${px}" role="img" aria-label="${label}" shape-rendering="crispEdges">`,
    `<title>${label}</title>`,
    `<rect width="${totalMods}" height="${totalMods}" fill="#ffffff"/>`,
    `<path d="${pathParts.join("")}" fill="#000000"/>`,
    `</svg>`,
  ].join("");
}

/**
 * Generates a data URL (`data:image/svg+xml;base64,...`) suitable for `<img src="...">`.
 */
export function generateQrDataUrl(text: string, sizePx = 144): string {
  const svg = generateQrSvg(text, sizePx);
  const bytes = new TextEncoder().encode(svg);
  let bin = "";
  for (let i = 0; i < bytes.length; i++) {
    bin += String.fromCharCode(bytes[i]);
  }
  return `data:image/svg+xml;base64,${btoa(bin)}`;
}
