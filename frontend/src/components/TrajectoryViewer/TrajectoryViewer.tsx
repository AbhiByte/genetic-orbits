import { Canvas } from '@react-three/fiber'
import { OrbitControls, Stars } from '@react-three/drei'
import { Suspense } from 'react'
import { Scene } from './Scene'
import { useOptimizationStore } from '../../store/optimizationStore'
import styles from './TrajectoryViewer.module.css'

export function TrajectoryViewer() {
  const frameMode    = useOptimizationStore((s) => s.frameMode)
  const setFrameMode = useOptimizationStore((s) => s.setFrameMode)

  return (
    <div className={styles.container}>
      <Canvas
        camera={{ position: [0, 0, 3], fov: 45, near: 0.0001, far: 100 }}
        style={{ background: '#020409' }}
      >
        <Suspense fallback={null}>
          <ambientLight intensity={0.3} />
          <pointLight position={[2, 2, 2]} intensity={1.5} />
          <Stars radius={50} depth={50} count={3000} factor={2} />
          <Scene />
          <OrbitControls enableDamping dampingFactor={0.08} />
        </Suspense>
      </Canvas>

      <div className={styles.controls}>
        <button
          className={styles.frameBtn}
          onClick={() => setFrameMode(frameMode === 'rotating' ? 'inertial' : 'rotating')}
        >
          {frameMode === 'rotating' ? '⟳ Rotating frame' : '✦ Inertial frame'}
        </button>
      </div>
    </div>
  )
}
