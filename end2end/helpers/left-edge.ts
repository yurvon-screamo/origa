/**
 * Left-edge alignment delta for the drawer audit guard (uwuwu#2799).
 *
 * The delta is the raw distance between the two box edges: no rounding
 * of either coordinate. Rounding both edges would silently widen the
 * accepted raw delta (a pair like 518.3 / 517.0, raw delta 1.2534 px,
 * would pass) and would mask a real static layout shift of the same
 * size. Determinism comes from when the boxes are measured — after
 * the drawer slide-in has finished, polled — not from normalizing
 * what was measured.
 */
export const LEFT_EDGE_TOLERANCE_PX = 1;

export function leftEdgeDeltaPx(buttonX: number, referenceX: number): number {
  return Math.abs(buttonX - referenceX);
}
