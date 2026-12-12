// Builds website/Kubiq-Client.mrpack: the Kubiq Client as a Modrinth modpack for people who use
// another launcher (Prism, Modrinth App, ATLauncher …). Same mods as the client page's Sodium
// setup: Fabric API, Sodium and its add-ons from Modrinth (downloaded by the other launcher from
// Modrinth's CDN, we only list them with their checksums) + our own kubiq-client.jar as an
// override (it is ours, and its bundled mods carry their licences inside).
// Run: node scripts/make-client-mrpack.mjs   (release.ps1 runs it too)
import fs from "node:fs";
import zlib from "node:zlib";

const GAME = "1.21.11";
const UA = { "User-Agent": "kubiq-launcher/release-script" };
// Sodium pack from src/lib/fpsPack.ts without the mods that are already inside the client jar.
const MODS = ["fabric-api", "sodium", "sodium-extra", "reeses-sodium-options", "immediatelyfast", "entityculling", "moreculling", "particle-core"];
// Bundled in kubiq-client.jar (client-mod/build.gradle): never listed a second time.
const BUNDLED = new Set(["uXXizFIs", "gvQqBUqZ", "g96Z4WVZ", "LQ3K71Q1", "9s6osm5g", "x1hIzbuY", "2ecVyZ49", "Ps1zyz6x", "VSNURh3q", "Wnxd13zP", "qANg5Jrr"]);

const get = async (url) => {
  const r = await fetch(url, { headers: UA });
  if (!r.ok) throw new Error(`${url}: HTTP ${r.status}`);
  return r.json();
};

async function newestVersion(project) {
  const q = new URLSearchParams({ loaders: JSON.stringify(["fabric"]), game_versions: JSON.stringify([GAME]) });
  const list = await get(`https://api.modrinth.com/v2/project/${project}/version?${q}`);
  const v = list.find((x) => x.version_type === "release") ?? list[0];
  if (!v) throw new Error(`${project}: no version for ${GAME}`);
  return v;
}

// Mods + their required dependencies (breadth first), skipping what the client jar brings.
const files = [];
const done = new Set();
const queue = [...MODS];
while (queue.length) {
  const project = queue.shift();
  const v = await newestVersion(project);
  if (done.has(v.project_id) || BUNDLED.has(v.project_id)) continue;
  done.add(v.project_id);
  const f = v.files.find((x) => x.primary) ?? v.files[0];
  files.push({
    path: `mods/${f.filename}`,
    hashes: { sha1: f.hashes.sha1, sha512: f.hashes.sha512 },
    env: { client: "required", server: "unsupported" },
    downloads: [f.url],
    fileSize: f.size,
  });
  for (const d of v.dependencies ?? []) if (d.dependency_type === "required" && d.project_id) queue.push(d.project_id);
  console.log(`  ${f.filename}`);
}

const loader = (await get("https://meta.fabricmc.net/v2/versions/loader")).find((l) => l.stable).version;
const version = /VERSION: &str = "([^"]+)"/.exec(fs.readFileSync("src-tauri/src/kubiq_client.rs", "utf8"))[1];
const index = {
  formatVersion: 1,
  game: "minecraft",
  versionId: version,
  name: "Kubiq Client",
  summary: "Kubiq Client for Minecraft 1.21.11: HUD, zoom, built-in performance mods and Sodium.",
  files,
  dependencies: { minecraft: GAME, "fabric-loader": loader },
};

// Minimal zip writer (stored + deflated entries, forward-slash paths) so no extra package is needed.
function zip(entries) {
  const parts = [];
  const central = [];
  let offset = 0;
  for (const { name, data } of entries) {
    const nameBuf = Buffer.from(name, "utf8");
    const deflated = zlib.deflateRawSync(data);
    const crc = zlib.crc32(data);
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(0x0800, 6); // UTF-8 names
    local.writeUInt16LE(8, 8); // deflate
    local.writeUInt32LE(crc >>> 0, 14);
    local.writeUInt32LE(deflated.length, 18);
    local.writeUInt32LE(data.length, 22);
    local.writeUInt16LE(nameBuf.length, 26);
    parts.push(local, nameBuf, deflated);
    const c = Buffer.alloc(46);
    c.writeUInt32LE(0x02014b50, 0);
    c.writeUInt16LE(20, 4);
    c.writeUInt16LE(20, 6);
    c.writeUInt16LE(0x0800, 8);
    c.writeUInt16LE(8, 10);
    c.writeUInt32LE(crc >>> 0, 16);
    c.writeUInt32LE(deflated.length, 20);
    c.writeUInt32LE(data.length, 24);
    c.writeUInt16LE(nameBuf.length, 28);
    c.writeUInt32LE(offset, 42);
    central.push(c, nameBuf);
    offset += 30 + nameBuf.length + deflated.length;
  }
  const cd = Buffer.concat(central);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(entries.length, 8);
  end.writeUInt16LE(entries.length, 10);
  end.writeUInt32LE(cd.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...parts, cd, end]);
}

const out = zip([
  { name: "modrinth.index.json", data: Buffer.from(JSON.stringify(index, null, 2)) },
  { name: "overrides/mods/kubiq-client.jar", data: fs.readFileSync("src-tauri/resources/kubiq-client.jar") },
]);
fs.writeFileSync("website/Kubiq-Client.mrpack", out);
console.log(`Kubiq-Client.mrpack ${version}: ${files.length} mods + client jar, ${(out.length / 1e6).toFixed(1)} MB, loader ${loader}`);
