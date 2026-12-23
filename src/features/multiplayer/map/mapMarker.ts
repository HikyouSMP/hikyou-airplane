import type { ServerMap, Marker } from "../api";

export function project(map: Pick<ServerMap, "width" | "height" | "center_x" | "center_z" | "step">, point: Marker) {
  const dx = (point.x - map.center_x) / map.step;
  const dz = (point.z - map.center_z) / map.step;
  const w = map.width / 2, h = map.height / 2;
  if (![dx, dz, w, h, map.step].every(Number.isFinite) || map.step <= 0 || w <= 2 || h <= 2) return null;
  const outside = Math.abs(dx) >= w || Math.abs(dz) >= h;
  const heading = typeof point.yaw === "number" && Number.isFinite(point.yaw) ? point.yaw + 90 : undefined;
  const distant=Math.max(Math.abs(dx)/w,Math.abs(dz)/h)>=5;
  return { x: Math.max(0,Math.min(2*w,w+dx)), z: Math.max(0,Math.min(2*h,h+dz)), outside, distant, angle: Math.atan2(dz, dx) * 180 / Math.PI, ...(heading === undefined ? {} : { heading }) };
}
