export const names = "ABCDEFGH";

export interface LogicInput
{
  variables: number;
  expression: string;
}

export interface LogicAnalysis
{
  variables: number;
  minterms: number[];
  maxterms: number[];
  primes: string[];
  cover: string[];
  simplified: string;
  exact: boolean;
}
