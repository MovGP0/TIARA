export interface ApplicationInfo
{
  name: string;
  version: string;
  architecture: string;
  operatingSystem: string;
  buildTimestamp: string | null;
  license: string;
  copyright: string | null;
  licenseText: string;
  repository: string;
}
