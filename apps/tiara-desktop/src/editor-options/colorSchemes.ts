export interface Scheme {
  id: string;
  name: string;
  mode: "light" | "dark";
  colors: string[];
  mappings: string[];
}

export interface ColorSchemes {
  definitions: Scheme[];
  active: string | null;
  autoShape: number;
}
