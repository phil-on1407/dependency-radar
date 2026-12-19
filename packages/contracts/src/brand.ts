export interface BrandIdentity {
  readonly displayName: string;
  readonly namespace: string;
  readonly appIdentifier: string;
  readonly creator: string;
  readonly creatorUrl: string;
  readonly supportUrl: string;
  readonly license: string;
}

export interface AppInfo {
  readonly brand: BrandIdentity;
  readonly version: string;
  readonly protocolMajor: number;
  readonly protocolSchemaVersion: string;
  readonly localOnlyDefault: boolean;
}

export const DEFAULT_BRAND: BrandIdentity = {
  displayName: "Dependency Radar",
  namespace: "philon-radar",
  appIdentifier: "net.philon.radar",
  creator: "Phil On",
  creatorUrl: "https://philon.net",
  supportUrl: "https://ko-fi.com/philon1988",
  license: "Apache-2.0",
};

export interface AdvisorySourceAttribution {
  readonly id: string;
  readonly name: string;
  readonly url: string;
  readonly description: string;
}

export const ADVISORY_SOURCES: readonly AdvisorySourceAttribution[] = [
  {
    id: "osv",
    name: "OSV (Open Source Vulnerabilities)",
    url: "https://api.osv.dev",
    description: "Public package advisory database (queried only with explicit consent).",
  },
  {
    id: "cisa-kev",
    name: "CISA Known Exploited Vulnerabilities",
    url: "https://www.cisa.gov/known-exploited-vulnerabilities-catalog",
    description: "Optional dated catalog enrichment for known exploitation context.",
  },
  {
    id: "first-epss",
    name: "FIRST EPSS",
    url: "https://www.first.org/epss/",
    description: "Optional probability estimate enrichment (never proof of compromise).",
  },
];

export const OPEN_SOURCE_LICENSES = [
  "Rust workspace (Apache-2.0 provisional)",
  "Tauri 2 (MIT / Apache-2.0)",
  "React & TypeScript (MIT / Apache-2.0)",
  "SQLite via rusqlite (Public Domain / MIT)",
] as const;
