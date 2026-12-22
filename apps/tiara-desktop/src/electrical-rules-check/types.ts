export interface RulesOptions
{
  automatic: boolean;
  showWarnings: boolean;
  recurse: boolean;
}
export interface RulesRow
{
  message: string;
  kind: string;
  ids: number[];
  path: number[];
}
export interface RulesReport
{
  session: string;
  summary: string;
  rows: RulesRow[];
  options: RulesOptions;
  showWindow: boolean;
  hasIssues: boolean;
}
