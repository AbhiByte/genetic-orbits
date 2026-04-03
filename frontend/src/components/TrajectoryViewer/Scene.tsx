import { useMemo } from 'react'
import * as THREE from 'three'
import { useOptimizationStore } from '../../store/optimizationStore'
import { EARTH_POS_ROT, MOON_POS_ROT, useFrameTransform } from '../../hooks/useFrameTransform'
import type { TrajectoryPayload } from '../../types/protocol'

// Nondim visual radii (enlarged for visibility)
const EARTH_RADIUS = 0.025
const MOON_RADIUS  = 0.012

/** Viridis-like color ramp: low Δv = teal, high = orange-red */
function dvColor(dv: number, dvMin: number, dvMax: number): string {
  const t = Math.max(0, Math.min(1, (dv - dvMin) / Math.max(dvMax - dvMin, 0.1)))
  const r = Math.round(t * 255)
  const g = Math.round((1 - Math.abs(t - 0.5) * 2) * 200)
  const b = Math.round((1 - t) * 220)
  return `rgb(${r},${g},${b})`
}

export function Scene() {
  const paretoFront        = useOptimizationStore((s) => s.paretoFront)
  const populationSample   = useOptimizationStore((s) => s.populationSample)
  const showCloud          = useOptimizationStore((s) => s.showPopulationCloud)
  const selectedId         = useOptimizationStore((s) => s.selectedTrajectoryId)
  const trajectoryCache    = useOptimizationStore((s) => s.trajectoryCache)
  const frameMode          = useOptimizationStore((s) => s.frameMode)
  const transform          = useFrameTransform()

  const frontTrajectories  = paretoFront?.trajectories ?? []

  const dvValues = frontTrajectories.map((t) => t.objectives[0])
  const dvMin    = Math.min(...dvValues, 3)
  const dvMax    = Math.max(...dvValues, 10)

  return (
    <>
      {/* Earth */}
      <EarthMoon position={EARTH_POS_ROT} radius={EARTH_RADIUS} color="#1a6ee0" emissive="#0a3070" />
      {/* Moon */}
      <EarthMoon position={MOON_POS_ROT}  radius={MOON_RADIUS}  color="#8b8b8b" emissive="#222222" />

      {/* Population cloud */}
      {showCloud && populationSample.map((traj) => (
        <TrajectoryLine
          key={traj.id}
          traj={traj}
          color="#334155"
          opacity={0.25}
          lineWidth={1}
          transform={transform}
          frameMode={frameMode}
        />
      ))}

      {/* Pareto front trajectories */}
      {frontTrajectories.map((traj) => {
        const isSelected = traj.id === selectedId
        const color = dvColor(traj.objectives[0], dvMin, dvMax)
        return (
          <TrajectoryLine
            key={traj.id}
            traj={traj}
            color={color}
            opacity={isSelected ? 1.0 : 0.55}
            lineWidth={isSelected ? 2 : 1}
            transform={transform}
            frameMode={frameMode}
          />
        )
      })}

      {/* Burns for selected trajectory */}
      {selectedId && trajectoryCache.has(selectedId) && (
        <BurnMarkers traj={trajectoryCache.get(selectedId)!} transform={transform} />
      )}

      {/* L1 Lagrange point marker */}
      <LagrangePoint position={[0.837, 0, 0]} label="L1" />
    </>
  )
}

// ── Sub-components ────────────────────────────────────────────────────────────

function EarthMoon({
  position, radius, color, emissive,
}: {
  position: [number, number, number];
  radius: number;
  color: string;
  emissive: string;
}) {
  return (
    <mesh position={position}>
      <sphereGeometry args={[radius, 32, 32]} />
      <meshStandardMaterial color={color} emissive={emissive} roughness={0.7} metalness={0.1} />
    </mesh>
  )
}

function TrajectoryLine({
  traj, color, opacity, lineWidth, transform, frameMode,
}: {
  traj: TrajectoryPayload;
  color: string;
  opacity: number;
  lineWidth: number;
  transform: (pos: [number, number, number], t: number) => [number, number, number];
  frameMode: 'rotating' | 'inertial';
}) {
  const points = useMemo(() => {
    return traj.states.map((s) => {
      const p = transform(s.pos as [number, number, number], s.t)
      return new THREE.Vector3(p[0], p[1], p[2])
    })
  }, [traj.states, frameMode])

  const geometry = useMemo(() => {
    const g = new THREE.BufferGeometry().setFromPoints(points)
    return g
  }, [points])

  return (
    <line>
      <primitive object={geometry} attach="geometry" />
      <lineBasicMaterial color={color} transparent opacity={opacity} linewidth={lineWidth} />
    </line>
  )
}

function BurnMarkers({
  traj, transform,
}: {
  traj: TrajectoryPayload;
  transform: (pos: [number, number, number], t: number) => [number, number, number];
}) {
  return (
    <>
      {traj.burns.map((burn, i) => {
        // Find closest state to this burn time
        const s = traj.states.reduce((best, cur) =>
          Math.abs(cur.t - burn.t) < Math.abs(best.t - burn.t) ? cur : best
        )
        const pos = transform(s.pos as [number, number, number], s.t)
        const dv  = burn.dv as [number, number, number]
        const mag = Math.sqrt(dv[0] ** 2 + dv[1] ** 2 + dv[2] ** 2)
        const dir = mag > 1e-10 ? dv.map((v) => v / mag) as [number, number, number] : [1, 0, 0] as [number, number, number]

        return (
          <group key={i} position={pos}>
            <mesh>
              <sphereGeometry args={[0.008, 8, 8]} />
              <meshBasicMaterial color="#facc15" />
            </mesh>
            <arrowHelper
              args={[
                new THREE.Vector3(...dir),
                new THREE.Vector3(0, 0, 0),
                0.05,
                0xfacc15,
                0.015,
                0.008,
              ]}
            />
          </group>
        )
      })}
    </>
  )
}

function LagrangePoint({ position, label: _ }: { position: [number, number, number]; label: string }) {
  return (
    <mesh position={position}>
      <octahedronGeometry args={[0.005, 0]} />
      <meshBasicMaterial color="#7c3aed" />
    </mesh>
  )
}
