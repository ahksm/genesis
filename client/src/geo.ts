// Where on the Earth a patch lies, for worlds on an Earth ground pack
// (docs/earth-pack.md). The server sends the reference in world.map.geo;
// the math is the same as genesis_pack::earth (azimuthal equidistant
// projection of a sphere centred on the origin; y grows to the south).

import type { GeoInfo } from './mapapi';

let geo: GeoInfo | null = null;

/** Set once, when the world is loaded. */
export function setGeo(g: GeoInfo | null | undefined): void {
  geo = g ?? null;
}

export function hasGeo(): boolean {
  return geo !== null;
}

export interface LatLon {
  lat: number;
  lon: number;
}

const RAD = Math.PI / 180;

/** Centre of patch (x, y), or null when the world is not on the Earth. */
export function latLonOf(x: number, y: number): LatLon | null {
  if (!geo) return null;
  const f0 = geo.origin_lat * RAD;
  const l0 = geo.origin_lon * RAD;
  const ex = x * geo.patch_m;
  const ny = -y * geo.patch_m;
  const rho = Math.hypot(ex, ny);
  if (rho < 1e-9) return { lat: geo.origin_lat, lon: geo.origin_lon };
  const c = rho / geo.radius_m;
  const f = Math.asin(Math.max(-1, Math.min(1, Math.cos(c) * Math.sin(f0) + (ny * Math.sin(c) * Math.cos(f0)) / rho)));
  let lon = (l0 + Math.atan2(ex * Math.sin(c), rho * Math.cos(f0) * Math.cos(c) - ny * Math.sin(f0) * Math.sin(c))) / RAD;
  if (lon > 180) lon -= 360;
  if (lon < -180) lon += 360;
  return { lat: f / RAD, lon };
}

/** `5.4025° N, 35.9302° E`. */
export function latLonText(p: LatLon): string {
  return `${Math.abs(p.lat).toFixed(4)}° ${p.lat >= 0 ? 'N' : 'S'}, ${Math.abs(p.lon).toFixed(4)}° ${p.lon >= 0 ? 'E' : 'W'}`;
}

function distanceM(a: LatLon, b: LatLon, r: number): number {
  const f1 = a.lat * RAD;
  const f2 = b.lat * RAD;
  const h = Math.sin((f2 - f1) / 2) ** 2 + Math.cos(f1) * Math.cos(f2) * Math.sin(((b.lon - a.lon) * RAD) / 2) ** 2;
  return 2 * r * Math.asin(Math.min(1, Math.sqrt(h)));
}

function bearing(a: LatLon, b: LatLon): number {
  const f1 = a.lat * RAD;
  const f2 = b.lat * RAD;
  const dl = (b.lon - a.lon) * RAD;
  const y = Math.sin(dl) * Math.cos(f2);
  const x = Math.cos(f1) * Math.sin(f2) - Math.sin(f1) * Math.cos(f2) * Math.cos(dl);
  return ((Math.atan2(y, x) / RAD) + 360) % 360;
}

const POINTS = ['north', 'north-east', 'east', 'south-east', 'south', 'south-west', 'west', 'north-west'];

/** `12.3 km north-west of Omo I site (KHS)`, as genesis_pack::earth::describe. */
export function nearPlaceText(p: LatLon): string | null {
  const first = geo?.places[0];
  if (!geo || !first) return null;
  const r = geo.radius_m;
  let best = first;
  let bestD = Infinity;
  for (const pl of geo.places) {
    const d = distanceM(p, pl, r);
    if (d < bestD) {
      best = pl;
      bestD = d;
    }
  }
  if (bestD < 500) return `at ${best.name}`;
  const dir = POINTS[Math.floor((bearing(best, p) + 22.5) / 45) % 8];
  return `${(bestD / 1000).toFixed(1)} km ${dir} of ${best.name}`;
}

/** Coordinates and the nearest named place of a patch; null off the Earth. */
export function placeText(x: number, y: number): string | null {
  const p = latLonOf(x, y);
  if (!p) return null;
  const near = nearPlaceText(p);
  return near ? `${latLonText(p)} (${near})` : latLonText(p);
}

/** The region the pack covers, for the top bar. */
export function regionText(): string | null {
  return geo ? geo.region : null;
}
