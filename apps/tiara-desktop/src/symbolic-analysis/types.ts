export interface SymbolicRoot
{
  real: number;
  imaginary: number;
}

export interface SymbolicTerm
{
  factor: number;
  powers: Record<string, number>;
}

interface SymbolicReportBase
{
  node: string;
  excitation: string;
  suppressedSources: string[];
  poles?: SymbolicRoot[];
  zeros?: SymbolicRoot[];
  rootMatchTolerance?: number;
  expression: string;
  text: string;
}

export type SymbolicReport = SymbolicReportBase & (
  { equationType: "polynomial"; numerator: number[]; denominator: number[] }
  | { equationType: "multivariate"; numerator: SymbolicTerm[]; denominator: SymbolicTerm[]; symbols: string[] }
);
