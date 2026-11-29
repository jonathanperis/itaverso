#!/usr/bin/env node
// Record aisstream.io AIS messages for the Itanhaém coast + Santos anchorage to JSONL.
// Runs with Node >= 22 or Bun (built-in WebSocket). Stops by itself after --hours (default 24).
// The API key is read from --key-file (kept OUTSIDE the repo) and is never printed or written.
//
//   nohup node tools/live-survey/ais/record.mjs --key-file /path/outside/repo/aisstream.key \
//         --out recordings/ais.jsonl > recordings/ais.log 2>&1 &
import { readFileSync, appendFileSync } from "node:fs";

const args = Object.fromEntries(process.argv.slice(2).reduce((a, v, i, all) =>
  v.startsWith("--") ? [...a, [v.slice(2), all[i + 1]]] : a, []));
const KEY = readFileSync(args["key-file"], "utf8").trim();
const OUT = args.out ?? "recordings/ais.jsonl";
const END = Date.now() + Number(args.hours ?? 24) * 3600e3;
// [[lat, lon], [lat, lon]] corners: Peruíbe..Santos/Guarujá, including the Santos anchorage offshore.
const BOX = [[[-24.45, -47.15], [-23.85, -46.10]]];
const TYPES = ["PositionReport", "StandardClassBPositionReport", "ExtendedClassBPositionReport", "ShipStaticData", "StaticDataReport"];

let backoff = 5;
function log(msg) { console.log(new Date().toISOString(), msg); }

function connect() {
  if (Date.now() >= END) { log("done"); process.exit(0); }
  const ws = new WebSocket("wss://stream.aisstream.io/v0/stream");
  ws.onopen = () => {
    ws.send(JSON.stringify({ APIKey: KEY, BoundingBoxes: BOX, FilterMessageTypes: TYPES }));
    log("subscribed");
  };
  ws.onmessage = async (ev) => {
    const text = typeof ev.data === "string" ? ev.data : Buffer.from(await new Response(ev.data).arrayBuffer()).toString();
    let m;
    try { m = JSON.parse(text); } catch { return; }
    if (m.error) { log("server error: " + String(m.error).slice(0, 200)); return; } // keep backing off
    backoff = 5; // data is flowing again
    const body = m.Message?.[m.MessageType] ?? {};
    const rec = { t: Date.now() / 1000, type: m.MessageType, mmsi: m.MetaData?.MMSI, name: m.MetaData?.ShipName?.trim(),
      lat: m.MetaData?.latitude, lon: m.MetaData?.longitude, ts: m.MetaData?.time_utc };
    for (const k of ["Sog", "Cog", "TrueHeading", "NavigationalStatus", "Type", "Destination", "Dimension", "MaximumStaticDraught"])
      if (body[k] !== undefined) rec[k] = body[k];
    // StaticDataReport carries both parts; only the one marked Valid holds data (part A has no ship type)
    if (body.ReportB?.Valid && body.ReportB.ShipType !== undefined) rec.Type = body.ReportB.ShipType;
    appendFileSync(OUT, JSON.stringify(rec) + "\n");
    if (Date.now() >= END) { ws.close(); log("done"); process.exit(0); }
  };
  ws.onerror = () => log("socket error");
  ws.onclose = (ev) => {
    log(`closed (${ev.code}); reconnect in ${backoff}s`);
    setTimeout(connect, backoff * 1000); backoff = Math.min(backoff * 2, 300);
  };
}
// Stop at the deadline even if a socket stays open without messages or hangs without closing.
setTimeout(() => { log("done"); process.exit(0); }, Math.max(0, END - Date.now()));
connect();
