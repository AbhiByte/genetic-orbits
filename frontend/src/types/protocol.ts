export interface StateSnapshot {
  t:   number;
  pos: [number, number, number];
  vel: [number, number, number];
}

export interface BurnSnapshot {
  t:       number;
  dv:      [number, number, number];
  mag_kms: number;
}

export interface TrajectoryPayload {
  id:         string;
  states:     StateSnapshot[];
  burns:      BurnSnapshot[];
  objectives: [number, number]; // [total_dv_km_s, tof_days]
  rank:       number;
}

export interface IndividualPayload {
  id:       string;
  objectives: [number, number];
  genes:    number[];
  rank:     number;
  crowding: number;
}

export interface PopulationStats {
  generation:      number;
  pop_size:        number;
  front0_size:     number;
  mean_dv_kms:     number;
  mean_tof_days:   number;
  hypervolume:     number;
  best_dv_kms:     number;
  best_tof_days:   number;
  feasibility_pct: number;
}

export interface ParetoFrontPayload {
  individuals:  IndividualPayload[];
  trajectories: TrajectoryPayload[];
  generation:   number;
  hypervolume:  number;
}

export interface GenerationUpdate {
  type:             'generation_update';
  run_id:           string;
  generation:       number;
  elapsed_ms:       number;
  algorithm:        'nsga2' | 'nsga2_memetic' | 'pure_ga';
  stats:            PopulationStats;
  pareto_front:     ParetoFrontPayload;
  new_trajectories: TrajectoryPayload[];
  population_sample: TrajectoryPayload[];
}

export interface RunComplete {
  type:       'run_complete';
  run_id:     string;
  generation: number;
}

export interface RunError {
  type:    'run_error';
  run_id:  string;
  message: string;
}

export type WsMessage = GenerationUpdate | RunComplete | RunError;

export type AlgorithmVariant =
  | { type: 'Nsga2' }
  | { type: 'Nsga2Memetic'; memetic_fraction: number }
  | { type: 'PureGa'; w_dv: number; w_tof: number };

export interface RunConfig {
  population_size: number;
  max_generations: number;
  algorithm:       AlgorithmVariant;
}

export type RunStatus = 'idle' | 'running' | 'completed' | 'cancelled' | 'error';
