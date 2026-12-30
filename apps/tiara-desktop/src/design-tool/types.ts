export interface DesignInput
{
  name: string;
  value: string;
  min: string;
  max: string;
}

export interface DesignProcedure
{
  title: string;
  inputs: DesignInput[];
  code: string;
}

export interface DesignSession
{
  owner: string;
  procedure: DesignProcedure;
}

export interface DesignPreview
{
  changes: { label: string; previous: string; value: string; displayPrevious?: string; displayValue?: string }[];
  code: string;
}
