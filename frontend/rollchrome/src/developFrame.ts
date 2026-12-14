import type { PreviewHistogram } from './api';

export interface DevelopFrame {
  image: Uint8Array;
  histogram: PreviewHistogram;
}

/** 4-byte magic ("RCD1"), 4×256 u32 bins, and 3 u32 clipping/pixel counts (QL-3c). */
export const DEVELOP_FRAME_HEADER_BYTES = 4 + 4 * 256 * 4 + 12;

/**
 * Reads the frame `rollchrome_core::media::develop::encode_develop_frame` lays out.
 *
 * Refuses a truncated buffer or an unrecognised magic rather than misreading the header.
 */
export function decodeDevelopFrame(res: ArrayBuffer | Uint8Array): DevelopFrame {
  const bytes = res instanceof Uint8Array ? res : new Uint8Array(res);
  if (bytes.byteLength < DEVELOP_FRAME_HEADER_BYTES) {
    throw new Error(
      `Develop frame is ${bytes.byteLength} bytes, shorter than its ${DEVELOP_FRAME_HEADER_BYTES}-byte header`,
    );
  }
  const magic = String.fromCharCode(bytes[0], bytes[1], bytes[2], bytes[3]);
  if (magic !== 'RCD1') {
    throw new Error(`Develop frame has unexpected magic "${magic}" (expected "RCD1")`);
  }

  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const channel = (c: number) => {
    const bins = new Uint32Array(256);
    const base = 4 + c * 256 * 4;
    for (let b = 0; b < 256; b++) {
      bins[b] = view.getUint32(base + b * 4, false);
    }
    return bins;
  };

  return {
    image: bytes.subarray(DEVELOP_FRAME_HEADER_BYTES),
    histogram: {
      red: channel(0),
      green: channel(1),
      blue: channel(2),
      luminance: channel(3),
      pixels: view.getUint32(4100, false),
      highlightClipped: view.getUint32(4104, false),
      shadowClipped: view.getUint32(4108, false),
    },
  };
}
