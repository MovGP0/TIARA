export interface TemperatureOptimizationDraft
{
  celsius: string;
  ppm: string;
  volts: string;
  from: string;
  to: string;
}

export interface TemperatureOptimizationInfo
{
  session: string;
  documentId: string;
  control: string;
  target: string;
  node: string;
  draft: TemperatureOptimizationDraft;
}

export interface OptimizationReport
{
  control: string;
  target: string;
  node: string;
  goal: number;
  from: number;
  to: number;
  value: number;
  reached: number;
  text: string;
}

export interface AcOptimizationDraft
{
  node: string;
  frequency: string;
  magnitude: string;
  from: string;
  to: string;
}

export interface AcOptimizationInfo
{
  session: string;
  documentId: string;
  control: string;
  unit: string;
  target: string;
  nodes: string[];
  draft: AcOptimizationDraft;
}

export interface AcOptimizationReport
{
  control: string;
  target: string;
  node: string;
  frequency: number;
  magnitude: number;
  from: number;
  to: number;
  value: number;
  reached: number;
  text: string;
}
