#!/usr/bin/env node
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const configPath = join(root, "src-tauri", "tauri.conf.json");
const { version } = JSON.parse(readFileSync(configPath, "utf8"));
if (typeof version !== "string" || !version.trim()) {
  throw new Error("Missing version in src-tauri/tauri.conf.json");
}

const bundleDir = join(root, "src-tauri", "target", "release", "bundle", "appimage");
const entries = readdirSync(bundleDir);
const appImages = entries.filter(name => name.endsWith(".AppImage"));
const versioned = appImages.filter(name => name.includes(version));
const candidates = versioned.length ? versioned : appImages;
if (candidates.length !== 1) {
  throw new Error(`Expected one .AppImage in ${bundleDir}, found ${candidates.length}`);
}
const appImage = candidates[0];
const signaturePath = join(bundleDir, `${appImage}.sig`);
const signature = readFileSync(signaturePath, "utf8").trim();
if (!signature) {
  throw new Error(`Empty signature in ${signaturePath}`);
}

const notes = (process.env.RELEASE_NOTES ?? process.argv.slice(2).join(" ")).trim() || `GraceRead v${version}`;
const manifest = {
  version,
  notes,
  pub_date: new Date().toISOString(),
  platforms: {
    "linux-x86_64": {
      signature,
      url: `https://github.com/plicanop/graceread/releases/download/v${version}/${appImage}`,
    },
  },
};

const outputPath = join(bundleDir, "latest.json");
writeFileSync(outputPath, JSON.stringify(manifest, null, 2) + "\n");
console.log(`Wrote ${outputPath}`);
