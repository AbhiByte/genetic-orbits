import { useOptimizationStore } from '../store/optimizationStore'

/**
 * Returns a function that transforms a position from the CR3BP rotating frame
 * to the inertial frame at a given nondim time t.
 *
 * Rotating → Inertial:
 *   x_in = x_rot * cos(t) - y_rot * sin(t)
 *   y_in = x_rot * sin(t) + y_rot * cos(t)
 *   z_in = z_rot
 */
export function useFrameTransform() {
  const frameMode = useOptimizationStore((s) => s.frameMode)

  return (pos: [number, number, number], t: number): [number, number, number] => {
    if (frameMode === 'rotating') return pos
    const c = Math.cos(t)
    const s = Math.sin(t)
    return [
      pos[0] * c - pos[1] * s,
      pos[0] * s + pos[1] * c,
      pos[2],
    ]
  }
}

/** Earth position in the rotating frame (nondim). */
export const EARTH_POS_ROT: [number, number, number] = [-0.012150585, 0, 0]
/** Moon position in the rotating frame (nondim). */
export const MOON_POS_ROT:  [number, number, number] = [0.987849415, 0, 0]
